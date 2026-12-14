# src changelist

Descends from `202612141254-tnli_changelist.doc.lock.md`, which descends from `202612141254-tnli_topic.the-lint-step-with-warnings-denied.md`.

No public item changes. No manifest, version, lock file, lint level or dependency changes, and no `allow`, `expect` or `ignore` attribute is added.

## `renki`, the three functions of eight arguments

- `mock/crates/renki/src/resolution.rs`: `Asking<'a, S>`, `pub(crate)`, holds `sources: &'a S` and `deadline: Duration`, the remote a question is put to and the time it has, made by `Asking::new(sources, deadline)`, a `const fn`. `resolved_and_built` takes `&Asking` where it took `sources` and `deadline`, and so is a function of seven. Its body hands `asking.sources` and `asking.deadline` to the calls that took them.
- `mock/crates/renki/src/pin_update.rs`: `updated` takes `&Asking` the same way.
- `mock/crates/renki/src/pin_query.rs`: `Places<'p>`, `pub(crate)`, holds `cache_root`, `state_root` and `root`, the three directories a pin query reads. `shown` and `checked` take `&Places` where each took the three, so `checked` is a function of six and `shown` of five. `answer` builds the one `Places` and the one `Asking` for `updated`.
- Every caller changes only in how it hands the arguments: `lib.rs`, and the tests `built_route_tests`, `resolution_tests`, `resolution_lines_tests`, `answer_tests`, `start_tests`, `pin_update_tests`, `pin_query_tests` and the ones of `lib_tests/builds.rs`.

## `renki`, the method and the two test lines

- `mock/crates/renki/src/resolution.rs`: `Run::from_before`, private, is renamed `have_from_before`; its two callers in `resolved_and_built` follow.
- `mock/crates/renki/src/answer_tests.rs`: the `.into_iter()` on the calls a git stand-in made is dropped; `calls()` already is an iterator.
- `mock/crates/renki/src/resolution_lines_tests.rs`: `.err().expect("the run was not refused")` is `.expect_err("the run was not refused")`.

## `renki-config`, the tests

- `mock/crates/renki-config/tests/common/mod.rs`: `doc` and `part` leave it, with the imports only they used.
- `mock/crates/renki-config/tests/common/doc.rs` and `part.rs`, new: `doc` and `part` as they were, taken by `#[path = "common/doc.rs"] mod doc;` and `#[path = "common/part.rs"] mod part;` as `one`, `layer`, `cli`, `said` and `sound` are. `layer.rs` and `one.rs` take `part` from `crate::part`.
- Each binary that calls `doc`, `part`, `layer` or `one` declares the modules it calls through; `a_literal_names_the_shape_it_holds`, `the_edges_of_the_built_table` and `a_built_row_is_read_through_serde` declare no `part`, and `the_kinds_a_pin_is_written_in` declares neither.
- `mock/crates/renki-config/tests/the_kinds_a_pin_is_written_in.rs`: `assert!(Commit::<'static>::QUOTED)` is `const { assert!(Commit::<'static>::QUOTED) }`. A false constant now stops the build of the test.

## `renki-manifest-serde`, the tests

- `mock/crates/renki-manifest-serde/tests/a_quoted_name_is_handed_without_its_quotes.rs`: it no longer takes `common/refusal.rs`. It reads the refusal itself through `renki_manifest_serde::{BadManifest, read}` and asserts on the file, the key and what was said, as before.
- `mock/crates/renki-manifest-serde/tests/common/refusal.rs` stays for `every_refusal_names_where_it_stands`, which reads every part of a refusal.

## Claims

- `cargo clippy --all-targets --all-features -- -D warnings` at the root is silent and `cargo fmt --check` passes.
- The tests that hold each reshaped function keep every assertion: `pin_update_tests`, `pin_query_tests`, `resolution_tests`, `resolution_lines_tests`, `answer_tests`, `built_route_tests`, `start_tests` and `lib_tests/builds.rs` of `renki`; each fails where the behaviour it names is broken, and the audit of them is in the work, not in this list.
- The tests of `renki`, `renki-config` and `renki-manifest-serde` pass with the counts they had on the trunk.
- No version moves.

## Open

- Nothing of the design is silent on any of the above.
