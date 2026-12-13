//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The look over bytes the tests make, so no test depends on the machine it runs on.

use super::*;

/// The first 20 bytes of an ELF file of `class`, `order` and `machine`.
fn elf(class: u8, order: u8, machine: [u8; 2]) -> Vec<u8> {
    let mut bytes = vec![0; HEADER];
    bytes[.. 4].copy_from_slice(b"\x7fELF");
    bytes[4] = class;
    bytes[5] = order;
    bytes[18 .. 20].copy_from_slice(&machine);
    bytes
}

/// A launcher of 64 bits, little endian, machine `0x3e`.
fn launcher() -> Vec<u8> {
    elf(2, 1, [0x3E, 0])
}

/// A file of a Mach-O `magic` and some bytes after it.
fn mach_o(magic: &[u8]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 12, 0, 0, 0, 3]);
    bytes
}

// Fails if an ELF file of the launcher's own class, byte order and machine is refused.
#[test]
fn an_elf_file_of_the_launchers_own_header_is_taken() {
    assert_eq!(look(&launcher(), &launcher()), Ok(()));
}

// Fails if the machine is not compared (bytes 18 and 19), or compared on one byte alone.
#[test]
fn an_elf_file_of_another_machine_is_refused_as_that() {
    for machine in [[0xB7, 0], [0x3E, 1], [0, 0x3E]] {
        assert_eq!(
            look(&elf(2, 1, machine), &launcher()),
            Err(Unrunnable::Machine),
            "{machine:?}"
        );
    }
}

// Fails if the class (byte 4) is not compared.
#[test]
fn an_elf_file_of_another_class_is_refused_as_another_word_size() {
    assert_eq!(
        look(&elf(1, 1, [0x3E, 0]), &launcher()),
        Err(Unrunnable::WordSize)
    );
}

// Fails if the byte order (byte 5) is not compared.
#[test]
fn an_elf_file_of_another_byte_order_is_refused_as_that() {
    assert_eq!(
        look(&elf(2, 2, [0x3E, 0]), &launcher()),
        Err(Unrunnable::WordSize)
    );
}

// Fails if a word size and a machine that both differ are said as the machine: the word size is
// said first.
#[test]
fn a_file_of_another_word_size_and_machine_is_refused_as_the_word_size() {
    assert_eq!(
        look(&elf(1, 1, [0xB7, 0]), &launcher()),
        Err(Unrunnable::WordSize)
    );
}

// Fails if text, an empty file, bytes of no format, or an ELF header cut before `e_machine` is
// taken by an ELF launcher, or is refused for another reason than its own.
#[test]
fn a_file_of_no_elf_format_is_refused_by_an_elf_launcher() {
    assert_eq!(look(b"echo hi\n", &launcher()), Err(Unrunnable::Format));
    assert_eq!(look(b"", &launcher()), Err(Unrunnable::Empty));
    assert_eq!(look(&[0u8; 32], &launcher()), Err(Unrunnable::Format));
    assert_eq!(
        look(&launcher()[.. 19], &launcher()),
        Err(Unrunnable::Format)
    );
    assert_eq!(look(b"\x7fELF", &launcher()), Err(Unrunnable::Format));
}

// Fails if a file beginning `#!` is refused by any launcher, or a lone `#` is taken as a script.
#[test]
fn a_script_is_taken_by_every_launcher_and_a_lone_hash_is_not() {
    let mach = mach_o(b"\xcf\xfa\xed\xfe");
    for launcher in [launcher(), mach, b"text".to_vec(), Vec::new()] {
        assert_eq!(look(b"#!", &launcher), Ok(()));
        assert_eq!(look(b"#!/bin/sh\nexit 0\n", &launcher), Ok(()));
    }
    assert_eq!(look(b"#", &launcher()), Err(Unrunnable::Format));
}

// Fails if a Mach-O launcher refuses any of the six magics, compares more than the magic, or takes
// a file that begins none of them.
#[test]
fn a_mach_o_launcher_takes_any_of_the_six_magics_and_nothing_else() {
    let magics: [&[u8]; 6] = [
        b"\xfe\xed\xfa\xce",
        b"\xce\xfa\xed\xfe",
        b"\xfe\xed\xfa\xcf",
        b"\xcf\xfa\xed\xfe",
        b"\xca\xfe\xba\xbe",
        b"\xca\xfe\xba\xbf",
    ];
    for launcher in &magics[.. 4] {
        let launcher = mach_o(launcher);
        for file in magics {
            assert_eq!(look(&mach_o(file), &launcher), Ok(()), "{file:?}");
        }
        // A fat header of a cpu type the launcher is not: the architecture is the kernel's to
        // refuse.
        let fat = [&b"\xca\xfe\xba\xbe"[..], &[0, 0, 0, 1, 0x01, 0, 0, 0x0C]].concat();
        assert_eq!(look(&fat, &launcher), Ok(()));
        assert_eq!(
            look(&elf(2, 1, [0x3E, 0]), &launcher),
            Err(Unrunnable::Format)
        );
        assert_eq!(look(b"echo hi\n", &launcher), Err(Unrunnable::Format));
        assert_eq!(look(b"", &launcher), Err(Unrunnable::Empty));
    }
}

// Fails if a launcher that begins a fat magic is read as taking everything.
#[test]
fn a_launcher_of_a_fat_magic_is_a_mach_o_launcher() {
    let launcher = mach_o(b"\xca\xfe\xba\xbe");
    assert_eq!(look(b"echo hi\n", &launcher), Err(Unrunnable::Format));
    assert_eq!(look(b"", &launcher), Err(Unrunnable::Empty));
}

// Fails if a launcher of neither format, one whose bytes could not be read, or an ELF one cut short
// of what the look compares, refuses anything.
#[test]
fn a_launcher_of_neither_format_takes_every_file() {
    let short_elf = launcher()[.. 19].to_vec();
    for launcher in [b"just text, no format".to_vec(), Vec::new(), short_elf] {
        for file in [&b""[..], b"echo hi\n", &elf(1, 2, [1, 1]), &[0u8; 40]] {
            assert_eq!(look(file, &launcher), Ok(()), "{launcher:?} {file:?}");
        }
    }
}

// Fails if a reason is worded other than the design's.
#[test]
fn the_reasons_are_the_designs_words() {
    assert_eq!(Unrunnable::Empty.reason(), "it is empty");
    assert_eq!(
        Unrunnable::Format.reason(),
        "it is neither a script nor of the launcher's executable format"
    );
    assert_eq!(
        Unrunnable::WordSize.reason(),
        "it is for another word size or byte order"
    );
    assert_eq!(Unrunnable::Machine.reason(), "it is for another machine");
}

// Fails if the header reads more than 20 bytes, fewer than a short file holds, or answers for a
// file that is not there.
#[test]
fn the_header_of_a_file_is_its_first_twenty_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let long = dir.path().join("long");
    let short = dir.path().join("short");
    std::fs::write(&long, (0 .. 100).collect::<Vec<u8>>()).unwrap();
    std::fs::write(&short, b"abc").unwrap();
    assert_eq!(
        header_of(&long).unwrap().as_bytes(),
        (0 .. 20).collect::<Vec<u8>>()
    );
    assert_eq!(header_of(&short).unwrap().as_bytes(), b"abc");
    assert_eq!(header_of(&dir.path().join("nowhere")), None);
}

// Fails if the launcher's header is read from anything but the executable `current_exe` names: it
// is the test binary's own first bytes.
#[test]
fn the_launchers_header_is_the_first_bytes_of_its_own_executable() {
    use std::io::Read as _;
    let mut first = [0u8; HEADER];
    File::open(std::env::current_exe().unwrap())
        .unwrap()
        .read_exact(&mut first)
        .unwrap();
    assert_eq!(launcher_header().as_bytes(), first);
}
