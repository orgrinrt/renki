# src changelist

Descends from `202612221635-rnbf_changelist.doc.lock.md`, which descends from the round's one topic.

The crate `renki` changes. No version and no lock line of a published crate moves, no changelog is written, and nothing is published.

## The layers the configuration query names

- `mock/crates/renki/src/config/query.rs`: `answer` finds the person's file and hands over to `answer_into`, which writes to what it is given, so a test reads the lines. `Named` is a source and the word of its layer as `get` and `path` print it. `path` lists the layers of each file by `read::with_manifest`; a file that does not read gives its base line, and after every line the query answers a refusal with a line for each such file, whose it is and the path of its base before the read's line.
- `mock/crates/renki/src/config/mod.rs`: `ResolvedSetting` keeps the word of the layer its value came from, for the crate alone, taken from `renki_config::ResolvedView::layer`.
- `mock/crates/renki/src/config/query_tests.rs`, new: `get` over a layer and over the base, `path` with layers below and above the base, one reached by an include, one switched off, with no file, and with the person's file, a layer both files have, and both of those that do not read.

## When the toolchain is asked for

- `mock/crates/renki/src/resolution.rs`: `Run` loses its toolchain. `Run::source` asks `cache::rustc_fingerprint` and answers a `FromSource`, which makes the key of every source build a pin's resolution comes to; what is kept of the source builds and the having of one are its methods, moved from `Run`. `mock/crates/renki/src/pin_query.rs` and `mock/crates/renki/src/pin_update.rs` ask for no toolchain of their own. The build from source of a kept file that is gone or cannot be run, in `mock/crates/renki/src/handover.rs`, makes its key as it did.
- `mock/crates/renki/src/built_route.rs`: `Run::have` and `Run::kept_engine` come to `Run::source` after the row's kept file.
- `mock/crates/renki/src/pin_query.rs`: `Stand` holds the engine kept for it, looked for once, and the lines print that.
- `mock/crates/renki/src/test_fixtures.rs`: `run_counting_rustc` runs one test in a process of its own with a `rustc` on its path that counts its starts, and `rustc_calls` reads the count there.
- `mock/crates/renki/src/built_route_lines_tests.rs`: one call on the first run of a row, none more on the second, one on a run built from source.
- `mock/crates/renki/src/pin_query_tests/toolchain.rs`, new: one call for each `pin`, with a lock and with an engine kept from before one.

## The target handed over by the build script

- `mock/crates/renki/src/target_tests.rs`: the build script compiled and run with a `TARGET` and a `HOST` that differ, and the line it prints.
