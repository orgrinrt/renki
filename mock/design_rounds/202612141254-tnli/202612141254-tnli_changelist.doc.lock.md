# doc changelist

Descends from `202612141254-tnli_topic.the-lint-step-with-warnings-denied.md`.

No design template, readme or generated document changes, and no public item changes its signature.

## Left as it is, read and current

- `mock/crates/renki/DESIGN.md.tmpl`: it names `resolved_and_built` twice, as the function that pairs a resolution with its build and as the one the build is handed to as a function. Both sentences stay true with the arguments grouped, and the template names no argument list, no `from_before`, no `checked`, no `updated` and no `shown`. Every function reshaped is `pub(crate)` of `renki`, and `from_before` is private.
- `mock/crates/renki-config/DESIGN.md.tmpl` and `mock/crates/renki-manifest-serde/DESIGN.md.tmpl`: the round touches only their tests, and the templates say nothing of the test helpers.
- Every readme, `docs/` and the versions: unchanged, so no version moves and the generated documents are regenerated to the same text.

## Claims the source changelist will carry

- `Asking` of `resolution` and `Places` of `pin_query` are new, both `pub(crate)`; no item of any crate's public surface changes.
- `from_before` of `Run` is renamed `have_from_before`; it is private.
- The tests that hold each reshaped function keep their assertions; only the way a call hands its arguments changes.
- A test binary takes only the helpers it calls.
- `cargo clippy --all-targets --all-features -- -D warnings` is silent at the root.
