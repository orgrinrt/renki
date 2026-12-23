//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `<short> pin`, the query the launcher answers about a checkout's pin without running the
//! engine: what the pin resolved to, where that came from and what is newer. `pin check` asks
//! the remote for newer engines now and records the answer; `pin update` moves the lock.
//!
//! The query writes nothing. A lock that agrees with the pin is the answer; with none it resolves
//! as a run would and writes no lock, since a lock names only a commit whose engine was had.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use renki_config::Commit;

use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::follow::{self, Record, Standing};
use crate::lock::Locked;
use crate::pin::{self, Reference, Resolved};
use crate::pin_build::{self, Having};
use crate::remote::Unanswered;
use crate::resolution::{Asking, PinAt, Run, unasked};
use crate::say::Say;
use crate::tool::Tool;
use crate::{apart, cache, discover};

/// Whether `args` is this query for `tool`.
pub(crate) fn is_the_pin_query(tool: &Tool, args: &[OsString]) -> bool {
    tool.pin_query
        .is_some_and(|name| args.first().and_then(|a| a.to_str()) == Some(name))
}

/// What a pin stands at, and where that came from.
struct Stand {
    resolved: Resolved,
    tag:      Option<String>,
    version:  Option<String>,
    from:     &'static str,
    /// The engine kept for it, looked for once, since the look can ask for the toolchain.
    engine:   Option<PathBuf>,
}

/// What the pin of `at` stands at: the lock where it holds the pin, else what the remote says,
/// else what an earlier launcher kept or a branch last resolved to. Writes nothing.
fn stand(
    tool: &Tool,
    at: &PinAt,
    run: &Run<'_, impl Say>,
    deadline: Duration,
) -> Result<Stand, String> {
    let (pin, short) = (&at.pin, tool.short);
    let lock = at.lock.display().to_string();
    let held = if at.untracked.is_none() {
        Locked::read(&at.lock).map_err(|line| {
            format!("{short}: {lock} does not read: {line}; `{short} pin update` writes it again")
        })?
    } else {
        None
    };
    if let Some(l) = held.as_ref().filter(|l| l.is_of(&pin.reference, &pin.url)) {
        let resolved = pin::of_lock(tool, pin, l);
        return Ok(Stand {
            tag: l.tag().map(str::to_string),
            version: l.version().map(str::to_string),
            from: "lock",
            engine: run.kept_engine(&resolved),
            resolved,
        });
    }
    let override_or = |tracked: &'static str| {
        if at.untracked.is_some() { "override" } else { tracked }
    };
    match pin::ask(tool, pin, &ThisProcess, deadline) {
        Ok(answer) => {
            let resolved = pin::of_answer(tool, pin, &answer);
            Ok(Stand {
                tag: answer.tag,
                version: answer.version,
                from: override_or("remote"),
                engine: run.kept_engine(&resolved),
                resolved,
            })
        },
        Err(Unanswered::NotThere(line)) => Err(line),
        Err(Unanswered::Unasked(why)) => {
            if let Some(resolved) = pin::kept_from_before(pin)
                && let Some(engine) = run.kept_engine(&resolved)
            {
                return Ok(Stand {
                    resolved,
                    tag: None,
                    version: None,
                    from: "before-lock",
                    engine: Some(engine),
                });
            }
            if let Reference::Branch(b) = &pin.reference
                && let Some(head) = pin::last_resolution(run.cache_root, &pin.url, b)
            {
                let answer = crate::remote::Answer {
                    commit:  head.into(),
                    tag:     None,
                    version: None,
                };
                let resolved = pin::of_answer(tool, pin, &answer);
                return Ok(Stand {
                    tag: None,
                    version: None,
                    from: override_or("before-lock"),
                    engine: run.kept_engine(&resolved),
                    resolved,
                });
            }
            Err(unasked(tool, pin, &lock, held.as_ref(), &why))
        },
    }
}

/// The `key=value` lines of the query for `stand`, `record` the last ask of newer engines.
fn lines(at: &PinAt, stand: &Stand, record: Option<&Record>) -> String {
    let pin = &at.pin;
    let follows = follow::follows(&pin.reference);
    let engine = stand
        .engine
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let record = record.filter(|_| follows);
    let known = record.map_or_else(|| "never".to_string(), Record::known_text);
    let (asked, answered, inside, outside, head) = match record {
        Some(r) => {
            (
                r.asked.to_string(),
                if r.answered { "yes" } else { "no" },
                r.newer_inside.as_str(),
                r.newer_outside.as_str(),
                r.newer_head.as_ref().map_or("", Commit::as_str),
            )
        },
        None => ("never".to_string(), "", "", "", ""),
    };
    format!(
        "form={}\nvalue={}\nurl={}\ncommit={}\ntag={}\nversion={}\nfrom={}\ntarget={}\nbuilt={}\n\
         engine={engine}\nfollows={}\nasked={asked}\nanswered={answered}\nnewer_inside={inside}\n\
         newer_outside={outside}\nnewer_head={head}\nknown={known}\n",
        pin.reference.form(),
        pin.reference.value(),
        pin.url,
        stand.resolved.commit_text(),
        stand.tag.as_deref().unwrap_or(""),
        stand.version.as_deref().unwrap_or(""),
        stand.from,
        crate::target::TARGET,
        crate::built_route::standing(&at.built, stand.resolved.commit.as_ref()).word(),
        if follows { "yes" } else { "no" },
    )
}

/// The directories a pin query reads: where engines are kept, where the last ask of newer
/// engines is recorded, and the repository the pin is of.
pub(crate) struct Places<'p> {
    pub(crate) cache_root: &'p Path,
    pub(crate) state_root: &'p Path,
    pub(crate) root:       &'p Path,
}

/// `pin`: what the pin of `at` stands at and the last ask of newer engines, as lines. Writes
/// nothing.
pub(crate) fn shown(
    tool: &Tool,
    at: &PinAt,
    places: &Places<'_>,
    deadline: Duration,
    say: &impl Say,
) -> Result<String, String> {
    let Places {
        cache_root,
        state_root,
        root,
    } = *places;
    let run = Run {
        tool,
        pin: &at.pin,
        cache_root,
        root,
        built: &at.built,
        say,
    };
    let stand = stand(tool, at, &run, deadline)?;
    let record = follow::held(
        state_root,
        &at.lock,
        &at.pin,
        stand.resolved.commit.as_ref(),
    );
    Ok(lines(at, &stand, record.as_ref()))
}

/// `pin check`: ask the remote now for newer engines than the pin stands at, record the answer
/// and give the lines of `pin`. A pin that follows nothing asks nothing and records nothing. The
/// only thing written is the record; no lock moves.
pub(crate) fn checked(
    tool: &Tool,
    at: &PinAt,
    places: &Places<'_>,
    now: u64,
    deadline: Duration,
    say: &impl Say,
) -> Result<String, String> {
    let Places {
        cache_root,
        state_root,
        root,
    } = *places;
    let run = Run {
        tool,
        pin: &at.pin,
        cache_root,
        root,
        built: &at.built,
        say,
    };
    let stand = stand(tool, at, &run, deadline)?;
    let standing = Standing {
        commit:  stand.resolved.commit.as_ref(),
        version: stand.version.as_deref(),
    };
    let before = follow::held(state_root, &at.lock, &at.pin, standing.commit);
    // An answer that is no commit is said and leaves no record.
    let record = follow::ask(
        tool,
        &at.pin,
        &standing,
        before,
        &ThisProcess,
        now,
        deadline,
    )
    .unwrap_or_else(|line| {
        say.say(&line);
        None
    });
    if let Some(r) = &record {
        let written = follow::record_path(state_root, &at.lock)
            .ok_or_else(|| "the lock's directory is not there".to_string())
            .and_then(|path| follow::write(&path, r));
        if let Err(why) = written {
            say.say(&format!(
                "{}: the ask could not be recorded ({why})",
                tool.short
            ));
        }
    }
    Ok(lines(at, &stand, record.as_ref()))
}

/// What the words after the query's name ask.
#[derive(Debug, Clone, Copy)]
enum Asked {
    /// None: what the pin stands at.
    Shown,
    /// `check`: the same, the remote asked now.
    Checked,
    /// `update`: the lock moved.
    Updated,
    /// `build`: the pin's own engine had.
    Built,
}

/// What `<short> pin`, `pin check`, `pin update` or `pin build` is asked, and its answer on the
/// terminal.
pub(crate) fn answer(tool: &Tool, args: &[OsString]) -> Result<(), String> {
    let name = tool.pin_query.unwrap_or_default();
    let words: Option<Vec<&str>> = args[1 ..].iter().map(|a| a.to_str()).collect();
    let asked = match words.as_deref() {
        Some([]) => Asked::Shown,
        Some(["check"]) => Asked::Checked,
        Some(["update"]) => Asked::Updated,
        Some([pin_build::VERB]) => Asked::Built,
        // The launcher that starts the build of a run reads nothing of the repository.
        Some([pin_build::VERB, apart::LEAVE]) => return apart::leave(tool),
        Some([pin_build::VERB, apart::WANTED]) => return have_the_wanted(tool),
        _ => {
            return Err(format!(
                "{} {name} takes no argument, `check`, `update` or `{}`",
                tool.short,
                pin_build::VERB
            ));
        },
    };
    let root = discover::repo_root(tool).ok_or_else(|| discover::no_root(tool))?;
    having(tool, &root, &crate::say::stderr(), |having| {
        answered(asked, having)
    })
}

/// The build a run started apart: what its checkout wants had. The files of the repository are read
/// for each, inside what makes a failure of it, so one that does not read is left as one.
fn have_the_wanted(tool: &Tool) -> Result<(), String> {
    let root = discover::repo_root(tool).ok_or_else(|| discover::no_root(tool))?;
    let err = crate::say::stderr();
    let apart = apart::Apart::of(&cache::cache_root(tool)?, &root);
    apart.have_the_wanted(&err, |want| {
        having(tool, &root, &err, |having| {
            having.wanted(want, &apart, &ASKING, cache::ensure_built)
        })
    })
}

/// How a query asks the remote.
const ASKING: Asking<'static, ThisProcess> = Asking::new(&ThisProcess, ASK_DEADLINE);

/// Read the pin of the checkout at `root` and hand `with` where its engine is had.
fn having<S: Say>(
    tool: &Tool,
    root: &Path,
    say: &S,
    with: impl FnOnce(&Having<'_, S>) -> Result<(), String>,
) -> Result<(), String> {
    let found = discover::locate_config(tool, root)?;
    let files = match &found {
        Some((config_path, _)) => crate::run_files::PinFiles::read(tool, config_path),
        None => crate::run_files::PinFiles::none(tool),
    };
    let (located, workdir) = files.located(tool, root, found);
    let (at, source) =
        crate::pin_source::resolve_pin(tool, located.as_ref(), root, &workdir, &files)?;
    with(&Having {
        tool,
        at: &at,
        source,
        cache_root: &cache::cache_root(tool)?,
        state_root: &cache::state_root(tool)?,
        root,
        workdir: &workdir,
        say,
    })
}

/// Answer what a person asks of the pin `having` is for.
fn answered(asked: Asked, having: &Having<'_, impl Say>) -> Result<(), String> {
    let Having {
        tool,
        at,
        cache_root,
        state_root,
        root,
        say,
        ..
    } = *having;
    let places = Places {
        cache_root,
        state_root,
        root,
    };
    let text = match asked {
        Asked::Built => {
            say.say(&having.waited_for(&ASKING, cache::ensure_built)?);
            return Ok(());
        },
        Asked::Updated => {
            let build = cache::ensure_built;
            say.say(&crate::pin_update::updated(
                tool, at, cache_root, root, &ASKING, say, build,
            )?);
            return Ok(());
        },
        Asked::Checked => checked(tool, at, &places, crate::now_secs(), ASK_DEADLINE, say)?,
        Asked::Shown => shown(tool, at, &places, ASK_DEADLINE, say)?,
    };
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| format!("could not write the answer: {e}"))
}

#[cfg(test)]
#[path = "pin_query_tests.rs"]
mod tests;
