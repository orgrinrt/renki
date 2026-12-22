//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The look at a built file before it is made executable: whether this
//! target can run it, answered from the first bytes of the file and the first
//! bytes of the launcher's own executable.
//!
//! The standard library's `exec` calls the C library's `execvp`, which on glibc
//! runs a file the kernel refuses with `ENOEXEC` as a script of `/bin/sh`. A
//! file of no format this machine runs would then replace the launcher with a
//! shell, so it is kept out when it is placed.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

/// How many bytes of a file the look reads: through `e_machine` of an ELF header, and past
/// `filetype` of a Mach-O one.
pub(crate) const HEADER: usize = 20;

const SCRIPT: &[u8] = b"#!";
const ELF: &[u8] = b"\x7fELF";
/// The kinds of ELF file the kernel loads: `ET_EXEC` and `ET_DYN`.
const ELF_PROGRAM: [u16; 2] = [2, 3];
/// The thin Mach-O magics whose words are big-endian.
const THIN_BIG: [&[u8]; 2] = [b"\xfe\xed\xfa\xce", b"\xfe\xed\xfa\xcf"];
/// The thin Mach-O magics whose words are little-endian.
const THIN_LITTLE: [&[u8]; 2] = [b"\xce\xfa\xed\xfe", b"\xcf\xfa\xed\xfe"];
/// The fat Mach-O magic, of the header of 32 bits. The one of 64 bits, `ca fe ba bf`, is claimed by
/// no part of the kernel, which answers it with `ENOEXEC`.
const FAT: &[u8] = b"\xca\xfe\xba\xbe";
/// The one kind of Mach-O file the kernel loads as a program: `MH_EXECUTE`.
const MACH_O_PROGRAM: u32 = 2;

/// Why a file is no executable this target runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unrunnable {
    /// The file holds nothing.
    Empty,
    /// The file is neither a script nor of the launcher's executable format.
    Format,
    /// An ELF file of another class or byte order than the launcher's.
    WordSize,
    /// An ELF file of another `e_machine` than the launcher's.
    Machine,
    /// A file of the launcher's format whose header says it is no program.
    Kind,
}

impl Unrunnable {
    /// The reason a run says, in the parentheses of its line.
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Unrunnable::Empty => "it is empty",
            Unrunnable::Format => "it is neither a script nor of the launcher's executable format",
            Unrunnable::WordSize => "it is for another word size or byte order",
            Unrunnable::Machine => "it is for another machine",
            Unrunnable::Kind => "it is a library, an object file or a core dump and no program",
        }
    }
}

/// Whether the file whose first bytes are `file` is one this target runs, given
/// the first bytes of the launcher's own executable, `launcher`.
///
/// A file beginning `#!` is a script and is taken. Where the launcher is an
/// ELF file the file is taken where it is one with the same class, byte order
/// and machine, of a kind the kernel loads. Where the launcher is a Mach-O file
/// it is taken where it is a fat file or a thin program, whatever its
/// architecture: the kernel refuses another one with an error that comes back.
/// A launcher of neither format, or one whose bytes are too few to compare,
/// takes every file.
pub(crate) fn look(file: &[u8], launcher: &[u8]) -> Result<(), Unrunnable> {
    if file.starts_with(SCRIPT) {
        return Ok(());
    }
    if launcher.len() >= HEADER && launcher.starts_with(ELF) {
        if file.is_empty() {
            return Err(Unrunnable::Empty);
        }
        if file.len() < HEADER || !file.starts_with(ELF) {
            return Err(Unrunnable::Format);
        }
        if file.get(4 .. 6) != launcher.get(4 .. 6) {
            return Err(Unrunnable::WordSize);
        }
        if file.get(18 .. 20) != launcher.get(18 .. 20) {
            return Err(Unrunnable::Machine);
        }
        return if elf_kind(file).is_some_and(|kind| ELF_PROGRAM.contains(&kind)) {
            Ok(())
        } else {
            Err(Unrunnable::Kind)
        };
    }
    if mach_o(launcher).is_some() {
        if file.is_empty() {
            return Err(Unrunnable::Empty);
        }
        return match mach_o(file) {
            None => Err(Unrunnable::Format),
            Some(MachO::Fat | MachO::Thin(Some(MACH_O_PROGRAM))) => Ok(()),
            Some(MachO::Thin(_)) => Err(Unrunnable::Kind),
        };
    }
    Ok(())
}

/// The word of `N` bytes at `at` of `file`, none where the file ends before it.
fn word<const N: usize>(file: &[u8], at: usize) -> Option<[u8; N]> {
    file.get(at .. at + N)?.try_into().ok()
}

/// The `e_type` of an ELF file, in the byte order its byte 5 says.
fn elf_kind(file: &[u8]) -> Option<u16> {
    let bytes = word(file, 16)?;
    match file.get(5)? {
        1 => Some(u16::from_le_bytes(bytes)),
        2 => Some(u16::from_be_bytes(bytes)),
        _ => None,
    }
}

/// A Mach-O file by its magic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MachO {
    /// A fat file, whose entries the look does not walk.
    Fat,
    /// A thin file, and its `filetype` where the file goes as far.
    Thin(Option<u32>),
}

/// Which Mach-O file `file` begins as, none where it begins none of the magics.
fn mach_o(file: &[u8]) -> Option<MachO> {
    let of = |magics: [&[u8]; 2]| magics.iter().any(|magic| file.starts_with(magic));
    if of(THIN_BIG) {
        Some(MachO::Thin(word(file, 12).map(u32::from_be_bytes)))
    } else if of(THIN_LITTLE) {
        Some(MachO::Thin(word(file, 12).map(u32::from_le_bytes)))
    } else if file.starts_with(FAT) {
        Some(MachO::Fat)
    } else {
        None
    }
}

/// The first bytes of a file, at most [`HEADER`] of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header {
    bytes: [u8; HEADER],
    len:   usize,
}

impl Header {
    /// No bytes: what a file that cannot be read has.
    pub(crate) const NONE: Header = Header {
        bytes: [0; HEADER],
        len:   0,
    };

    /// The bytes the file held, as many as [`HEADER`] allows.
    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.get(.. self.len).unwrap_or_default()
    }
}

/// The first bytes of the file at `path`; none where it cannot be read.
pub(crate) fn header_of(path: &Path) -> Option<Header> {
    let mut file = File::open(path).ok()?;
    let mut header = Header::NONE;
    while header.len < HEADER {
        match file.read(header.bytes.get_mut(header.len ..)?) {
            Ok(0) => break,
            Ok(read) => header.len += read,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {},
            Err(_) => return None,
        }
    }
    Some(header)
}

/// The first bytes of this launcher's own executable, as `std::env::current_exe`
/// names it at this moment; none where it cannot be read.
pub(crate) fn launcher_header() -> Header {
    std::env::current_exe()
        .ok()
        .and_then(|exe| header_of(&exe))
        .unwrap_or(Header::NONE)
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
