//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `widget config`, the query the launcher answers without the engine.
//!
//! The engine is the thing being configured and may not build, so this runs
//! before the pin is resolved, the way `locate` does. Five verbs: `path`,
//! `schema`, `get <key>`, `set <key> <value>` and `edit`. The output is
//! `key=value` lines, like `locate`, and `get` prints the source beside the
//! value, since the question behind most configuration bugs is not what the
//! value is but which of five places it came from.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use notko::{Maybe, Outcome};
use renki_config::{Origin, Part, Rendered, Store};

use super::{Cli, Texts, Toml, read_texts, resolve_all, resolve_files, row_of, user_file};
use crate::tool::Tool;

/// The subcommand, fixed: a tool with settings answers it, one without leaves
/// it to the engine.
pub(crate) const SUBCOMMAND: &str = "config";

/// Whether `args` is this query for `tool`.
pub(crate) fn is_the_config_query(tool: &Tool, args: &[OsString]) -> bool {
    !tool.settings.is_empty() && args.first().and_then(|a| a.to_str()) == Some(SUBCOMMAND)
}

/// Answer the query on standard output. `root` is the repository root where one
/// was found, for the repository's file.
pub(crate) fn answer(
    tool: &Tool,
    root: Option<&Path>,
    cli: &Cli,
    args: &[OsString],
) -> Result<(), String> {
    let user = user_file(tool)?;
    let repo = root.map(|r| r.join(tool.config_file));
    let mut out = std::io::stdout().lock();
    answer_into(&mut out, tool, &user, repo.as_deref(), cli, args)
}

/// The word of the layer `part` is, or none for the base.
pub(super) const fn word_of<'a>(part: Part<'a>) -> Option<&'a str> {
    match part {
        Part::Base => None,
        Part::Layer(name) => Some(name.word()),
    }
}

/// A source, and the layer of it where it is a file and the layer is not the
/// base: `repo`, `repo:local`.
struct Named<'a>(Origin, Option<&'a str>);

impl core::fmt::Display for Named<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.1 {
            Some(word) => write!(f, "{}:{word}", self.0),
            None => write!(f, "{}", self.0),
        }
    }
}

/// A line for each layer read of the manifest whose base is `base`, lowest
/// first, or why it does not read. A base that is not there has none.
fn layers_of(source: Origin, base: &Path) -> Result<String, String> {
    crate::read::with_manifest(base, |stack| {
        let mut lines = String::new();
        for layer in stack.layers() {
            if let Maybe::Is(layer) = layer {
                lines.push_str(&format!(
                    "{}={}\n",
                    Named(source, word_of(layer.part())),
                    base.with_file_name(layer.label()).display()
                ));
            }
        }
        Ok(lines)
    })
}

/// The lines of `config path`, and a refusal with a line for each file that does
/// not read, which leaves that file its base line alone. The refusal says whose
/// file it is and where, since the read names a layer by a name both files have.
fn paths(short: &str, user: &Path, repo: Option<&Path>) -> (String, Result<(), String>) {
    let alone = |source: Origin, base: &str| format!("{source}={base}\n");
    let (mut lines, mut refused) = (String::new(), Vec::new());
    let files = [
        (Origin::User, "your file", Some(user)),
        (
            Origin::Repo,
            "the repository's",
            repo.filter(|r| r.is_file()),
        ),
    ];
    for (source, whose, base) in files {
        let Some(base) = base else {
            lines.push_str(&alone(source, ""));
            continue;
        };
        let read = layers_of(source, base);
        match &read {
            Ok(of_it) if !of_it.is_empty() => lines.push_str(of_it),
            _ => lines.push_str(&alone(source, &base.display().to_string())),
        }
        if let Err(why) = read {
            refused.push(format!("{whose} {} does not read: {why}", base.display()));
        }
    }
    let refused = if refused.is_empty() {
        Ok(())
    } else {
        Err(refused.join(&format!("\n{short}: ")))
    };
    (lines, refused)
}

/// Answer the query into `out`: `user` is the person's file and `repo` the
/// repository's, each there or not.
fn answer_into(
    out: &mut impl Write,
    tool: &Tool,
    user: &Path,
    repo: Option<&Path>,
    cli: &Cli,
    args: &[OsString],
) -> Result<(), String> {
    let verb = args.get(1).and_then(|a| a.to_str());
    match verb {
        Some("path") => {
            let (lines, refused) = paths(tool.short, user, repo);
            out.write_all(lines.as_bytes()).map_err(|e| e.to_string())?;
            refused
        },
        Some("schema") => {
            for row in tool.settings {
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}",
                    row.key(),
                    row.kind(),
                    row.scope(),
                    row.default(),
                    row.doc()
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(())
        },
        Some("get") => {
            let key = args
                .get(2)
                .and_then(|a| a.to_str())
                .ok_or("config get takes a key")?;
            row_of(tool, key)?;
            let all = resolve_files(tool, cli, user, repo)?;
            let one = all
                .iter()
                .find(|s| s.key == key)
                .ok_or("resolved nothing for the key")?;
            writeln!(out, "{}={}", one.key, one.text).map_err(|e| e.to_string())?;
            writeln!(out, "source={}", Named(one.source, one.layer.as_deref()))
                .map_err(|e| e.to_string())?;
            Ok(())
        },
        Some("set") => {
            let key = args
                .get(2)
                .and_then(|a| a.to_str())
                .ok_or("config set takes a key and a value")?;
            let value = args
                .get(3)
                .and_then(|a| a.to_str())
                .ok_or("config set takes a key and a value")?;
            let text = set(tool, user, key, value)?;
            write_user(user, &text)?;
            writeln!(out, "{key}={value}").map_err(|e| e.to_string())?;
            writeln!(out, "file={}", user.display()).map_err(|e| e.to_string())?;
            Ok(())
        },
        Some("edit") => {
            if let Some(parent) = user.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
            }
            let editor = std::env::var_os("VISUAL")
                .or_else(|| std::env::var_os("EDITOR"))
                .unwrap_or_else(|| "vi".into());
            let status = std::process::Command::new(&editor)
                .arg(user)
                .status()
                .map_err(|e| format!("could not run {}: {e}", editor.to_string_lossy()))?;
            if !status.success() {
                return Err(format!("{} exited with {status}", editor.to_string_lossy()));
            }
            // The schema check, so a typo in the edit is refused now rather than
            // on the next run of something else.
            resolve_files(tool, cli, user, repo).map(|_| ())
        },
        _ => {
            Err(format!(
                "{} config takes one of: path, schema, get <key>, set <key> <value>, edit",
                tool.short
            ))
        },
    }
}

/// Write the person's file, creating its directory first: the first `config
/// set` on a machine is what makes `~/.config/<ns>/` exist, the same way
/// `edit` creates it before opening the editor.
pub(crate) fn write_user(user: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = user.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    std::fs::write(user, text).map_err(|e| format!("could not write {}: {e}", user.display()))
}

/// The person's file with `key` set to `value`, as text: the value checked by
/// the row's kind, rendered canonically, and written into the existing text
/// with everything else kept, comments included.
pub(crate) fn set(tool: &Tool, user: &Path, key: &str, value: &str) -> Result<String, String> {
    let row = row_of(tool, key)?;
    if !row.reads_user() {
        return Err(format!(
            "{key:?} is a repository setting and is set in the repository's {}, not the user file",
            tool.config_file
        ));
    }
    if let Outcome::Err(e) = row.check_text(value) {
        return Err(format!("{key}: {e}"));
    }
    let canonical = Canonical(row, value).to_string();
    let rendered = if row.quoted() {
        Rendered::Text(&canonical)
    } else {
        Rendered::Raw(&canonical)
    };
    let existing = match read_texts(user, None)?.user {
        Maybe::Is(t) => t,
        Maybe::Isnt => String::new(),
    };
    let mut shelves = crate::toml::Shelved::for_text(&existing);
    let doc = crate::toml::parse("the user configuration", &existing, &mut shelves)?;
    let mut out = String::with_capacity(existing.len() + 64);
    Toml::set(&doc, key, rendered, &mut out)
        .map_err(|_| "could not render the file".to_string())?;
    // and the file has to parse back with the schema still holding, which is
    // what stops a value carrying a newline from splitting a line in two
    let texts = Texts {
        user: Maybe::Is(out.clone()),
        repo: Maybe::Isnt,
    };
    let cli = Cli::take_with(Vec::new(), Vec::new())?.0;
    resolve_all(tool, &cli, &texts, user)?;
    Ok(out)
}

/// A value's canonical text through its row, so a list typed as `a, b`
/// lands in the file as `["a", "b"]`.
struct Canonical<'a>(&'a renki_config::Declared<'static, Toml>, &'a str);

impl core::fmt::Display for Canonical<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.render_text(self.1, f)
    }
}

/// The lines `config get` would print for every setting, for the tests.
#[cfg(test)]
pub(crate) fn lines(settings: &[super::ResolvedSetting]) -> String {
    let mut out = String::new();
    for s in settings {
        out.push_str(s.key);
        out.push('=');
        out.push_str(&s.text);
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
