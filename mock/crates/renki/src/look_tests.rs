//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The look over bytes the tests make, so no test depends on the machine it runs on.

use super::*;

/// The first 20 bytes of an ELF file of `class`, `order`, `machine` and the kind `e_type`.
fn elf_of(class: u8, order: u8, machine: [u8; 2], e_type: [u8; 2]) -> Vec<u8> {
    let mut bytes = vec![0; HEADER];
    bytes[.. 4].copy_from_slice(b"\x7fELF");
    bytes[4] = class;
    bytes[5] = order;
    bytes[16 .. 18].copy_from_slice(&e_type);
    bytes[18 .. 20].copy_from_slice(&machine);
    bytes
}

/// A program of `class`, `order` and `machine`, `ET_DYN` in its own byte order.
fn elf(class: u8, order: u8, machine: [u8; 2]) -> Vec<u8> {
    elf_of(
        class,
        order,
        machine,
        if order == 2 { [0, 3] } else { [3, 0] },
    )
}

/// A launcher of 64 bits, little endian, machine `0x3e`.
fn launcher() -> Vec<u8> {
    elf(2, 1, [0x3E, 0])
}

/// A thin Mach-O file of `magic`, of the cpu type of arm64 and of the kind `filetype`, both in the
/// byte order the magic is in.
fn thin(magic: &[u8; 4], filetype: u32) -> Vec<u8> {
    let word = |n: u32| if magic[0] == 0xFE { n.to_be_bytes() } else { n.to_le_bytes() };
    [*magic, word(0x0100_000C), word(0), word(filetype), word(16)].concat()
}

/// The four thin magics, the big-endian ones first.
const THIN: [&[u8; 4]; 4] = [
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
];
/// `MH_EXECUTE`.
const PROGRAM: u32 = 2;

/// A fat header of 32 bits: how many entries it says it has, and the words of those it holds,
/// each a cpu type, a subtype, an offset, a size and an alignment.
fn fat(count: u32, words: &[u32]) -> Vec<u8> {
    let mut bytes = b"\xca\xfe\xba\xbe".to_vec();
    bytes.extend_from_slice(&count.to_be_bytes());
    bytes.extend(words.iter().flat_map(|w| w.to_be_bytes()));
    bytes
}

/// What the look says of `file`, by the words a run says.
fn said(file: &[u8], launcher: &[u8]) -> Result<(), &'static str> {
    look(file, launcher).map_err(Unrunnable::reason)
}

const NO_PROGRAM: &str = "it is a library, an object file or a core dump and no program";
const NO_FORMAT: &str = "it is neither a script nor of the launcher's executable format";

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
    let mach = thin(b"\xcf\xfa\xed\xfe", PROGRAM);
    for launcher in [launcher(), mach, b"text".to_vec(), Vec::new()] {
        assert_eq!(look(b"#!", &launcher), Ok(()));
        assert_eq!(look(b"#!/bin/sh\nexit 0\n", &launcher), Ok(()));
    }
    assert_eq!(look(b"#", &launcher()), Err(Unrunnable::Format));
}

// Fails if an ELF file of the launcher's own machine is taken where `execve` loads no such kind and
// the shell would be handed it, or a program of either kind is refused.
#[test]
fn an_elf_file_that_is_no_program_is_refused_as_that() {
    let of = |e_type: u16| elf_of(2, 1, [0x3E, 0], e_type.to_le_bytes());
    for (e_type, taken) in [
        (0, false),
        (1, false),
        (2, true),
        (3, true),
        (4, false),
        (0x0300, false),
        (0xFE00, false),
    ] {
        let want = if taken { Ok(()) } else { Err(NO_PROGRAM) };
        assert_eq!(said(&of(e_type), &launcher()), want, "{e_type:#x}");
    }
}

// Fails if the kind of a big-endian ELF file is read in the other byte order.
#[test]
fn the_kind_of_an_elf_file_is_read_in_its_own_byte_order() {
    let big = |e_type: u16| elf_of(2, 2, [0, 0x15], e_type.to_be_bytes());
    assert_eq!(said(&big(3), &big(2)), Ok(()));
    assert_eq!(said(&big(1), &big(2)), Err(NO_PROGRAM));
    assert_eq!(said(&big(0x0200), &big(2)), Err(NO_PROGRAM));
}

// Fails if an object file as this machine's own compiler writes it is taken by the test binary as
// the launcher, or the binary itself is refused.
#[cfg(any(target_os = "linux", target_vendor = "apple"))]
#[test]
fn an_object_file_of_this_machine_is_refused_and_a_program_taken() {
    let dir = tempfile::tempdir().unwrap();
    let (source, object) = (dir.path().join("l.rs"), dir.path().join("l.o"));
    std::fs::write(&source, "#![no_std]\npub fn f() {}\n").unwrap();
    let made = std::process::Command::new("rustc")
        .args(["--crate-type", "lib", "--emit", "obj", "-o"])
        .args([&object, &source])
        .status()
        .unwrap();
    assert!(made.success());
    let launcher = launcher_header();
    let object = header_of(&object).unwrap();
    assert_eq!(
        said(object.as_bytes(), launcher.as_bytes()),
        Err(NO_PROGRAM)
    );
    assert_eq!(said(launcher.as_bytes(), launcher.as_bytes()), Ok(()));
}

// Fails if a thin Mach-O program of either byte order or word size is refused: the architecture is
// the kernel's to refuse, with an error that comes back.
#[test]
fn a_mach_o_launcher_takes_a_thin_program_of_any_architecture() {
    for launcher in THIN {
        for file in THIN {
            assert_eq!(
                said(&thin(file, PROGRAM), &thin(launcher, PROGRAM)),
                Ok(()),
                "{file:?} for {launcher:?}"
            );
        }
    }
}

// Fails if a thin Mach-O file an apple `execve` claims by no activator is taken, which the shell
// would be handed: an object file, a library, a bundle, a core dump, a kind no header names, and a
// file cut before its kind.
#[test]
fn a_thin_mach_o_file_that_is_no_program_is_refused_as_that() {
    let launcher = thin(b"\xcf\xfa\xed\xfe", PROGRAM);
    for magic in THIN {
        for filetype in [0, 1, 4, 6, 7, 8, 0x0200_0000] {
            assert_eq!(
                said(&thin(magic, filetype), &launcher),
                Err(NO_PROGRAM),
                "{filetype:#x} of {magic:?}"
            );
        }
        for cut in [4, 12, 13, 15] {
            assert_eq!(
                said(&thin(magic, PROGRAM)[.. cut], &launcher),
                Err(NO_PROGRAM),
                "{magic:?} cut at {cut}"
            );
        }
    }
}

// Fails if a fat file is refused for what an apple `execve` answers with an error of its own, which
// comes back and evicts. These are the malformed headers `EBADMACHO` and `EBADARCH` are given for.
#[test]
fn a_fat_file_is_left_to_the_errors_of_the_kernel() {
    let launcher = thin(b"\xcf\xfa\xed\xfe", PROGRAM);
    let (arm, x86) = (0x0100_000C, 0x0100_0007);
    let entry = |cpu, offset, size| [cpu, 0, offset, size, 14];
    for (what, file) in [
        ("one entry", fat(1, &entry(arm, 0x4000, 0x100))),
        (
            "an entry of another cpu",
            fat(1, &entry(x86, 0x4000, 0x100)),
        ),
        ("no entry", fat(0, &[])),
        ("more entries than a page holds", fat(0xFFFF, &[])),
        ("an entry over the header", fat(1, &entry(arm, 4, 0x100))),
        ("an entry past any file", fat(1, &entry(arm, u32::MAX, 2))),
        (
            "two entries of one cpu",
            fat(2, &[entry(arm, 0x4000, 9), entry(arm, 0x8000, 9)].concat()),
        ),
        (
            "two entries over each other",
            fat(2, &[entry(arm, 0x4000, 9), entry(x86, 0x4004, 9)].concat()),
        ),
        ("a header cut after its magic", fat(0, &[])[.. 4].to_vec()),
        // `ca fe ba be`, a minor version of 0 and a major one of 65, then the constants.
        (
            "a class file of java 21",
            b"\xca\xfe\xba\xbe\x00\x00\x00\x41\x00\x1d\x0a\x00\x02\x00\x03\x07\x00\x04\x0c\x00"
                .to_vec(),
        ),
    ] {
        assert_eq!(said(&file, &launcher), Ok(()), "{what}");
    }
}

// Fails if a file no apple activator claims is taken by its magic: the fat header of 64 bits, and
// a fat magic in the other byte order.
#[test]
fn a_fat_header_the_kernel_does_not_read_is_of_no_format() {
    let launcher = thin(b"\xcf\xfa\xed\xfe", PROGRAM);
    for magic in [b"\xca\xfe\xba\xbf", b"\xbf\xba\xfe\xca", b"\xbe\xba\xfe\xca"] {
        let file = [&magic[..], &[0, 0, 0, 1, 1, 0, 0, 0x0C, 0, 0, 0, 0]].concat();
        assert_eq!(said(&file, &launcher), Err(NO_FORMAT), "{magic:?}");
    }
}

// Fails if a Mach-O launcher takes a file that begins none of the magics.
#[test]
fn a_mach_o_launcher_refuses_every_other_format() {
    for launcher in THIN {
        let launcher = thin(launcher, PROGRAM);
        for file in [&elf(2, 1, [0x3E, 0])[..], b"echo hi\n", b"\xcf\xfa\xed"] {
            assert_eq!(said(file, &launcher), Err(NO_FORMAT), "{file:?}");
        }
        assert_eq!(look(b"", &launcher), Err(Unrunnable::Empty));
    }
}

// Fails if a launcher that begins a fat magic is read as taking everything.
#[test]
fn a_launcher_of_a_fat_magic_is_a_mach_o_launcher() {
    let launcher = fat(1, &[0x0100_000C, 0, 0x4000]);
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
