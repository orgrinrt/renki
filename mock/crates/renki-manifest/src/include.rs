//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The base's directory listed and each include followed, in byte order of the names.

use core::ffi::CStr;

use notko::{Maybe, Outcome};
use renki_config::{Literal, Part, Store, Walk, glob_matches, layer_of};

use crate::paths::{self, base_of, dir_of, join_label, join2, listed_of};
use crate::reader::{NAME, PATH, Reader, key_line};
use crate::{BadRead, Host, Newline, Toml};

/// Why listing a directory failed: there is none, or it cannot be listed.
enum Unlisted {
    NoDirectory,
    Refused,
}

/// `parts` and a NUL in `into`, as a path the host takes.
pub(crate) fn c_path<'b>(into: &'b mut [u8; PATH], parts: &[&[u8]]) -> Maybe<&'b CStr> {
    match paths::write(&mut into[.. PATH - 1], parts) {
        Maybe::Is(n) => {
            into[n] = 0;
            match CStr::from_bytes_with_nul(&into[..= n]) {
                Ok(c) => Maybe::Is(c),
                Err(_) => Maybe::Isnt,
            }
        },
        Maybe::Isnt => Maybe::Isnt,
    }
}

/// The smallest entry of `dir` above `after` that `take` keeps, copied into
/// `into`, and its length; `Isnt` where none is left.
fn next_name<H: Host>(
    dir: &CStr,
    after: &[u8],
    into: &mut [u8; NAME],
    take: impl Fn(&[u8]) -> bool,
) -> Outcome<Maybe<usize>, Unlisted> {
    let mut best: Maybe<usize> = Maybe::Isnt;
    let listed = H::list(dir, |name| {
        let b = name.to_bytes();
        if b.len() >= NAME || b <= after || !take(b) {
            return;
        }
        if let Maybe::Is(n) = best
            && b >= &into[.. n]
        {
            return;
        }
        into[.. b.len()].copy_from_slice(b);
        best = Maybe::Is(b.len());
    });
    match listed {
        Outcome::Ok(()) => Outcome::Ok(best),
        Outcome::Err(BadRead::Os {
            errno,
            ..
        }) if errno == libc::ENOENT || errno == libc::ENOTDIR => {
            Outcome::Err(Unlisted::NoDirectory)
        },
        Outcome::Err(_) => Outcome::Err(Unlisted::Refused),
    }
}

impl<'r, H: Host> Reader<'r, H> {
    /// Whether `name` is of the shape of a file of this manifest:
    /// `name.` first and the extension last.
    pub(crate) fn shaped(&self, name: &[u8]) -> bool {
        let ext = Toml::extension().as_bytes();
        name.len() > self.name.len() + 1
            && name.starts_with(self.name.as_bytes())
            && name[self.name.len()] == b'.'
            && name.ends_with(ext)
    }

    /// The layers beside the base, in byte order of their names: `defaults`
    /// alone on the first pass, every other on the second. Every name of the
    /// shape is checked on both.
    pub(crate) fn beside(&mut self, defaults: bool) -> Outcome<(), BadRead<'r>> {
        let mut dir = [0u8; PATH];
        let bdir = self.bdir;
        let Maybe::Is(dir) = c_path(&mut dir, &listed_of(bdir, b"")) else {
            return Outcome::Err(BadRead::Unlisted {
                file: self.base.text(),
            });
        };
        let (mut after, mut name) = ([0u8; NAME], [0u8; NAME]);
        let mut had = 0;
        loop {
            let n = match next_name::<H>(dir, &after[.. had], &mut name, |b| self.shaped(b)) {
                Outcome::Ok(Maybe::Is(n)) => n,
                Outcome::Ok(Maybe::Isnt) => return Outcome::Ok(()),
                Outcome::Err(_) => {
                    return Outcome::Err(BadRead::Unlisted {
                        file: self.base.text(),
                    });
                },
            };
            after[.. n].copy_from_slice(&name[.. n]);
            had = n;
            if name[.. n].contains(&b'\n') {
                return Outcome::Err(BadRead::Newline {
                    at: Newline::Name(self.base.text()),
                });
            }
            let Ok(text) = core::str::from_utf8(&name[.. n]) else {
                continue;
            };
            // a name it refuses is kept, so the refusal can name it
            let probe = match layer_of::<Toml>(self.name, text) {
                Outcome::Ok(p) => p.map(|p| matches!(p, Part::Layer(w) if w.is_defaults())),
                Outcome::Err(_) => Maybe::Is(false),
            };
            let wanted = match probe {
                Maybe::Isnt => continue,
                Maybe::Is(is_defaults) => is_defaults == defaults,
            };
            let refused = layer_of::<Toml>(self.name, text).is_err();
            if !wanted && !refused {
                continue;
            }
            let f = match self.file(&[&name[.. n]], self.base.label) {
                Outcome::Ok(f) => f,
                Outcome::Err(e) => return Outcome::Err(e),
            };
            let part = match self.part_of(f.text(), f.text()) {
                Outcome::Ok(Maybe::Is(p)) => p,
                Outcome::Ok(Maybe::Isnt) => continue,
                Outcome::Err(e) => return Outcome::Err(e),
            };
            if let Outcome::Err(e) = self.found(f, part, true) {
                return Outcome::Err(e);
            }
        }
    }

    /// The includes of the read layer at `i`, each match found.
    pub(crate) fn includes(&mut self, i: usize) -> Outcome<(), BadRead<'r>> {
        let Maybe::Is(layer) = self.slots[i] else {
            return Outcome::Ok(());
        };
        let Maybe::Is(Literal::List(list)) = layer.meta().include() else {
            return Outcome::Ok(());
        };
        let key = "meta.overlays.include";
        let line = key_line(layer.doc(), key);
        let label = layer.label();
        let dl = dir_of(label.as_bytes());
        let mut items = Toml::items(list);
        while let Maybe::Is(item) = items.step() {
            let Literal::Str(entry) = item else {
                continue;
            };
            if entry.contains('\n') {
                return Outcome::Err(BadRead::Newline {
                    at: Newline::Entry(label, line),
                });
            }
            let slash = entry.ends_with('/');
            let mut full = [0u8; PATH];
            let (dir_len, pat): (usize, &[u8]) = if slash {
                let parts = join_label(dl, &entry.as_bytes()[.. entry.len() - 1]);
                let Maybe::Is(n) = paths::write(&mut full, &parts) else {
                    continue;
                };
                (n, b"*")
            } else {
                let parts = join_label(dl, entry.as_bytes());
                let Maybe::Is(n) = paths::write(&mut full, &parts) else {
                    continue;
                };
                (dir_of(&full[.. n]).len(), base_of(&full[.. n]))
            };
            let mut pattern = [0u8; NAME];
            let pn = pat.len().min(NAME);
            pattern[.. pn].copy_from_slice(&pat[.. pn]);
            let dir_bytes: [u8; PATH] = full;
            let dir_label = &dir_bytes[.. dir_len];
            if let Outcome::Err(e) =
                self.matches(dir_label, &pattern[.. pn], slash, entry, label, line)
            {
                return Outcome::Err(e);
            }
        }
        Outcome::Ok(())
    }

    /// Every name of the directory `dir_label` that `pattern` matches, found
    /// as an include of the file `label` at `line` reached it.
    fn matches(
        &mut self,
        dir_label: &[u8],
        pattern: &[u8],
        slash: bool,
        entry: &'r str,
        label: &'r str,
        line: usize,
    ) -> Outcome<(), BadRead<'r>> {
        let mut dir = [0u8; PATH];
        let bdir = self.bdir;
        let Maybe::Is(dir) = c_path(&mut dir, &listed_of(bdir, dir_label)) else {
            return Outcome::Ok(());
        };
        let Ok(pattern) = core::str::from_utf8(pattern) else {
            return Outcome::Ok(());
        };
        let take = |b: &[u8]| core::str::from_utf8(b).is_ok_and(|n| glob_matches(pattern, n));
        let (mut after, mut name) = ([0u8; NAME], [0u8; NAME]);
        let mut had = 0;
        loop {
            let n = match next_name::<H>(dir, &after[.. had], &mut name, take) {
                Outcome::Ok(Maybe::Is(n)) => n,
                Outcome::Ok(Maybe::Isnt) => return Outcome::Ok(()),
                Outcome::Err(Unlisted::NoDirectory) if !slash => return Outcome::Ok(()),
                Outcome::Err(Unlisted::NoDirectory) => {
                    return Outcome::Err(BadRead::NoDirectory {
                        file: label,
                        line,
                        entry,
                    });
                },
                Outcome::Err(Unlisted::Refused) => {
                    return Outcome::Err(BadRead::CannotList {
                        file: label,
                        line,
                        entry,
                    });
                },
            };
            after[.. n].copy_from_slice(&name[.. n]);
            had = n;
            let m = &name[.. n];
            if m.contains(&b'\n') && (!slash || self.shaped(m)) {
                return Outcome::Err(BadRead::Newline {
                    at: Newline::Matched(label, line),
                });
            }
            let f = match self.file(&join2(dir_label, m), self.base.label) {
                Outcome::Ok(f) => f,
                Outcome::Err(e) => return Outcome::Err(e),
            };
            let text = f.text();
            let named = &text[text.len() - n ..];
            match self.part_of(named, text) {
                Outcome::Ok(Maybe::Is(part)) => {
                    if let Outcome::Err(e) = self.found(f, part, false) {
                        return Outcome::Err(e);
                    }
                },
                Outcome::Ok(Maybe::Isnt) if slash => {},
                Outcome::Ok(Maybe::Isnt) => {
                    return Outcome::Err(BadRead::NoLayer {
                        file: label,
                        line,
                        matched: text,
                        base: self.base.text(),
                    });
                },
                Outcome::Err(e) => return Outcome::Err(e),
            }
        }
    }
}
