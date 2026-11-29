# Review of renki's release preparation, pass 1

Branch `work/renki-registry-parser` at 2027881 against `dev` at 513ecbb. Nothing was built or run in this pass.

## Verdict

Merge after fixes. The manifest moves are consistent and correct; one decision of the round record rests on the wrong comparison, and two problems would ship with the first publication of renki-manifest and renki-manifest-serde.

## Findings

1. **blocker**, the topic of round 202611292128 (line 5) and the matching claims of both changelists. renki-dirs is said to stay at `0.0.2` because its published `0.0.2` holds the same code. The published `0.0.2` was cut from b8d5bc2, inside 0.0.4, not from `0.0.5-rc.4`. Against the published package, `src/lib.rs:159` differs in a rustdoc example (a later commit renamed its tool to `widget`), the README differs by 83 lines, and the shipped tests (`tests/every_root_on_every_platform.rs:67,258,264,280`) name another tool and credit a ruling to a person. The code is identical, so no bump is owed for compatibility, but leaving `0.0.2` keeps those names on the registry and its documentation for good. Fix: move renki-dirs to `0.0.3`, require it from `mock/crates/renki/Cargo.toml:58`, update its README's install line, make the shipped tests name nothing outside the crate, and correct the record to measure from the published package.
2. **blocker**, `mock/crates/renki-manifest/README.md:11` and its template. It says the TOML store and the deserialiser "come in a later release", but `Toml`, `TomlDocument`, `Manifest` and `Rooms` are exported (`src/lib.rs:54-70`) and the deserialiser is renki-manifest-serde; the paragraph on what is here now is stale for the same reason. This would be the crate's first page on the registry. Fix: describe the crate as it ships.
3. **should-fix**, `mock/crates/renki-manifest-serde/Cargo.toml:1-13`. No `homepage` or `repository`, which every sibling has. Add both.
4. **should-fix**, `mock/crates/renki-manifest/Cargo.toml:15-18`. `include` ships `tests/writer/*/*` but not `tests/the_toml_store.rs`, the only file reading those fixtures, which needs nothing outside the crate. Add it to `include`, or drop the fixtures and the comment's claim.
5. **nit**, `mock/crates/renki/Cargo.toml:65`, `mock/crates/renki-manifest-serde/Cargo.toml:22,29`. Only renki-manifest's manifest explains the exact pin on tomlfuse-parse. Give the others the same reason, and say the pin becomes a caret on `0.0.1` once that ships, since cargo holds `0.0.1-rc.1` and `0.0.1` in one compatibility class.

## Verified

The four tomlfuse-parse entries are `=0.0.1-rc.1` and the six renki-config entries `0.0.3`, with no git pin left. `Cargo.lock` changes only those two, the checksum matching the registry's. The registry tomlfuse-parse descends from the old pin with one added `impl Default`. An exact pin is right for a release candidate whose types sit in a public API. `0.0.3` is free on the registry and right for renki-config. renki's own version is untouched. renki-manifest and renki-manifest-serde are new on the registry, each with a licence and a README. The round's records are complete, and commit subjects are well formed.
