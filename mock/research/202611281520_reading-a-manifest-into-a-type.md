# Reading a manifest into a type

The last reopening of round 202611272025-b9a2 moved typed reading out of
`renki-manifest` into `renki-manifest-serde`, and the round is closed.

## What landed

- `renki-manifest` takes no serde. Its TOML store walks a document by
  `TomlEntry`, the parser's entry with its decoded string and its line, which
  the dump, the reader and the new crate all read through.
- `renki-manifest-serde`: `read::<T>(path, room)` and
  `from_manifest::<T>(manifest)`. The view is walked through `stacked`, so
  `meta.replace` and `meta.unset` are followed, a list appends lowest layer
  first, an array of tables is indexed across the layers, strings borrow from
  the room and nothing is allocated. `BadSchema` names the file as the reader
  names it, the line, the key and, inside a list, the element.
- Tests: `tests/reading_into_a_type.rs` (11) and
  `tests/every_refusal_names_where_it_stands.rs` (9) in the new crate, and an
  entry's string and line in `renki-manifest`'s `the_toml_store.rs`. The
  `renki`, `renki-manifest` and `renki-manifest-serde` suites are green, and
  `renki-manifest` builds with and without `processes`. Leaving `meta` in the
  root's names fails two tests, so the walk's exclusion is held.

## The two line markers

`src/node.rs` holds two type aliases, each with a line marker:

- `Answer<'r, T>`, core's `Result`, marked for `no-bare-result`;
- `Next<'r, T>`, core's `Option` inside it, marked for `no-bare-option`.

The crate takes notko, so both lints hold it by its nature, over every line.
serde's `Deserializer`, `MapAccess`, `SeqAccess`, `EnumAccess` and
`VariantAccess` fix core's `Result` as the answer of every method and core's
`Option` as the next of every access, so the crate cannot implement them
without naming both. A lint's scope is a whole crate, and leaving this crate
out would leave out every other line of it, which the lints should keep
holding. So each type is named once, on one line, and every signature uses
the alias. Nothing public names either: the error type and the deserializer
are private, and a caller is handed `BadSchema` and `BadManifest`.

## Left open

- `the_dump_writes_an_array_of_inline_tables_inline_and_no_fixt`: an array
  of inline tables is written inline by the dump, and no fixture covers it.
- `a_closed_design_round_s_end_tag_has_no_route`: the round's end tag is not
  set, since the forge tool tags a version on a trunk's commit only.
