# Sketch findings: a mark left before `exec` reads the same after an engine that ran and after a file that killed the launcher

**Date:** 2026-12-22
**Outcome:** DOES NOT WORK as the launcher's own; WORKS where the engine says it has started
**Bears on:** a built file the launcher is killed over, which stays in the cache and kills the next run

## Hypothesis

A launcher that marks a placed file as tried before its `exec` could clear the mark once the engine is known to have started, and evict the file where a later run finds the mark again. After `exec` the launcher is gone, so whatever it left has to tell the two ends apart by itself: what closes on `exec` closes on death as well, and a file it wrote stays through both.

## Method

`src/main.rs` is the harness, the launcher and the engine. The launcher writes a mark and calls `Command::exec` on one of: this program, which ends at once and says nothing; this program, which removes the mark first thing in its `main`; a library the C compiler makes, `ET_DYN` as a program is; this program with every segment to load moved to an address nothing is mapped at. A script naming a missing interpreter is the control that comes back. The harness reads the end of the launcher's output, how the process ended, and whether the mark is there.

## Result

`cargo run`, rustc 1.98.0-nightly, glibc 2.39, linux x86-64:

```
starts, says nothing: exit Some(0) signal None, mark left, said ""
starts, says so: exit Some(0) signal None, mark gone, said ""
library, would say so: exit None signal Some(11), mark left, said ""
broken segments, would say so: exit None signal Some(11), mark left, said ""
control: comes back: exit Some(99) signal None, mark left, said "exec returned: errno=2"
```

The engine that ran and said nothing leaves what the two deaths leave. How the process ended does tell them apart, and that is told to its parent, which the launcher is not. The engine that says so is the one case the mark tells.

Linux kills the launcher for a file whose segments it cannot map, past the point a call can come back from, as an apple kernel was read to do for load commands that do not hold together. A library is another death: its `execve` succeeds, and the program it became faults at once. So this is no apple case alone.

## Not shown

An apple target: nothing here was run on one. Two launchers of one file at once, where the second finds the mark of the first before its engine has said anything, and a person who stops an engine in that gap: a mark would have to name its process, and what is read of it then was not built.
