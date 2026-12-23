//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A run's pin resolved and its engine had: from the lock where it holds the
//! pin, else from the remote, else from what an earlier launcher kept; the
//! registry's build first where the tool takes one, then the git build; and
//! the lock written once the engine is had.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::ask::SshSources;
use crate::built_table::Table;
use crate::lock::Locked;
use crate::pin::{self, Pin, Reference, Resolved};
use crate::remote::{self, Answer, Unanswered};
use crate::retry::BuildError;
use crate::say::Say;
use crate::stand_in::{Unkept, Wait};
use crate::start::EngineFrom;
use crate::tool::Tool;

/// The pin of a run and where it stands: the lock beside the file it came
/// from, the file of the layer git does not track where one held it, and the
/// built files the same file names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PinAt {
    pub(crate) pin:       Pin,
    pub(crate) lock:      PathBuf,
    pub(crate) untracked: Option<String>,
    pub(crate) built:     Table,
}

/// The pin resolved, the toolchain and key it is cached under, the engine binary had for it, and
/// where that came from.
#[derive(Debug)]
pub(crate) struct Built {
    pub(crate) resolved:  Resolved,
    pub(crate) toolchain: String,
    pub(crate) key:       String,
    pub(crate) bin:       PathBuf,
    pub(crate) from:      EngineFrom,
}

/// What a resolution comes to: the pin's own engine, or what stands in for it,
/// which is a type with no value where nothing may.
#[derive(Debug)]
pub(crate) enum Had<E> {
    Pinned(Box<Built>),
    StandIn(E),
}

impl Had<Infallible> {
    /// The pin's own engine, the one value there is where nothing stands in.
    pub(crate) fn pinned(self) -> Built {
        let Had::Pinned(built) = self;
        *built
    }
}

/// The build a run takes as a function: `cache::ensure_built` in a run, a test's own in a test.
pub(crate) trait Build:
    FnMut(&Tool, &Path, &str, &Resolved, &Path) -> Result<PathBuf, BuildError>
{
}

impl<F: FnMut(&Tool, &Path, &str, &Resolved, &Path) -> Result<PathBuf, BuildError>> Build for F {}

/// The remote a question is put to: the sources it is asked through, and the time every question
/// of it has.
pub(crate) struct Asking<'a, S> {
    pub(crate) sources:  &'a S,
    pub(crate) deadline: Duration,
}

impl<'a, S> Asking<'a, S> {
    /// The remote asked through `sources`, every question inside `deadline`.
    pub(crate) const fn new(sources: &'a S, deadline: Duration) -> Self {
        Asking {
            sources,
            deadline,
        }
    }
}

/// How an engine that is not kept is come by: the build of it, and what may run in its place.
pub(crate) struct Means<'a, B, U> {
    pub(crate) build:  B,
    pub(crate) unkept: &'a U,
}

/// Resolve the pin of `at`, key it, and have the engine for it by `means`, every question of the
/// remote put as `asking` says.
///
/// A build that was refused forgets the branch resolution it was built from, so the next run of
/// a branch that follows its head asks the remote for the tip (`pin::forget_resolution`). A
/// build that could not start says nothing about the revision and forgets nothing.
pub(crate) fn had<B: Build, U: Unkept>(
    tool: &Tool,
    at: &PinAt,
    cache_root: &Path,
    root: &Path,
    asking: &Asking<'_, impl SshSources>,
    say: &impl Say,
    means: Means<'_, B, U>,
) -> Result<Had<U::Engine>, String> {
    let Means {
        mut build,
        unkept,
    } = means;
    let (sources, deadline) = (asking.sources, asking.deadline);
    let (pin, short, lock) = (&at.pin, tool.short, at.lock.display().to_string());
    let (form, value) = (pin.reference.form(), pin.reference.value());
    let run = Run {
        tool,
        pin,
        cache_root,
        root,
        built: &at.built,
        say,
    };
    if let Some(file) = &at.untracked {
        say.say(&format!(
            "{short}: running the pin {form} {value} from {file}, which git does not track; {lock} \
             is left as it is"
        ));
        let answer = match asked(tool, pin, cache_root, sources, deadline) {
            Ok(answer) => answer,
            Err(Unanswered::NotThere(line)) => return Err(line),
            Err(Unanswered::Unasked(why)) => {
                return run
                    .have_from_before(&why, &mut build, unkept)
                    .unwrap_or(Err(why));
            },
        };
        return run
            .have(&locked_at(pin, answer), &mut build, unkept)
            .map_err(BuildError::into_message);
    }

    let held = Locked::read(&at.lock).map_err(|line| {
        format!("{short}: {lock} does not read: {line}; `{short} pin update` writes it again")
    })?;
    if let Some(l) = held.as_ref().filter(|l| l.is_of(&pin.reference, &pin.url)) {
        return run
            .have(l, &mut build, unkept)
            .map_err(|e| refused(tool, at, l, cache_root, asking, e));
    }

    let answer = match asked(tool, pin, cache_root, sources, deadline) {
        Ok(answer) => answer,
        Err(Unanswered::NotThere(line)) => return Err(line),
        Err(Unanswered::Unasked(why)) => {
            if let Some(had) = run.have_from_before(&why, &mut build, unkept) {
                return had;
            }
            return Err(unasked(tool, pin, &lock, held.as_ref(), &why));
        },
    };
    let locked = locked_at(pin, answer);
    let built = match run
        .have(&locked, &mut build, unkept)
        .map_err(BuildError::into_message)?
    {
        Had::Pinned(built) => built,
        // The lock is written for the pin's own engine and for no other.
        standing_in => return Ok(standing_in),
    };
    let label = built.resolved.label().to_string();
    let written = locked.write(&at.lock, short);
    say.say(&wrote(
        short,
        &lock,
        &locked,
        held.as_ref(),
        &label,
        written,
    ));
    Ok(Had::Pinned(built))
}

/// Why the build of the commit `l`, the lock of `at`, came to nothing, and where the remote no
/// longer has that commit, how the pin is resolved again.
pub(crate) fn refused(
    tool: &Tool,
    at: &PinAt,
    l: &Locked,
    cache_root: &Path,
    asking: &Asking<'_, impl SshSources>,
    e: BuildError,
) -> String {
    let (pin, short) = (&at.pin, tool.short);
    // Only a full commit is asked for: a rev pin's short rev is not one.
    let lost = e.is_refused()
        && l.commit().commit().is_some_and(|c| {
            remote::lacks_commit(asking.sources, &pin.url, c, cache_root, asking.deadline)
        });
    let refused = e.into_message();
    if !lost {
        return refused;
    }
    format!(
        "{refused}\n{short}: {} holds {}, which {} does not have, so it cannot be built; \
         `{short} pin update` resolves {} {} again",
        at.lock.display(),
        l.commit(),
        pin.url,
        pin.reference.form(),
        pin.reference.value()
    )
}

/// [`had`] that waits for the pin's own engine, as a run does where nothing may
/// stand in for it.
pub(crate) fn resolved_and_built(
    tool: &Tool,
    at: &PinAt,
    cache_root: &Path,
    root: &Path,
    asking: &Asking<'_, impl SshSources>,
    say: &impl Say,
    build: impl Build,
) -> Result<Built, String> {
    let means = Means {
        build,
        unkept: &Wait,
    };
    had(tool, at, cache_root, root, asking, say, means).map(Had::pinned)
}

/// What the remote answered for `pin`, as the lock of it.
pub(crate) fn locked_at(pin: &Pin, answer: Answer) -> Locked {
    Locked::new(
        pin.reference.clone(),
        &pin.url,
        answer.commit,
        answer.tag,
        answer.version,
    )
}

/// The refusal of a pin whose remote could not be asked and that has nothing to run from, `held`
/// the lock at `lock`, whatever pin it is of.
pub(crate) fn unasked(
    tool: &Tool,
    pin: &Pin,
    lock: &str,
    held: Option<&Locked>,
    why: &str,
) -> String {
    let (form, value) = (pin.reference.form(), pin.reference.value());
    let held = match held {
        None => "there is no lock to run from".to_string(),
        Some(l) => {
            format!(
                "{lock} holds {} {}, the pin before it was changed",
                l.reference().form(),
                l.reference().value()
            )
        },
    };
    format!(
        "{}: {} could not be asked for {form} {value} ({why}), and {held}",
        tool.short, pin.url
    )
}

/// The line a run says of the lock it wrote for `locked`, `held` what the file held before,
/// or of the lock it could not write.
pub(crate) fn wrote(
    short: &str,
    lock: &str,
    locked: &Locked,
    held: Option<&Locked>,
    label: &str,
    written: Result<(), String>,
) -> String {
    let (form, value, commit) = (
        locked.reference().form(),
        locked.reference().value(),
        locked.commit(),
    );
    match (written, held) {
        (Err(why), _) => {
            format!(
                "{short}: {lock} could not be written ({why}); running {label} at {commit} without it"
            )
        },
        (Ok(()), None) => {
            format!(
                "{short}: locked {form} {value} to {label} at {commit} in {lock}; commit it, so \
                 every clone runs this commit"
            )
        },
        (Ok(()), Some(l)) => {
            format!(
                "{short}: the pin is now {form} {value}, and {lock} held {} {}; locked to {label} \
                 at {commit}; commit it, so every clone runs this commit",
                l.reference().form(),
                l.reference().value()
            )
        },
    }
}

/// The remote's answer for `pin`, a branch's head recorded as its offline fallback.
pub(crate) fn asked(
    tool: &Tool,
    pin: &Pin,
    cache_root: &Path,
    sources: &impl SshSources,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let answer = pin::ask(tool, pin, sources, deadline)?;
    if let Reference::Branch(b) = &pin.reference
        && let Some(head) = answer.commit.commit()
    {
        pin::record_resolution(cache_root, &pin.url, b, head);
    }
    Ok(answer)
}

/// One run's resolution: what the build of each key reads.
pub(crate) struct Run<'r, S> {
    pub(crate) tool:       &'r Tool,
    pub(crate) pin:        &'r Pin,
    pub(crate) cache_root: &'r Path,
    pub(crate) root:       &'r Path,
    pub(crate) built:      &'r Table,
    pub(crate) say:        &'r S,
}

impl<S: Say> Run<'_, S> {
    /// The cache root made absolute.
    pub(crate) fn cache(&self) -> PathBuf {
        std::path::absolute(self.cache_root).unwrap_or_else(|_| self.cache_root.into())
    }

    /// The cache's builds directory, under the absolute root.
    pub(crate) fn builds(&self) -> PathBuf {
        crate::cache::builds_dir(&self.cache())
    }

    /// The builds from source of this run, whose keys are made with the toolchain, asked for
    /// here. The question starts a `rustc`, and where that is rustup's, one that can fetch the
    /// toolchain the root names before it answers, so a run whose engine is a kept built file
    /// never comes here.
    pub(crate) fn source(&self) -> FromSource<'_, S> {
        FromSource {
            run:       self,
            toolchain: crate::cache::rustc_fingerprint(Some(self.root)),
        }
    }

    /// Where the remote could not be asked: a branch's last resolution had as any is, the
    /// engine an earlier launcher kept for a tag or a version pin, saying which, or else what
    /// `unkept` lets stand in.
    fn have_from_before<U: Unkept>(
        &self,
        why: &str,
        build: &mut impl Build,
        unkept: &U,
    ) -> Option<Result<Had<U::Engine>, String>> {
        let had = match &self.pin.reference {
            Reference::Branch(b) => self.have_last_resolved(b, why, build, unkept),
            _ => {
                self.have_from_before_locks()
                    .map(|b| Ok(Had::Pinned(Box::new(b))))
            },
        };
        had.or_else(|| unkept.unasked(self, why).map(|e| Ok(Had::StandIn(e))))
    }

    /// The engine of the head `branch` was last resolved to, where one was recorded.
    fn have_last_resolved<U: Unkept>(
        &self,
        branch: &str,
        why: &str,
        build: &mut impl Build,
        unkept: &U,
    ) -> Option<Result<Had<U::Engine>, String>> {
        let head = pin::last_resolution(self.cache_root, &self.pin.url, branch)?;
        self.say.say(why);
        self.say.say(&format!(
            "using the last known revision for {branch}: {head}"
        ));
        let locked = locked_at(self.pin, Answer {
            commit:  head.into(),
            tag:     None,
            version: None,
        });
        Some(
            self.have(&locked, build, unkept)
                .map_err(BuildError::into_message),
        )
    }

    /// The engine an earlier launcher kept for a tag or a version pin, where one is.
    fn have_from_before_locks(&self) -> Option<Built> {
        let (tool, pin) = (self.tool, self.pin);
        let resolved = pin::kept_from_before(pin)?;
        let source = self.source();
        let (key, install_root, bin) = source.kept(&resolved.key_rev);
        if !bin.is_file() {
            return None;
        }
        let from = if crate::install_record::from_a_registry(&install_root, tool.engine_crate) {
            EngineFrom::Registry
        } else {
            EngineFrom::Source
        };
        self.say.say(&format!(
            "{}: {} could not be asked, so {} {} runs the engine kept from before it was \
             locked; a run with the network locks it",
            tool.short,
            pin.url,
            pin.reference.form(),
            pin.reference.value()
        ));
        Some(Built {
            resolved,
            toolchain: source.toolchain,
            key,
            bin,
            from,
        })
    }
}

/// The builds from source of a run: what is kept of them and the having of one. Only
/// [`Run::source`] makes one, so no key of a source build is made before the toolchain is asked
/// for, and none is asked for where no such key is made.
pub(crate) struct FromSource<'r, S> {
    run:       &'r Run<'r, S>,
    toolchain: String,
}

impl<S: Say> FromSource<'_, S> {
    /// The toolchain the keys are made with.
    pub(crate) fn toolchain(&self) -> &str {
        &self.toolchain
    }

    /// The key of the build from git of `resolved`.
    pub(crate) fn key(&self, resolved: &Resolved) -> String {
        self.kept(&resolved.key_rev).0
    }

    /// Every key a build of `resolved` from source may be under: the registry's
    /// where the tool takes one, and the one from git.
    pub(crate) fn keys(&self, resolved: &Resolved) -> impl Iterator<Item = String> {
        let registry = resolved
            .registry_build(self.run.tool)
            .map(|(key_rev, _)| self.kept(&key_rev).0);
        registry.into_iter().chain([self.key(resolved)])
    }

    /// The source build's engine kept for `resolved`, where one is: the registry's build where
    /// cargo's record names a registry source, else the git build's.
    pub(crate) fn kept_engine(&self, resolved: &Resolved) -> Option<PathBuf> {
        let tool = self.run.tool;
        if let Some((key_rev, _)) = resolved.registry_build(tool) {
            let (_, install_root, bin) = self.kept(&key_rev);
            if bin.is_file()
                && crate::install_record::from_a_registry(&install_root, tool.engine_crate)
            {
                return Some(bin);
            }
        }
        let (_, _, bin) = self.kept(&resolved.key_rev);
        bin.is_file().then_some(bin)
    }

    /// The key of `key_rev`, and where its engine is kept.
    fn kept(&self, key_rev: &str) -> (String, PathBuf, PathBuf) {
        let run = self.run;
        let key = crate::cache::compute_key(&run.pin.url, key_rev, &self.toolchain);
        let install_root = run.builds().join(&key);
        let bin = install_root.join("bin").join(run.tool.engine_bin_name());
        (key, install_root, bin)
    }

    /// The engine for `resolved` built from source: the registry's build first where the tool
    /// takes one, a kept one run only where cargo's record names a registry source, then the git
    /// build. A refused build forgets the branch resolution it was built from.
    pub(crate) fn have(
        self,
        resolved: Resolved,
        build: &mut impl Build,
    ) -> Result<Built, BuildError> {
        let Run {
            tool,
            pin,
            cache_root,
            root,
            ..
        } = *self.run;
        if let Some((key_rev, registry)) = resolved.registry_build(tool) {
            let (key, install_root, bin) = self.kept(&key_rev);
            let take = |bin| {
                Built {
                    resolved: registry.clone(),
                    toolchain: self.toolchain.clone(),
                    key: key.clone(),
                    bin,
                    from: EngineFrom::Registry,
                }
            };
            if bin.is_file() {
                if crate::install_record::from_a_registry(&install_root, tool.engine_crate) {
                    return Ok(take(bin));
                }
            } else {
                match build(tool, cache_root, &key, &registry, root) {
                    Ok(bin) => return Ok(take(bin)),
                    Err(e) if !e.is_refused() => return Err(e),
                    // The registry refused: the git build of the tag's commit.
                    Err(_) => {},
                }
            }
        }
        let (key, ..) = self.kept(&resolved.key_rev);
        match build(tool, cache_root, &key, &resolved, root) {
            Ok(bin) => {
                Ok(Built {
                    resolved,
                    toolchain: self.toolchain,
                    key,
                    bin,
                    from: EngineFrom::Source,
                })
            },
            Err(e) => {
                if e.is_refused() {
                    pin::forget_resolution(pin, cache_root, &resolved.key_rev);
                }
                Err(e)
            },
        }
    }
}

/// The text of a failed build, after a refused one has forgotten the resolution it was built
/// from. The one path both the first build and the rebuild after an eviction take, so neither
/// is an exception to the other.
pub(crate) fn message_forgetting_a_refusal(
    e: BuildError,
    pin: &Pin,
    cache_root: &Path,
    resolved: &Resolved,
) -> String {
    if e.is_refused() {
        pin::forget_resolution(pin, cache_root, &resolved.key_rev);
    }
    e.into_message()
}

#[cfg(test)]
#[path = "resolution_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "answer_tests.rs"]
mod answer_tests;

#[cfg(test)]
#[path = "resolution_lines_tests.rs"]
mod lines_tests;
