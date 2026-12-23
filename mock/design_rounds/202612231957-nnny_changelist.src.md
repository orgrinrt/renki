# src changelist

Descends from `202612231957-nnny_changelist.doc.lock.md`.

The crate `renki` changes. No version and no lock line of a published crate moves, no changelog is written, and nothing is published.

- `mock/crates/renki/src/outside.rs`, new: `Outside`, and the root a run falls back on, or why it is refused.
- `mock/crates/renki/src/tool.rs` and `mock/crates/renki/src/tool_defects.rs`: `Tool::outside`, none in the conventions, and what is wrong with a declaration.
- `mock/crates/renki/src/discover.rs`: whether the root's variable names anything.
- `mock/crates/renki/src/lib.rs`: a run that finds no root asks for the one to fall back on. `Outside` is exported.
- `mock/crates/renki/src/selfupdate.rs`: a launcher is started again under the name it was started by.
- `mock/crates/renki/src/outside_tests.rs`, new, `mock/crates/renki/src/tool_defects_tests.rs`, `mock/crates/renki/src/selfupdate_tests.rs`, and `mock/crates/renki/tests/a_verb_outside_every_repository.rs`, new: a launcher with the declaration, started where there is no repository.
- `mock/crates/renki/src/config/mod.rs` and `mock/crates/renki/src/config/query.rs`: a setting says where it came from as `config get` does.
- `mock/crates/renki/examples/widget_outside.rs`, new: that launcher.
- `mock/crates/renki/tests/common/mod.rs`, new: what the two tests that run a launcher share, taken out of `mock/crates/renki/tests/a_run_builds_apart.rs`. The test of which tests ship reads a use of it as one that does not.
- `mock/crates/renki/src/checkouts_tests.rs` and `mock/crates/renki/src/stand_in_tests.rs`: the crate's own git for tests.
- `mock/crates/renki/tests/the_readme_tells_the_truth_about_the_package.rs`: the name the readme gives.
