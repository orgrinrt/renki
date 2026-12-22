# doc changelist

Descends from `202612221635-rnbf_topic.what-the-queries-and-the-toolchain-owe-the-design.md`.

## CHANGE: the design of `renki`, "Configuration", FROM `path` lists every layer read, in its order TO the lines it prints, their order and what it says of a file that does not read

`user=` and `repo=` for the bases, `user:<word>=` and `repo:<word>=` for the layers, the person's file first and each file lowest layer first. A file that does not read has its base line and refuses the query after the lines. What `get` prints is as it was, and is built with it.

## CHANGE: the design of `renki`, "An engine read as a built file", FROM no word on when the toolchain is asked for TO asked where a source key is first made

A run whose row's file is kept asks for none. The order of the five steps is as it was.

## CHANGE: the design of `renki`, "The target a launcher was built for", FROM a sketch alone telling `TARGET` from `HOST` TO a test that runs the build script with the two apart

## What stays as it is

`--layer` on `set` and `edit` keeps its sentence and is not built in this round. `renki-config`, `renki-dirs`, `renki-manifest` and `renki-manifest-serde` keep their designs.
