//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The predicates' variables and refusals, and the layers git must not track.

use core::ffi::CStr;

use notko::{Maybe, Outcome};
use renki_config::{Layer, Literal, Store, Walk};
#[cfg(feature = "processes")]
use renki_config::{Meta, Part};

use crate::reader::{NAME, Reader, key_line};
use crate::{BadRead, Host, Toml, paths};
#[cfg(feature = "processes")]
use crate::{
    include::c_path,
    paths::{base_of, dir_of, listed_of},
    reader::PATH,
};

/// The words that must not be tracked: the base's list, else `defaults`'s,
/// else the default.
#[cfg(feature = "processes")]
fn untracked_holds<'r>(
    base: &Meta<'r, Toml>,
    defaults: Maybe<&Meta<'r, Toml>>,
    word: &str,
) -> bool {
    let set = match (base.untracked(), defaults.map(|d| d.untracked())) {
        (Maybe::Is(l), _) => Maybe::Is(l),
        (Maybe::Isnt, Maybe::Is(l)) => l,
        (Maybe::Isnt, Maybe::Isnt) => Maybe::Isnt,
    };
    match set {
        Maybe::Is(Literal::List(list)) => {
            let mut items = Toml::items(list);
            while let Maybe::Is(item) = items.step() {
                if matches!(item, Literal::Str(w) if w == word) {
                    return true;
                }
            }
            false
        },
        Maybe::Is(_) => false,
        Maybe::Isnt => Meta::<Toml>::UNTRACKED.contains(&word),
    }
}

impl<'r, H: Host> Reader<'r, H> {
    /// The predicates' refusal `bad`, met checking the definition `name`, at
    /// that definition's line in the base or else in `defaults`.
    pub(crate) fn definition_refused(
        base: &Layer<'r, Toml>,
        defaults: Maybe<Layer<'r, Toml>>,
        name: &str,
        bad: renki_config::BadPredicate<'r>,
    ) -> BadRead<'r> {
        let mut key = [0u8; NAME];
        let parts: [&[u8]; 2] = [b"meta.predicates.", name.as_bytes()];
        let n = paths::write(&mut key, &parts).unwrap_or_default();
        let key = core::str::from_utf8(&key[.. n]).unwrap_or_default();
        let at = match defaults {
            Maybe::Is(d)
                if Toml::shape(base.doc(), key).isnt() && Toml::shape(d.doc(), key).is() =>
            {
                d
            },
            _ => *base,
        };
        BadRead::Predicate {
            file: at.label(),
            line: key_line(at.doc(), key),
            bad,
        }
    }

    /// The variables the predicates name, copied out of the process into
    /// records on the path shelf, and each shell definition refused where no
    /// process may run.
    pub(crate) fn variables(
        &mut self,
        base: &Layer<'r, Toml>,
        defaults: Maybe<Layer<'r, Toml>>,
    ) -> Outcome<&'r [u8], BadRead<'r>> {
        let mut at = 0;
        for layer in [Maybe::Is(*base), defaults] {
            let Maybe::Is(layer) = layer else {
                continue;
            };
            let mut keys = Toml::keys(layer.doc());
            while let Maybe::Is(key) = keys.step() {
                let Some(rest) = key.strip_prefix("meta.predicates.") else {
                    continue;
                };
                #[cfg(not(feature = "processes"))]
                if let Some(name) = rest.strip_suffix(".shell")
                    && !name.contains('.')
                {
                    let mut def = [0u8; NAME];
                    let n = paths::write(&mut def, &[b"meta.predicates.", name.as_bytes()])
                        .unwrap_or_default();
                    let def = core::str::from_utf8(&def[.. n]).unwrap_or_default();
                    return Outcome::Err(BadRead::NoShell {
                        file: layer.label(),
                        line: key_line(layer.doc(), def),
                        name,
                    });
                }
                let Some(name) = rest.strip_suffix(".env") else {
                    continue;
                };
                if name.contains('.') {
                    continue;
                }
                let Maybe::Is(Literal::Str(var)) = Toml::get(layer.doc(), key) else {
                    continue;
                };
                let spare = &mut self.path.spare()[at ..];
                let n = var.len();
                if spare.len() < n + 3 || var.as_bytes().contains(&0) {
                    continue;
                }
                spare[.. n].copy_from_slice(var.as_bytes());
                spare[n] = 0;
                let (name_part, value_part) = spare.split_at_mut(n + 1);
                let Ok(cvar) = CStr::from_bytes_with_nul(name_part) else {
                    continue;
                };
                let room = value_part.len().saturating_sub(2);
                let got = match H::var(cvar, &mut value_part[1 ..= room]) {
                    Outcome::Ok(Maybe::Is(v)) => Maybe::Is(v.len()),
                    Outcome::Ok(Maybe::Isnt) => Maybe::Isnt,
                    Outcome::Err(_) => Maybe::Isnt,
                };
                let len = match got {
                    Maybe::Is(len) => {
                        value_part[0] = b'1';
                        len
                    },
                    Maybe::Isnt => {
                        value_part[0] = b'0';
                        0
                    },
                };
                value_part[1 + len] = 0;
                at += n + 1 + 1 + len + 1;
            }
        }
        Outcome::Ok(self.path.keep(at))
    }

    /// Each found layer git must not track, checked where processes run, in
    /// the order the layers were found; whether the check ran.
    pub(crate) fn untracked(
        &mut self,
        base: &Layer<'r, Toml>,
        defaults: Maybe<Layer<'r, Toml>>,
    ) -> Outcome<bool, BadRead<'r>> {
        #[cfg(not(feature = "processes"))]
        {
            let _ = (base, defaults);
            Outcome::Ok(false)
        }
        #[cfg(feature = "processes")]
        {
            let defaults_meta = defaults.map(|d| *d.meta());
            for i in (0 .. self.front).chain(self.back .. self.slots.len()) {
                let Maybe::Is(layer) = self.slots[i] else {
                    continue;
                };
                let Part::Layer(n) = layer.part() else {
                    continue;
                };
                if !untracked_holds(base.meta(), defaults_meta.as_ref(), n.word()) {
                    continue;
                }
                let label = layer.label().as_bytes();
                let mut dir = [0u8; PATH];
                let bdir = self.bdir;
                let Maybe::Is(dir) = c_path(&mut dir, &listed_of(bdir, dir_of(label))) else {
                    continue;
                };
                let mut command = [0u8; PATH];
                let mut quoted = [0u8; PATH];
                let Maybe::Is(q) = quote(base_of(label), &mut quoted) else {
                    continue;
                };
                let parts: [&[u8]; 3] =
                    [b"git ls-files --error-unmatch -- ", &quoted[.. q], b" 2>/dev/null"];
                let Maybe::Is(command) = c_path(&mut command, &parts) else {
                    continue;
                };
                if let Outcome::Ok(Maybe::Is(0)) = H::shell(dir, command) {
                    return Outcome::Err(BadRead::Tracked {
                        file: layer.label(),
                        word: n.word(),
                    });
                }
            }
            Outcome::Ok(true)
        }
    }
}

/// `s` in single quotes for the shell, each quote in it closed, escaped and
/// opened again; its length in `into`.
#[cfg(feature = "processes")]
fn quote(s: &[u8], into: &mut [u8]) -> Maybe<usize> {
    let mut at = 0;
    let mut put = |b: &[u8], at: &mut usize| -> bool {
        match into.get_mut(*at .. *at + b.len()) {
            Some(to) => {
                to.copy_from_slice(b);
                *at += b.len();
                true
            },
            None => false,
        }
    };
    if !put(b"'", &mut at) {
        return Maybe::Isnt;
    }
    for c in s {
        let ok = if *c == b'\'' {
            put(b"'\\''", &mut at)
        } else {
            put(core::slice::from_ref(c), &mut at)
        };
        if !ok {
            return Maybe::Isnt;
        }
    }
    if !put(b"'", &mut at) {
        return Maybe::Isnt;
    }
    Maybe::Is(at)
}
