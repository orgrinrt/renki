# src changelist

Descends from `202612141617-bnfw_changelist.doc.lock.md`, which descends from `202612141617-bnfw_topic.the-readmes-on-what-a-reader-takes.md`.

One test file changes, in `renki`. No source of a crate changes, no manifest, version or lock file moves, and nothing is published.

## The list of names the readme of `renki` may use

- `mock/crates/renki/tests/the_readme_tells_the_truth_about_the_package.rs`: `NAMEABLE` takes `Header`, `Header::of_keys` and `with_manifest`, and `every_name_here_is_a_name_this_crate_has` takes a reference to each that the compiler checks: `Header::of_keys` as a function of a `PinKeys` and a `Stack` over `Toml` answering a `Header`, and `with_manifest` called on a path with no base, which answers the closure's `Ok` over the empty stack. The count it asserts goes from 36 to 39.

## Claims

- `every_name_here_is_a_name_this_crate_has` and `the_readme_names_nothing_this_crate_does_not_have` of `renki` pass, the second over the readme with the paragraph on `with_manifest` and `Header::of_keys`.
- `the_readme_tells_the_truth_about_the_package` of `renki-config` passes over its readme with the paragraph on `Stack::untracked` and `StackedBuilt`.
- The paragraphs match the source: `Stack::untracked`, `StackedBuilt`, `with_manifest` and `Header::of_keys` are public items under the spellings the readmes use.

## Open

- The readme of `renki` speaks in the first person where it says the api has not settled. It is published so and is left as written, the design having no word on whether a readme may.
- The rustdoc of the public items added by the last round was not read by this round, which is of the readmes.
