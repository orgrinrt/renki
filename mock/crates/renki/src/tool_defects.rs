//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The checks of a descriptor that compare one of its names with another: the command table,
//! the names read out of a repository's config, and the name of the `pin` query. Each is const,
//! so a tool settles it at build time with the rest of [`Tool::defect`].

use renki_config::{Kind, PathText, Text};

use super::{Cli, Tool, const_str_eq};

impl Tool {
    /// The first thing wrong with the command table, or `None`.
    ///
    /// An empty name is matched by every bare argument, so the launcher
    /// answers the command instead of passing the argument to the engine. A
    /// name the crate's own queries take is unreachable, since those are
    /// tried first: `locate`'s subcommand, and `config` where the tool has
    /// settings, and the `pin` query. Two commands of one name is the same
    /// defect between themselves, decided by table order rather than by
    /// anything declared.
    pub(super) const fn commands_defect(&self) -> Option<&'static str> {
        let mut i = 0;
        while i < self.commands.len() {
            let name = self.commands[i].name;
            if name.is_empty() {
                return Some(
                    "a command's name is empty, so the launcher answers an empty argument \
                     and the engine never sees it",
                );
            }
            if let Some(l) = self.locate
                && const_str_eq(name, l.subcommand)
            {
                return Some(
                    "a command is named the same as locate's subcommand, which is tried first, \
                     so the command never runs",
                );
            }
            if !self.settings.is_empty() && const_str_eq(name, crate::config::query::SUBCOMMAND) {
                return Some(
                    "a command is named `config`, which a tool with settings answers first, \
                     so the command never runs",
                );
            }
            if let Some(q) = self.pin_query
                && const_str_eq(name, q)
            {
                return Some(
                    "a command is named the same as pin_query, which is tried first, so the \
                     command never runs",
                );
            }
            // The flags come off the arguments before the table is looked
            // at, wherever they sit, so a command named after one is taken
            // as the flag: the directory flag vanishes with no message, the
            // engine flag is refused as a flag with nothing after it, and
            // `--cfg` swallows what follows as a value.
            if const_str_eq(name, self.dir_flag) {
                return Some(
                    "a command is named the same as dir_flag, which is stripped before the \
                     table is read, so the command vanishes",
                );
            }
            if const_str_eq(name, self.engine_flag) {
                return Some(
                    "a command is named the same as engine_flag, which is taken off before the \
                     table is read, so the command is refused as a flag with no path after it",
                );
            }
            if !self.settings.is_empty() && const_str_eq(name, Cli::CFG_FLAG) {
                return Some(
                    "a command is named `--cfg`, which a tool with settings takes off before \
                     the table is read, so the command is swallowed as a flag",
                );
            }
            let mut j = 0;
            while j < i {
                if const_str_eq(name, self.commands[j].name) {
                    return Some(
                        "two commands share a name, so the second is unreachable and which \
                         one runs is decided by table order",
                    );
                }
                j += 1;
            }
            i += 1;
        }
        None
    }

    /// Whether a first argument `name` is answered by the launcher or taken off as a
    /// flag of its own, so the engine never sees it.
    const fn takes(&self, name: &str) -> bool {
        if let Some(l) = self.locate
            && const_str_eq(name, l.subcommand)
        {
            return true;
        }
        if let Some(q) = self.pin_query
            && const_str_eq(name, q)
        {
            return true;
        }
        if !self.settings.is_empty()
            && (const_str_eq(name, crate::config::query::SUBCOMMAND)
                || const_str_eq(name, Cli::CFG_FLAG))
        {
            return true;
        }
        let mut i = 0;
        while i < self.commands.len() {
            if const_str_eq(name, self.commands[i].name) {
                return true;
            }
            i += 1;
        }
        const_str_eq(name, self.dir_flag) || const_str_eq(name, self.engine_flag)
    }

    /// The first thing wrong with [`Tool::outside`], or `None`.
    ///
    /// Its verbs are the engine's, so one the launcher takes is never run by it. Its
    /// setting is the person's alone, since a repository's file is not read where
    /// there is no repository and a value there would say nothing.
    pub(super) const fn outside_defect(&self) -> Option<&'static str> {
        let Some(outside) = self.outside else {
            return None;
        };
        if outside.verbs.is_empty() {
            return Some("outside.verbs is empty, so no run ever falls back on its root");
        }
        let mut i = 0;
        while i < outside.verbs.len() {
            if outside.verbs[i].is_empty() {
                return Some("a verb of outside is empty, which is no verb of an engine");
            }
            if self.takes(outside.verbs[i]) {
                return Some(
                    "a verb of outside is one the launcher answers itself or takes off as a flag, \
                     so it never reaches the engine",
                );
            }
            i += 1;
        }
        let mut i = 0;
        while i < self.settings.len() {
            let row = &self.settings[i];
            if const_str_eq(row.key(), outside.setting) {
                if row.reads_repo() {
                    return Some(
                        "the setting outside names may be set by a repository, and it is read \
                         where there is none",
                    );
                }
                if !const_str_eq(row.kind(), <Text as Kind>::NAME)
                    && !const_str_eq(row.kind(), <PathText as Kind>::NAME)
                {
                    return Some(
                        "the setting outside names is neither text nor a path, so it names no root",
                    );
                }
                return None;
            }
            i += 1;
        }
        Some("the setting outside names is not declared, so it can name no root")
    }

    /// The first thing wrong with the name of the `pin` query, or `None`.
    ///
    /// An empty name is matched by every bare argument, so the launcher
    /// answers the query instead of passing the argument to the engine. A name
    /// another query of the crate takes is one of the two unreachable: `locate`'s
    /// subcommand, tried first, and `config` where the tool has settings. A name
    /// that is a launcher flag is taken off the arguments before the query is
    /// looked for.
    pub(super) const fn pin_query_defect(&self) -> Option<&'static str> {
        let Some(name) = self.pin_query else {
            return None;
        };
        if name.is_empty() {
            return Some(
                "pin_query is empty, so the launcher answers an empty argument and the \
                 engine never sees it",
            );
        }
        if let Some(l) = self.locate
            && const_str_eq(name, l.subcommand)
        {
            return Some(
                "pin_query is the same as locate's subcommand, which is tried first, so the \
                 pin query never runs",
            );
        }
        if !self.settings.is_empty() && const_str_eq(name, crate::config::query::SUBCOMMAND) {
            return Some(
                "pin_query is `config`, which a tool with settings answers first, so the pin \
                 query never runs",
            );
        }
        if const_str_eq(name, self.dir_flag) {
            return Some(
                "pin_query is the same as dir_flag, which is stripped before the query is \
                 looked for, so the pin query vanishes",
            );
        }
        if const_str_eq(name, self.engine_flag) {
            return Some(
                "pin_query is the same as engine_flag, which is taken off before the query is \
                 looked for, so the pin query is refused as a flag with no path after it",
            );
        }
        if !self.settings.is_empty() && const_str_eq(name, Cli::CFG_FLAG) {
            return Some(
                "pin_query is `--cfg`, which a tool with settings takes off before the query \
                 is looked for, so the pin query is swallowed as a flag",
            );
        }
        None
    }

    /// Whether two of the names read out of the repo's config are the same
    /// string.
    ///
    /// Six names come out of one document of the repo's config: the five pin
    /// keys and the working directory's. A collision between two of them is not a
    /// duplicated line in a config, it is one line answering two questions,
    /// and which answer wins is decided by the order the reader happens to try
    /// them in rather than by anything a descriptor said.
    ///
    /// Both halves do real damage. Two pin keys the same and the more specific
    /// form wins, so `version` spelled the same as `tag` is read as a tag,
    /// which skips the registry attempt and the `version_tags` rewrite and
    /// fetches a different artifact under the same config. The working
    /// directory sharing a pin key means one string is both a path and a
    /// revision.
    ///
    /// Separate from the emptiness checks because it is a different
    /// question: those ask whether a name can be used at all, this asks
    /// whether two of them mean the same thing.
    pub(super) const fn config_keys_collide(&self) -> Option<&'static str> {
        let k = &self.pin_keys;
        // Written out rather than looped, because a `const fn` cannot build the
        // array of `&str` this would iterate over, and the pairs are few.
        let names: [&'static str; 6] =
            [k.version, k.rev, k.tag, k.branch, k.git, match self.workdir {
                // A tool with no working directory has five names to compare,
                // and repeating one of them against itself is the cheapest way
                // to say so in a const context: it collides with nothing new.
                Some(w) => w.key,
                None => k.version,
            }];
        let mut i = 0;
        while i < names.len() {
            let mut j = i + 1;
            while j < names.len() {
                // The workdir slot standing in as `version` is the one pair
                // that must not count, and it is exactly `i == 0, j == 5`.
                let stand_in = i == 0 && j == 5 && self.workdir.is_none();
                if !stand_in && const_str_eq(names[i], names[j]) {
                    return Some(
                        "two of the names read out of a repo's config are the same string, \
                         so one line answers two questions and which one wins is decided by \
                         the order they are tried in",
                    );
                }
                j += 1;
            }
            i += 1;
        }
        None
    }
}

#[cfg(test)]
#[path = "tool_defects_tests.rs"]
mod tests;
