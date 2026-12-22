# doc changelist

Descends from `202612221635-rnbf_topic.what-the-queries-and-the-toolchain-owe-the-design.md`.

## Comparison to deprecated changelist

This changelist answers `202612221635-rnbf_changelist.doc.deprecated.md`.

### CHANGE: the design of `renki`, "Configuration", FROM `path` lists every layer read, in its order TO the lines it prints, their order and what it says of a file that does not read

Corrected: the read's own line names a layer by a file name the two files share, so a refusal could be read of the wrong one. Each file that does not read is now said by a line of its own, with whose it is and the path of its base before the read's line. Added: reading a layer runs the shell predicates it is switched by. The lines, their spelling and their order are as they were.

### CHANGE: the design of `renki`, "An engine read as a built file", FROM no word on when the toolchain is asked for TO asked where a source key is first made

Added to: a kept file that is gone before its `exec`, or that cannot be run, is built from source, and that build asks. The rest is as it was.

### CHANGE: the design of `renki`, "The target a launcher was built for", FROM a sketch alone telling `TARGET` from `HOST` TO a test that runs the build script with the two apart

As it was, its lines wrapped.

### What stays as it is

As it was.

## CHANGE: the design of `renki`, "Configuration", FROM a refusal in the read's own line TO a line for each file, with whose it is and its base's path

## CHANGE: the design of `renki`, "An engine read as a built file", FROM a kept file asks for no toolchain TO the same, but where the file cannot be run

## What stays as it is

`--layer` on `set` and `edit` keeps its sentence and is not built in this round. `renki-config`, `renki-dirs`, `renki-manifest` and `renki-manifest-serde` keep their designs.
