# src changelist

Descends from `202612221344-qvvy_changelist.doc.lock.md`, which descends from the round's four topics.

The crates `renki-config` and `renki` change. No version and no lock line of a published crate moves, no changelog is written, and nothing is published.

## A commit as a value, `renki-config`

- `mock/crates/renki-config/src/pin.rs`: `Commit` loses its lifetime and holds its digits, 64 bytes of text and how many are used, `Copy` as before. `Commit::parse` stays `const` and answers the same refusal. `Commit::as_str` lends the digits from the commit. Its `Kind` is written beside the macro's, whose types borrow, as that of `Sha256` is.
- `mock/crates/renki-config/src/built.rs`: `Built` holds a `Commit`, and `Built::new` and `Built::rev` take and answer one.
- `mock/crates/renki-config/src/serde_impls.rs`: `Commit` is read by `visit_str`, as `Sha256` is.

## A person's setting written as a table, `renki-config`

- `mock/crates/renki-config/src/resolve.rs`: `misplaced_keys` answers a `MisplacedKeys`, a `Walk` over the keys at or under a setting the repository's file is not read for, each step the setting's key, the key held and the layer, the setting being the nearest declared one.

## A revision, and a lock nobody can set, `renki`

- `mock/crates/renki/src/revision.rs`, new: the public type `Revision`, `Revision::commit`, `Revision::as_str`, `Display`, `From<Commit>`, and `Revision::as_written` for the crate alone, with `mock/crates/renki/src/revision_tests.rs` beside it. `mock/crates/renki/src/lib.rs` exports it.
- `mock/crates/renki/src/remote.rs`: `Answer` is generic over what its commit is, text as a remote said it, which every function here answers, or a `Revision`, which is the default. `lacks_commit` sets `LC_ALL` to `C` on its fetch.
- `mock/crates/renki/src/pin.rs`: `ask` reads the text as a `Commit` and answers a `Revision`. `Resolved` holds an `Option<Revision>`, none for an engine kept from before a lock, and `Resolved::git_ref` answers from it with the signature it has. A branch's last resolution is read as a `Commit`: a record that holds none is no record, and the run is refused as one with nothing to fall back to is.
- `mock/crates/renki/src/lock.rs`: `Locked` has private fields and the accessors the design names. `BadLock::Written` takes the place of `BadLock::Rev`, and `BadLock::Version` is new.
- `resolution.rs`, `pin_update.rs`, `pin_query.rs`, `follow.rs`, `handover.rs`, `start.rs`, `built_route.rs` and `built_table.rs` of the same directory: each holds and compares a `Revision`, or a `Commit` in a built file's row, where it held text. No line a run prints changes.

## The look and the errors, `renki`

- `mock/crates/renki/src/look.rs`: five magics; `e_type` and `filetype` compared; `Unrunnable::Kind` with its reason.
- `mock/crates/renki/src/start.rs`: the apple family's bad formats are `EBADEXEC`, `EBADARCH` and `EBADMACHO`.

## The file a refused key is in, `renki`

- `mock/crates/renki/src/config/mod.rs`: `resolve_stacks` and `resolve_all` take the person's file, and the three refusals name the file as the design's block has them, the one of a person's setting before the one of an unknown key and passing over a key of the launcher's own that is named under the setting. `resolve_all` labels its two texts by the files' own names. `run_files.rs` and `config/query.rs` hand the path over.

## Tests

The first of these were committed before the code they hold and seen failing there. The rest came with it: the `Commit` that outlives its text and the cases of `Revision`, which do not compile without it; and what the corrections of the design brought, a version pin of a short text locked and read back, the nearest setting, a pin key under a person's setting and a setting under a key of the launcher's, the file `config set` would write, and the two records.

- `mock/crates/renki/tests/what_must_not_compile.rs` over `mock/crates/renki/tests/refusals/`, by `trybuild`: a field of a `Locked` that was read assigned to, one case a field; a `Locked` written as a literal; a `Revision` made from text; a commit of a type of its own and no text where a `Commit` is wanted, and a `Commit` written as a literal.
- `remote_tests.rs`: a lost commit is found under another locale, the test binary started again with the locale's variables set and a git that words its refusal by them.
- `look_tests.rs`: a fixture for each header of the topic's table, and for each kind of ELF file; the look at a real object file made by the compiler on this machine.
- `start_tests.rs`: the three apple errors, and `ESHLIBVERS` none of them.
- `follow_tests.rs` and `pin_tests.rs`: a record and a resolution holding no commit where one belongs.
- `lock_tests.rs`: a line for each field that repeats the pin and for a range's version that is none, and a version pin of a text that is no full version locked and read back.
- `config/config_tests.rs`, `config/files_tests.rs` and `config/shared_file_tests.rs`: the whole of each of the three refusals, over files with a layer beside each base; a person's setting written as a table, in a file of either kind; a pin key under one, and one under a key of the launcher's; the file `config set` would write; a key above one and a misspelt one passed on.
- `renki-config/tests/rows_and_stacks_resolved.rs` and `renki-config/tests/the_kinds_a_pin_is_written_in.rs`: the misplaced walk and the nearest setting, and a `Commit` that outlives the text it was read from.
- `mock/crates/renki/Cargo.toml`: the compile-fail test and its cases ship with the package, being about the crate.

## Not run

- Anything on an apple target. The fixtures of Mach-O headers show what the look answers, and no kernel's answer to them.

## Claims

- No `Commit::parse` is left in `renki` but where text comes in: a remote's answer, a lock, a record and a rev as written.
- No `#[ignore]`, no `allow` and no lint level is added.
- `mock/test-history/` carries the record of one whole `cargo mock test`, and `cargo mock --lint-only --commit` is green.
