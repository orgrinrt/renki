# Sketch findings: a file this machine cannot run never comes back from `Command::exec` on glibc, and its leading bytes tell it apart

**Date:** 2026-12-12
**Outcome:** WORKS
**Unblocks:** the design's look at a built file's leading bytes after its digest and before it is made executable; `ENOEXEC` eviction kept only where the C library returns it

## Hypothesis
`std::process::Command::exec` calls the C library's `execvp` (`library/std/src/sys/process/unix/unix.rs:408` in the pinned toolchain's source). Where `execve` refuses a file with `ENOEXEC`, glibc's `execvp` runs the file as a script of `/bin/sh` and does not return, as POSIX has it, so a launcher that starts a file this way never sees `ENOEXEC` for it. An error that is not `ENOEXEC`, a missing interpreter's `ENOENT`, still returns. A file's leading bytes, compared with the running executable's own header for ELF class, data and `e_machine`, refuse each such file and take a script and a copy of the running binary. Settled by running each case through `Command::exec` in a child and printing whether the call came back.

## What was tried, in order
1. `cargo build --locked` of the sketch under the repository's pinned toolchain (`rustc 1.98.0-nightly (57d06900f 2026-05-27)`), on `Linux 6.18.44 x86_64`, glibc 2.39 (`ldd (Ubuntu GLIBC 2.39-0ubuntu8.12) 2.39`), `/bin/sh` being `/usr/bin/dash`. It built with no output.
2. `a-file-of-no-executable-format-under-exec probe <an empty directory>`. The binary writes six cases, each mode 0755, and runs each as a child of itself in `exec` mode, which calls `Command::new(<case>).exec()` and, where that returns, prints `exec returned: errno=<n>` and exits 99. Each child runs in the case directory with `PATH` empty, so a shell reading a case runs only its builtins. The copy of the binary is run directly with the argument `hello`. Output, the one long line of bytes shortened here:
   ```
   case text-with-no-shebang
     look: refused: not ELF, which the launcher's own executable is
     status: exit status: 0
     stdout: ran-by-the-shell
   case empty
     look: refused: not ELF, which the launcher's own executable is
     status: exit status: 0
   case bytes-of-no-format
     look: refused: not ELF, which the launcher's own executable is
     status: exit status: 127
     stderr: <dir>/bytes-of-no-format: 1: <4095 bytes 0x80..0xff>: File name too long
   case elf-for-another-machine
     look: refused: ELF for machine 00b7, where this one is 003e
     status: exit status: 127
     stderr: <dir>/elf-for-another-machine: 1: ELF<bytes of the header>: not found
   case script-naming-a-missing-interpreter
     look: taken: a script
     status: exit status: 99
     stdout: exec returned: errno=2 (No such file or directory (os error 2))
   case a-copy-of-this-binary
     look: taken: ELF of the launcher's word size, byte order and machine
     status: exit status: 0
     stdout: the copy of this binary ran
   ```
3. Shown able to fail: the case with a missing interpreter comes back from `exec` with `ENOENT` and the sketch prints it, so a returned error is seen where there is one; and the look takes the copy of the running binary and a script while refusing the other four, so it is not a check that refuses everything.

## The result
On glibc, a file `execve` refuses with `ENOEXEC`, here a text file with no `#!`, an empty file, bytes of no format and an ELF file whose header names another machine (`e_machine` 0xb7, aarch64, on an x86-64 machine), is run by `/bin/sh` through `Command::exec`: the call never returns, the shell replaces the process, and its exit is the shell's, 0 for the text and the empty file, 127 for the other two. A missing interpreter returns `ENOENT` as before. Comparing the leading bytes of a file with the running executable's own, `\x7fELF`, `EI_CLASS`, `EI_DATA` and `e_machine`, refuses all four files the shell ran and takes a script and a copy of the running binary, with no table of machines: the running executable's header is the fact.

## What is NOT established
Any C library but glibc 2.39: musl, bionic, the apple and bsd libcs and solaris or illumos were not run. Mach-O and fat Mach-O files, which this machine cannot run. A file of the right machine that still fails: another system's ELF, a missing library, an instruction the cpu lacks. `std::env::current_exe` on targets where it is not `/proc/self/exe`. Whether a shell other than dash reading a binary file runs anything before it stops; the cases here were made so that no command could run.
