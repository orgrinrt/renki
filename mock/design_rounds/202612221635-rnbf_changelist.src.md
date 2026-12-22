# src changelist

Descends from `202612221635-rnbf_changelist.doc.lock.md`, which descends from the round's one topic.

The crate `renki` changes. No version and no lock line of a published crate moves, no changelog is written, and nothing is published.

## The layers the configuration query names

- `mock/crates/renki/src/config/query.rs`: `answer` finds the person's file and hands over to `answer_into`, which writes to what it is given, so a test reads the lines. `Named` is a source and the word of its layer as `get` and `path` print it. `path` lists the layers of each file by `read::with_manifest`; a file that does not read gives its base line, and the query answers the first refusal after every line.
- `mock/crates/renki/src/config/mod.rs`: `ResolvedSetting` keeps the word of the layer its value came from, for the crate alone, taken from `renki_config::ResolvedView::layer`.
- `mock/crates/renki/src/config/query_tests.rs`, new: `get` over a layer and over the base, `path` with layers below and above the base, one reached by an include, one switched off, with no file, and with a file that does not read.

## When the toolchain is asked for

- `mock/crates/renki/src/resolution.rs`: `Run` loses its toolchain. `Run::source` asks `cache::rustc_fingerprint` and answers a `FromSource`, which alone makes a source build's key; what is kept of the source builds and the having of one are its methods, moved from `Run`. `mock/crates/renki/src/pin_query.rs` and `mock/crates/renki/src/pin_update.rs` ask for no toolchain of their own.
- `mock/crates/renki/src/built_route.rs`: `Run::have` and `Run::kept_engine` come to `Run::source` after the row's kept file.
- `mock/crates/renki/src/built_route_lines_tests.rs`: the test binary started again with a `rustc` of the test's own on its path, which counts its calls: none more on a second run of a kept file, one on the first.

## The target handed over by the build script

- `mock/crates/renki/src/target_tests.rs`: the build script compiled and run with a `TARGET` and a `HOST` that differ, and the line it prints.
