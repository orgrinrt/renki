# Review of renki's release preparation, pass 2

Head 91cff62 against `dev` at 513ecbb. Merge after fixes. The first pass's findings on the round record, the README and the pins were fixed; one of its findings did not hold, and four things were found that the first pass missed.

## Findings

1. **blocker**, `mock/crates/renki/src/registry_tests/older.rs:19`. The test reads `include_str!("written_by_the_toml_crate.toml")`, but the `include` of `mock/crates/renki/Cargo.toml` lists only `src/**/*.rs`, so the published package's tests do not compile. Add `src/registry_tests/*.toml` to `include`, and check with `cargo package -p renki --list` that the file is listed.
2. **should-fix**, `src/extension_tests/locating_and_commands.rs:150,174` and `src/registry_tests/older.rs:33` with `src/registry_tests/written_by_the_toml_crate.toml:5`. The shipped tests of `renki` still name another tool built on renki: as the second host whose workspace and tool-root variables are derived from its short name, in the list of variables that must be absent, and as the consumer name in the registry fixture. Rename them to an invented host, keep the two hosts different from each other and from the absent names, and rename the fixture and the test that reads it together. Then search every file the five crates ship for the name as a tool or host name and say what is left.
3. **should-fix**, `mock/crates/renki-manifest/README.md` and its rendered page. The usage block matches `Ok(n)` and `Err(refused)` against `Host::read`, which answers with `notko::Outcome` (`src/host.rs:25`), not `Result`. Import `notko::Outcome` and match `Outcome::Ok` and `Outcome::Err`, as the `renki-dirs` README does, keeping the package test on the usage block's import line green.
4. **nit**, `mock/crates/renki-manifest/Cargo.toml:23`. The comment above the exact `tomlfuse-parse` pin gives a different reason from its siblings. Give the reason they give: exact while the parser is a release candidate whose types sit in the public API, a caret on `0.0.1` once that ships.
5. **correction**, pass 1 finding 3. It said `renki-manifest-serde` lacked `homepage` and `repository`. Its manifest already had both before the round, and the round changed only the comment on its pin. The finding did not hold, and the round record that says the crate "gains" them should say so.

## Verified

`renki-dirs` is at `0.0.3` in its manifest, its README and the requirement in `renki`. The `renki-manifest` README describes the crate as it ships. `tests/the_toml_store.rs` ships with the fixtures it reads. The exact pin carries its reason in `renki` and `renki-manifest-serde`.
