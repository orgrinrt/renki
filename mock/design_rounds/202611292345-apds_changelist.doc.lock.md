# doc changelist

Descends from `202611292345-apds_topic.the-members-ship-as-candidates-beside-renki.md`, which it consumes whole. No other flat topic is in `design_rounds/`.

## What lands

- `mock/crates/renki-config/README.md`: the install block names `renki-config = "0.0.3-rc.1"`.
- `mock/crates/renki-dirs/README.md`: the install block names `renki-dirs = "0.0.3-rc.1"`.
- `mock/crates/renki-manifest/README.md`: the install block names `renki-manifest = "0.0.1-rc.1"`.
- `mock/crates/renki-manifest-serde/README.md`: the install block names `renki-manifest-serde = "0.0.1-rc.1"` and `renki-manifest = "0.0.1-rc.1"`.
- `docs/STRUCTURE.md`, regenerated; it carries the same install blocks and takes the same changes, and its generation stamp moves.
- No change in the `README.md.tmpl` files, which carry no version, in the root readme, which names none, or in `mock/crates/renki/README.md`, which names `renki` only.

## Claims the source changelist will carry

- CHANGE `version` in the manifests of `renki-config`, `renki-dirs`, `renki-manifest` and `renki-manifest-serde` to `0.0.3-rc.1`, `0.0.3-rc.1`, `0.0.1-rc.1` and `0.0.1-rc.1`.
- CHANGE every dependency on one of the four in `renki`, `renki-manifest` and `renki-manifest-serde`, dev-dependencies included, to an exact requirement on the candidate with its `path` kept, under the comment the `tomlfuse-parse` pin carries.
- CHANGE `Cargo.lock` to the four candidate versions.
- CHANGE none in `renki`'s own version, in any test, or in the changelog.
