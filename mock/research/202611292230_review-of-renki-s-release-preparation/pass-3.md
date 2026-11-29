# Review of renki's release preparation, pass 3

Head fe70ea2 against dev 513ecbb. Verdict: merge after fixes; nothing blocks the packages from building or publishing.

## Pass 2 findings, confirmed fixed

- The `include_str` fixture ships: `mock/crates/renki/Cargo.toml:40` adds `src/registry_tests/*.toml`.
- No other tool's name is left in the shipped tests; the absent-variable list still holds three distinct names.
- The `renki-manifest` README example matches `Host::read` returning `Outcome<usize, BadRead<'p>>`.
- The pin reason stands at `renki-manifest/Cargo.toml:23`.

## Findings

1. `mock/crates/renki-manifest/README.md:17-19` and `mock/crates/renki-dirs/README.md:14-16`: the usage examples `use notko::...`, but neither install block lists `notko` and neither crate re-exports `Outcome`. Add `notko` to both install blocks, or re-export the type.
2. `renki-manifest`, `renki-dirs` and `renki-manifest-serde`: no doctest compiles their README examples, which is how the wrong example shipped to pass 2. `renki-config/src/lib.rs:46` already has the fix, `#![cfg_attr(doctest, doc = include_str!("../README.md"))]`; put it in all three, with `no_run` where the example would act.
3. The round records of removing the other tool names (`202611292203`, `202611292219`) spell those names out again. Reword them to "a tool built on renki". The same names stand on dev already in a rendered page and in earlier rounds.

## Verified

- Every path dependency carries a version; `tomlfuse-parse` is `=0.0.1-rc.1` everywhere, with no git dependency left.
- `renki-manifest`'s `include` covers what its shipped tests read; the path-only self dev-dependency is stripped on publish and its one user is behind `cfg(feature = "processes")`.
- The `renki-manifest-serde` README example matches its API.
- No commit on the branch carries a byline, ticket key or session marker.
