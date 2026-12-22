# Sketch findings: an ELF file of this machine that is no program never comes back from `Command::exec` on glibc

**Date:** 2026-12-22
**Outcome:** WORKS
**Unblocks:** the look at a built file comparing what kind of file its header says it is

## Hypothesis

The look compares the class, the byte order and the machine of an ELF file with the launcher's own. An object file, a core dump or a file of no type passes all three, and `execve` refuses each with `ENOEXEC`, since the kernel loads `ET_EXEC` and `ET_DYN` alone. glibc's `execvp` then runs the file as a script of `/bin/sh`, so `Command::exec` does not come back and the launcher evicts nothing.

## Method

`src/main.rs` writes its own ELF header three times with `e_type` changed to 0, 1 and 4 and zeros after it, starts each through `Command::exec` in a child, and prints the child's error where the call came back. A script naming a missing interpreter is the control that a returned error is seen.

## Result

`cargo run`, rustc 1.98.0-nightly (57d06900f 2026-05-27), glibc 2.39, linux x86-64:

```
own e_type: 0003
none: exit Some(127)
  stderr: <dir>/none: 1: ELF: not found
relocatable: exit Some(127)
  stderr: <dir>/relocatable: 1: ELF: not found
core: exit Some(127)
  stderr: <dir>/core: 1: ELF: not found
missing-interpreter: exit Some(99)
  stdout: exec returned: errno=2
```

All three are run by the shell, and the control comes back. The two bytes at 16 tell them apart from a program, and the look already reads them.

## Not shown

A file whose first 20 bytes are a program's and whose later header is malformed: it is refused with `ENOEXEC` as well, and nothing in 20 bytes tells it. Any C library but glibc.
