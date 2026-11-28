# The serde reader without notko, and the last of `toml`

Branch `work/renki-layers-3`, round `202611281755`, answering the review of
`b35f74c`.

## The two markers

`renki-manifest-serde` takes no notko in `[dependencies]`, so it is not of
the stack as the bare-type lints read it (`#![no_std]` and naming arvo, notko
or the string crate), and its core `Result` and `Option` are no finding. The
markers on `Answer` and `Next` are gone; the public answers are core's.
notko stays a dev-dependency for one test, which the lints do not read.

## The `toml` claim

Implemented. `toml` left `renki`'s dependencies. `src/toml.rs` holds the
shelves, the parse and `read_as`. The pin header, `Cargo.toml`, cargo's
configuration, the descriptor, the registry (read and written) and cargo's
`.crates.toml` all read through `renki-manifest`. The registry is written by
`registry_render.rs` with the store's `write_key` and `write_string`, now
public.

Found on the way: a TOML name holding a dot, `"a 1.0.0"`, is unreachable
through the store's dotted keys, since every reader splits a key at each dot.
Ticket `a_toml_name_holding_a_dot_is_unreachable_through_the_store_s`; the
test is in the suite, ignored, tracked by `renki-manifest-serde/LEDGER.md`.
`.crates.toml` is walked by entries, so it is not hit.

## The rest

- `renki-manifest-serde/README.md` written; a readme-truth test beside it.
  `cargo package --list` now lists it.
- Public surface: root `README.md` five crates, seven dependencies with six
  the stack's own, the same in `renki`'s readme and description; root
  `Cargo.toml` names the five.
- Changelog: `fix: edit a key in place where the old writer edited the wrong
  text`, with three launcher-level `config set` tests.
- FIXMEs: every marker in `renki-config` and `renki-dirs` cites its ticket:
  `renki_config_s_strings_port_to_the_string_crate_s_str`,
  `renki_config_s_booleans_port_to_arvo_s_bool`,
  `renki_config_s_numbers_port_to_arvo_s_numeric_types`,
  `renki_dirs_s_strings_port_to_the_string_crate_s_str`.

## Tests

`cargo test --workspace`: no failure. `cargo mock --lint-only`: all lints
passed, one warning (`export-count` on `renki-dirs`, as before).
