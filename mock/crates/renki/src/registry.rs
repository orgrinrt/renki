//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The global launcher registry: a machine-wide record of which repos consume
//! which built engine, used to garbage-collect engine builds nothing pins
//! anymore and, forward-looking, to index every repo the launcher has seen.
//!
//! It lives at `<cache>/registry.toml`, beside `builds/`. Everything in it is
//! recomputable: re-read each repo's config, re-resolve, and the same rows
//! reappear. That is why it is cache rather than config, and why a wipe costs
//! only the first re-run of each repo. Durable per-developer state belongs
//! somewhere a wipe does not reach, and this file does not hold any.
//!
//! Two tables:
//!
//! - `[[consumer]]`, one per repo the launcher has run: where it is, what it
//!   pins, and which build key that resolved to. The pin `form` (`version` /
//!   `branch` / `rev` / `tag` / `legacy`) is recorded, so a `legacy` row is a
//!   repo that has not adopted an explicit pin yet. Nothing outside this crate
//!   can read that today; the file is on disk and parseable, and a query for it
//!   is a decision nobody has made.
//! - `[[build]]`, one per cached engine build: its key and when it was last
//!   used. GC removes a build no live consumer resolves to.
//!
//! The `name` and `workdir` fields are recorded although nothing
//! reads them yet. They are what an index across repositories would need, and
//! recording them from the start costs a few bytes per repo, where adding them
//! later would leave every row written before that day incomplete.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::PinSource;
use crate::manifest::{Pin, Reference};
use crate::say::Say;
use crate::tool::Tool;

/// GC runs at most this often; a `last_gc` within the window skips the pass.
const GC_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// Pin form as recorded for a consumer. `Legacy` means the pin came from the
/// tool's [`legacy_pin`](crate::Hooks::legacy_pin) hook rather than from a pin
/// key in the config, so the repo has not adopted an explicit pin yet. Counting
/// those rows would say whether a migration is finished, and nothing exposes
/// them to a tool yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinForm {
    Version,
    Range,
    Branch,
    Rev,
    Tag,
    Legacy,
}

impl PinForm {
    fn as_str(self) -> &'static str {
        match self {
            PinForm::Version => "version",
            PinForm::Range => "range",
            PinForm::Branch => "branch",
            PinForm::Rev => "rev",
            PinForm::Tag => "tag",
            PinForm::Legacy => "legacy",
        }
    }
}

/// The whole registry file.
///
/// No schema tag. One was declared here and never written, so every file on
/// disk carried the same absent value and a migration reading it would have
/// learned nothing it did not already know from the field being missing. A
/// version that needs to tell two shapes apart adds the tag then and reads its
/// absence as the shape that came before, which is what it would have had to do
/// anyway. Unknown keys are ignored on load, so a file written by such a
/// version still parses here.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Registry {
    /// Unix seconds of the last GC pass, throttling the next one.
    #[serde(default)]
    pub last_gc:   u64,
    #[serde(default, rename = "consumer")]
    pub consumers: Vec<Consumer>,
    #[serde(default, rename = "build")]
    pub builds:    Vec<Build>,
}

/// One repo the launcher has run in.
///
/// Whether its engine may stand in for another is decided by what it was had for,
/// `engine_url`, `pin_form`, `pin_value` and `untracked`, and by what it is,
/// `commit`, `from` and `key`; `wanted` decides which build takes the row. `name`,
/// `workdir` and `label` are here for the person who opens the file too: the
/// registry sits at a known path under the state root and answers "why did this
/// rebuild" in a way no log line does.
///
/// So this is a record, not internal state alone, and a field is added here when it
/// answers something a reader would otherwise have to guess. A field nothing
/// reads and nobody would look for does not belong.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Consumer {
    /// Absolute repo root.
    pub root:       String,
    /// Repo name (the root dir basename today; a real project name later).
    pub name:       String,
    /// Absolute working directory the engine is run from.
    pub workdir:    String,
    /// The engine source url this repo builds from.
    pub engine_url: String,
    /// `version` / `branch` / `rev` / `tag` / `legacy`.
    pub pin_form:   String,
    /// The pin value (version string, branch name, rev, tag), empty for legacy.
    #[serde(default)]
    pub pin_value:  String,
    /// The build key this consumer last resolved to.
    pub key:        String,
    /// The commit of the engine under that key, or the rev as written, empty
    /// for one that has none and in a row from before this was recorded.
    #[serde(default)]
    pub commit:     String,
    /// What that engine was told it is, empty as the commit is.
    #[serde(default)]
    pub label:      String,
    /// Where it came from, by the word an engine is told, empty as the commit is.
    #[serde(default)]
    pub from:       String,
    /// Whether a layer git does not track held the pin it was had for.
    #[serde(default)]
    pub untracked:  bool,
    /// When that engine was wanted, in unix milliseconds: the time of the run that
    /// had it, or of the one that asked for its build. Nought for one that only
    /// stood in, and in a row from before this was recorded.
    #[serde(default)]
    pub wanted:     u64,
    /// Whether [`Consumer::root`] is the repo root exactly, rather than its
    /// lossy rendering.
    ///
    /// A path is bytes and this file is TOML, which is text, so a root that is
    /// not valid UTF-8 can only be written here with the bytes replaced. The
    /// replacement names no file, so `is_dir` on it is false, so the row was
    /// dropped on every collection pass, so that repo's build became an orphan
    /// and was deleted while still pinned, and the repo paid a full cold
    /// rebuild every time some other repo happened to collect. Forever, with
    /// the launcher printing "once per version" each time.
    ///
    /// So the flag is read as "the not-a-directory rule may be applied to this
    /// row". Where it cannot, the row still ages out through the retention
    /// window like every other, which is the right answer anyway: a repo that
    /// is still there keeps moving `last_seen`.
    ///
    /// Defaults true, because every row written before the flag existed was
    /// written from a path that round-tripped.
    #[serde(default = "yes")]
    pub root_exact: bool,
    /// Unix seconds of the last run in this repo.
    pub last_seen:  u64,
}

/// The default for [`Consumer::root_exact`] on a row that predates it.
fn yes() -> bool {
    true
}

/// One cached engine build.
///
/// `last_used` is what the collector decides on. The rest, like [`Consumer`]'s,
/// is for whoever opens the file: which engine and revision a directory of
/// build output came from, under which toolchain, and when.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Build {
    pub key:        String,
    pub engine_url: String,
    pub key_rev:    String,
    #[serde(default)]
    pub toolchain:  String,
    pub built_at:   u64,
    pub last_used:  u64,
}

/// The registry file path under the state root.
///
/// State rather than cache, because the registry is the one file here that
/// records something about the machine rather than about a build: which
/// repositories run the tool and what each pinned. A cleanup that empties the
/// cache costs a rebuild; one that took this would leave the collector with no
/// rows to walk, so every build already on disk would sit there uncollected
/// for good, since [`Registry::gc`] evicts by row and never by listing the
/// directory.
pub(crate) fn registry_path(state_root: &Path) -> PathBuf {
    state_root.join("registry.toml")
}

impl Registry {
    /// Load the registry, tolerating absence or corruption by returning an empty
    /// one (it is a rebuildable cache, never a hard dependency).
    pub(crate) fn load(path: &Path) -> Registry {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| crate::toml::read_as::<Registry>("registry.toml", &s).ok())
            .unwrap_or_default()
    }

    /// Render and write. Best-effort: a write failure is not worth failing a
    /// run over, since the registry is only an optimisation. The
    /// write is atomic (temp beside the target, then rename) so a concurrent
    /// launcher reading the registry never sees a half-written file.
    pub(crate) fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // The pid in the name, because two launchers finishing at the same
        // moment would otherwise write the same temporary file and rename
        // whichever half won into place. The registry survives a torn read
        // by wiping itself, so this is a lost history rather than a
        // corruption, and it is one call to avoid.
        let tmp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, self.render()).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    /// Upsert the current repo as a consumer (keyed by `root`) and the build it
    /// resolved to (keyed by `key`), stamping `now`.
    pub(crate) fn record(&mut self, r: &Recording<'_>) {
        let Recording {
            root,
            root_exact,
            name,
            workdir,
            engine_url,
            form,
            pin_value,
            key,
            engine,
            wanted,
            now,
            ..
        } = *r;
        let row = Consumer {
            root: root.to_string(),
            name: name.to_string(),
            workdir: workdir.to_string(),
            engine_url: engine_url.to_string(),
            pin_form: form.as_str().to_string(),
            pin_value: pin_value.to_string(),
            key: key.to_string(),
            commit: engine.commit.to_string(),
            label: engine.label.to_string(),
            from: engine.from.to_string(),
            untracked: engine.untracked,
            wanted,
            root_exact,
            last_seen: now,
        };
        match self.consumers.iter_mut().find(|c| c.root == root) {
            Some(c) => *c = row,
            None => self.consumers.push(row),
        }
        self.build(r);
    }

    /// Upsert the build `r` resolved to alone, stamping its time.
    fn build(&mut self, r: &Recording<'_>) {
        match self.builds.iter_mut().find(|b| b.key == r.key) {
            Some(b) => b.last_used = r.now,
            None => {
                self.builds.push(Build {
                    key:        r.key.to_string(),
                    engine_url: r.engine_url.to_string(),
                    key_rev:    r.key_rev.to_string(),
                    toolchain:  r.toolchain.to_string(),
                    built_at:   r.now,
                    last_used:  r.now,
                })
            },
        }
    }

    /// Record a run of `r.root` on an engine standing in for the pin's: the time
    /// of its row is moved and the engine it names is left, since a build may
    /// have recorded a newer one meanwhile. A root with no row gets one of `r`.
    pub(crate) fn seen(&mut self, r: &Recording<'_>) {
        match self.consumers.iter_mut().find(|c| c.root == r.root) {
            Some(c) => {
                c.last_seen = r.now;
                self.build(r);
            },
            None => self.record(r),
        }
    }

    /// Whether a GC pass is due (throttled by `last_gc`).
    pub(crate) fn gc_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_gc) >= GC_INTERVAL_SECS
    }

    /// Garbage-collect the build cache. A build is removed when no live consumer
    /// resolves to its key: either no consumer pins it at all (orphan, e.g. a
    /// repo re-pinned to a newer engine), or every consumer that pins it has
    /// been idle past `retention`. The `protect` key (the build resolving
    /// this very invocation) is never removed. Consumers whose repo root no
    /// longer exists on disk are dropped first, so a deleted repo orphans its
    /// build; a consumer whose root could not be written exactly is exempt from
    /// that rule and ages out through `retention` instead. See
    /// [`Consumer::root_exact`]. Removes the on-disk build dirs and the pruned `[[build]]` rows;
    /// returns the removed keys for logging.
    // lint:allow(trait-first-signatures) reason: the removed keys for logging, owned once per pass at the launcher's std boundary. FIXME: an iterator once the callers take one.
    pub(crate) fn gc(
        &mut self,
        cache_root: &Path,
        protect: &str,
        retention: Duration,
        now: u64,
    ) -> Vec<String> {
        // A row whose root did not survive being written as text cannot be
        // checked against the disk: the rendering names no file. Keeping it is
        // the safe direction, since the retention window still ages it out.
        self.consumers
            .retain(|c| !c.root_exact || Path::new(&c.root).is_dir());
        self.last_gc = now;

        self.evict(cache_root, protect, |pinners| {
            pinners
                .iter()
                .any(|c| now.saturating_sub(c.last_seen) < retention.as_secs())
        })
    }

    /// Remove every build no consumer resolves to, at once rather than on the daily pass.
    ///
    /// A repository re-resolving to a new key leaves its old key with no consumer the moment
    /// it is recorded, so running this after every recording keeps one build per pin in use.
    /// A key some consumer still resolves to stays, however idle, for [`Registry::gc`]'s
    /// retention window. `protect` and a key being built stay as they do there.
    /// Answers how many went, for the run to say so.
    pub(crate) fn drop_unresolved(&mut self, cache_root: &Path, protect: &str) -> usize {
        self.evict(cache_root, protect, |pinners| !pinners.is_empty())
            .len()
    }

    /// Remove each build but `protect` that `keep` refuses, given the consumers resolving to it,
    /// with its directory and its row. The one body [`Registry::gc`] and
    /// [`Registry::drop_unresolved`] decide through.
    fn evict(
        &mut self,
        cache_root: &Path,
        protect: &str,
        keep: impl Fn(&[&Consumer]) -> bool,
    ) -> Vec<String> {
        let builds_dir = cache_root.join("builds");
        let mut removed = Vec::new();
        let consumers = self.consumers.clone();
        self.builds.retain(|b| {
            if b.key == protect {
                return true;
            }
            let pinners: Vec<&Consumer> = consumers.iter().filter(|c| c.key == b.key).collect();
            if keep(&pinners) {
                return true;
            }
            // orphan (no pinners) or all pinners stale: evict.
            //
            // The key is read verbatim out of a file on disk, and what it
            // reaches here is a recursive delete. A key carrying a separator or
            // a `..` would put that delete outside the cache entirely, so it is
            // checked against the only shape this crate ever writes rather than
            // trusted for having come from our own file. A registry somebody
            // hand-edited is exactly the case, and it is the cheap check.
            //
            // And a key whose build lock is held is being built right now, so
            // its directory is not the collector's to delete. The lock is tried
            // without waiting, kept while the directory goes so a launcher that
            // starts on the key meanwhile waits for the removal, and a held key
            // keeps its row for the next pass to look at again. A lock that
            // cannot be tried at all is treated the same way, since deleting
            // under a lock nobody could check is the case this exists to avoid.
            if is_build_key(&b.key) {
                match crate::cache::BuildLock::try_take(&builds_dir, &b.key) {
                    Ok(Some(_held)) => {
                        let _ = std::fs::remove_dir_all(builds_dir.join(&b.key));
                    },
                    Ok(None) | Err(_) => return true,
                }
            }
            removed.push(b.key.clone());
            false
        });
        removed
    }
}

/// One run, as the registry records it.
///
/// A struct rather than eleven parameters, ten of which are strings. Nothing
/// about `record(root, name, workdir, url, ...)` tells a caller which of them
/// it is looking at, so a transposition compiles and produces a registry whose
/// rows are quietly wrong; named fields make the same mistake a build error.
pub(crate) struct Recording<'a> {
    /// The absolute repo root, as text.
    pub root:       &'a str,
    /// Whether that text is the root exactly. See [`Consumer::root_exact`].
    pub root_exact: bool,
    /// The repo name.
    pub name:       &'a str,
    /// The absolute working directory the engine runs against, as text.
    pub workdir:    &'a str,
    /// The engine source this repo builds from.
    pub engine_url: &'a str,
    /// Which of the pin forms the repo used.
    pub form:       PinForm,
    /// The pin value, empty for a legacy pin.
    pub pin_value:  &'a str,
    /// The build key the run resolved to.
    pub key:        &'a str,
    /// The revision that key was computed from.
    pub key_rev:    &'a str,
    /// The toolchain identity folded into the key.
    pub toolchain:  &'a str,
    /// What the engine under the key is.
    pub engine:     Engine<'a>,
    /// When the engine was wanted. See [`Consumer::wanted`].
    pub wanted:     u64,
    /// Unix seconds of this run.
    pub now:        u64,
}

/// What a consumer's engine is, for a later run it may stand in on.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Engine<'a> {
    /// Its commit, or the rev as written, empty where it has none.
    pub commit:    &'a str,
    /// What it was told it is.
    pub label:     &'a str,
    /// Where it came from, by the word an engine is told.
    pub from:      &'a str,
    /// Whether a layer git does not track held the pin.
    pub untracked: bool,
}

/// One run or one build as it is told to the registry: where, for which pin, and
/// the engine it had.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ran<'a> {
    pub root:      &'a Path,
    pub workdir:   &'a Path,
    pub pin:       &'a Pin,
    pub source:    PinSource,
    /// Whether a layer git does not track held the pin.
    pub untracked: bool,
    /// When the engine was wanted. See [`Consumer::wanted`].
    pub wanted:    u64,
    pub built:     &'a crate::resolution::Built,
}

impl Ran<'_> {
    /// Hand the row of it at `now` to `with`.
    fn row<R>(&self, now: u64, with: impl FnOnce(&Recording<'_>) -> R) -> R {
        let built = self.built;
        let (form, value) = pin_form_and_value(self.pin, self.source);
        with(&Recording {
            root: &self.root.display().to_string(),
            root_exact: self.root.to_str().is_some(),
            name: self.root.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            workdir: &self.workdir.display().to_string(),
            engine_url: &self.pin.url,
            form,
            pin_value: &value,
            key: &built.key,
            key_rev: &built.resolved.key_rev,
            toolchain: &built.toolchain,
            engine: Engine {
                commit:    built.resolved.commit_text(),
                label:     built.resolved.label(),
                from:      built.from.as_str(),
                untracked: self.untracked,
            },
            wanted: self.wanted,
            now,
        })
    }
}

/// Record the engine a build of `ran` had, which no run has run yet, so it stands
/// in for the next where the pin has moved on. It takes the row of the root where
/// what that names was wanted no later, or at a time that has not come, a clock
/// set back; else a run since then had an engine of its own, which stays, and the
/// build is left to the next pass as one no consumer names. Collects nothing: a
/// run on the engine before may be about to start it. Best-effort, as every
/// recording is.
pub(crate) fn had_apart(state_root: &Path, ran: &Ran<'_>) {
    let Ok(_held) = crate::cache::BuildLock::hold(state_root, "registry") else {
        return;
    };
    let path = registry_path(state_root);
    let mut reg = Registry::load(&path);
    let now = crate::now_millis();
    ran.row(crate::now_secs(), |row| {
        let since = reg
            .consumers
            .iter()
            .find(|c| c.root == row.root)
            .is_some_and(|c| c.wanted > row.wanted && c.wanted <= now);
        if since {
            reg.build(row);
        } else {
            reg.record(row);
        }
    });
    reg.save(&path);
}

/// Whether `key` is a key this crate wrote: the 16 lowercase hex characters
/// [`crate::cache::compute_key`] produces, or the 64 of a built file's digest,
/// and nothing else.
///
/// The point is not the length. It is that a value failing this cannot contain
/// a path separator, a `..`, a leading `/`, or anything else that makes
/// `builds_dir.join(key)` denote a directory outside the cache.
pub(crate) fn is_build_key(key: &str) -> bool {
    matches!(key.len(), 16 | 64)
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a' ..= b'f').contains(&b))
}

/// The registry pin form and value for a resolved pin. Legacy overrides the
/// reference variant: a legacy pin is always a rev, but must register as legacy
/// for migration detection.
pub(crate) fn pin_form_and_value(pin: &Pin, source: PinSource) -> (PinForm, String) {
    let value = pin.reference.value().to_owned();
    let form = match source {
        PinSource::Legacy => PinForm::Legacy,
        PinSource::Config => {
            match &pin.reference {
                Reference::Version(_) => PinForm::Version,
                Reference::Range(_) => PinForm::Range,
                Reference::Branch(_) => PinForm::Branch,
                Reference::Rev(_) => PinForm::Rev,
                Reference::Tag(_) => PinForm::Tag,
            }
        },
    };
    (form, value)
}

/// Tell the registry of the run `ran` by `tell`, [`Registry::record`] for one on
/// the pin's engine and [`Registry::seen`] for one on an engine standing in, then
/// run a throttled collection pass protecting the key of the engine it runs.
/// Every step is best-effort; a registry failure never blocks the exec.
pub(crate) fn record_and_collect(
    tool: &Tool,
    cache_root: &Path,
    state_root: &Path,
    ran: &Ran<'_>,
    tell: fn(&mut Registry, &Recording<'_>),
    say: &impl Say,
) {
    let key = ran.built.key.as_str();
    let path = registry_path(state_root);
    // From the load to the save, one launcher at a time: two that interleave
    // would save over each other's rows, and the removal below would delete a
    // build the other has just recorded. Best-effort like the rest, so a lock
    // that cannot be taken skips the bookkeeping rather than racing it.
    let Ok(_held) = crate::cache::BuildLock::hold(state_root, "registry") else {
        return;
    };
    let mut reg = Registry::load(&path);
    let now = crate::now_secs();
    ran.row(now, |row| tell(&mut reg, row));
    // Every run: a build this or any repository moved off goes now, so a pin that
    // moved three times in a day does not hold three engines until the daily pass.
    let superseded = reg.drop_unresolved(cache_root, key);
    if superseded > 0 {
        say.say(&format!(
            "{}: removed {superseded} superseded engine build(s)",
            tool.short
        ));
    }
    if reg.gc_due(now) {
        let removed = reg.gc(cache_root, key, tool.cache_retention, now);
        if !removed.is_empty() {
            say.say(&format!(
                "{}: cache gc removed {} unused engine build(s)",
                tool.short,
                removed.len()
            ));
        }
        // The leftovers nothing else collects, on the same schedule: an `--engine`
        // checkout with its target, a branch's last resolution, and the scratch a
        // killed read of a built file left under `builds/`.
        crate::engine::sweep(cache_root);
        crate::pin::sweep_branch_resolutions(cache_root, tool.cache_retention);
        crate::build_scratch::sweep(cache_root);
        crate::apart::sweep(cache_root, std::time::SystemTime::now());
        // And the tool cache, which nothing else reaches. A tool has no
        // registry row to evict on, because it is named by a workspace's own
        // configuration rather than resolved through a pin, so it ages out on
        // last use instead. Without this every superseded revision, and every
        // scratch left by a fetch that died, stayed on disk forever.
        let gone = crate::extension::collect(
            cache_root,
            tool.cache_retention,
            std::time::SystemTime::now(),
        );
        if !gone.is_empty() {
            say.say(&format!(
                "{}: cache gc removed {} unused tool(s)",
                tool.short,
                gone.len()
            ));
        }
    }
    reg.save(&path);
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;

#[path = "registry_render.rs"]
mod render;
pub(crate) use render::Row;
