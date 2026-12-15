# src changelist

Descends from `202612150931-wdiy_changelist.doc.lock.md`, which descends from `202612150931-wdiy_topic.a-file-the-engine-reads-too.md`.

Only the crate `renki` changes. No version, manifest or lock file moves, no changelog is written, and nothing is published.

## The descriptor

- `mock/crates/renki/src/tool.rs`: a public enum `RepoFile`, `#[non_exhaustive]`, deriving `Debug`, `Clone`, `Copy`, `PartialEq` and `Eq`, with `RepoFile::LauncherOnly`, the repository's file holding the launcher's keys and the settings alone, and `RepoFile::EngineReadsToo`, the repository's file being the engine's manifest too. `Tool` gains the public field `repo_file: RepoFile`, documented by what it changes of the schema check, and `Tool::CONVENTIONS` gives `RepoFile::LauncherOnly`.
- `mock/crates/renki/src/lib.rs`: `RepoFile` is exported beside `Tool`.

## The check

- `mock/crates/renki/src/config/mod.rs`, `resolve_stacks`: the repository's stack is asked for unknown keys only where `tool.repo_file` is `RepoFile::LauncherOnly`. The person's file is asked as before for every tool with settings, the repository's stack is asked for misplaced keys and every setting is resolved, in both cases. A tool with no settings returns before any of it, as before.

## Tests

- `mock/crates/renki/src/config/shared_file_tests.rs`, new, a module of `config` by `#[path]`: a tool of `RepoFile::EngineReadsToo` resolves its settings over a repository text holding keys and tables of its engine beside the pin keys, by `resolve_all`, which is `resolve_stacks` over a stack of one layer each, with the control that the same texts are refused under `RepoFile::LauncherOnly`; the same over files with a layer beside the base, by `RunFiles::read`, which is what a run that reaches the engine reads; and one test each for the refusals the shape keeps: an unknown key of the person's file, a setting of the person's scope in the repository's file, a value a setting's kind refuses from either file; the misspelt setting in such a repository file not refused, with the control that it is refused under `RepoFile::LauncherOnly`; and a tool with no settings refusing no key under either answer.
- `mock/crates/renki/src/lib_tests/commands.rs`: a tool command of a tool of `RepoFile::EngineReadsToo`, run by `run_command` with a root whose file holds keys of its engine, is handed the repository's setting.
- `mock/crates/renki/src/tool_tests.rs`: `Tool::CONVENTIONS` gives `RepoFile::LauncherOnly`, and the descriptor that writes every field out, which exists to break at a new field of `Tool`, writes `repo_file` too.
- `mock/crates/renki/tests/the_readme_tells_the_truth_about_the_package.rs`: `NAMEABLE` takes `RepoFile::EngineReadsToo` and `Tool::repo_file`, each referenced in `every_name_here_is_a_name_this_crate_has`, and the count goes from 39 to 41.
- The existing tests of the check, `a_file_with_every_key_the_launcher_reads_is_not_refused_and_an_unknown_key_is`, `a_pin_key_in_the_persons_file_is_an_unknown_key_with_a_setting_beside_it_taken` and `a_tool_with_no_settings_resolves_none_and_refuses_no_key`, are kept as they are: their tool spreads the base and they still say what is so.

## Claims

- The new tests that a tool of `RepoFile::EngineReadsToo` resolves its settings fail with the check as it was, each refusing the first key of the engine's.
- Each test of a kept refusal fails under a change of `resolve_stacks` that drops that refusal for such a tool.
- `mock/test-history/` carries the record of one whole `cargo mock test`, and `cargo mock --lint-only --commit` is green.
