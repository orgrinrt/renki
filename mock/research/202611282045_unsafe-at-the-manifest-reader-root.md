# unsafe at the manifest reader's root

Round 202611282035, closed.

- `renki-manifest` allows `unsafe` as a whole. `#![deny(unsafe_code)]` and the `#[allow(unsafe_code)]` on `mod unix` are both gone, and the crate carries no attribute about `unsafe` at all.
- Its rustdoc root has an `unsafe` section, and its README, README template and DESIGN say the same: the crate calls the C library directly with no dependency between, since it has no `std::fs`, and every such call sits in the module `Unix` lives in.
- A safe feature, which would swap those calls for a safe dependency, is left for later.
- The crate did not build with the feature `processes`. The base's directory was bound as `_bdir` and read as `bdir`, and `listed_of` was not imported. Both are fixed, and `cargo test -p renki-manifest` passes with and without `--all-features`, with no warning. The workspace's tests pass.
- Nothing runs the crate with `processes` on by default, which is how the break went unseen. That gap is open.
- The round records no longer name who decided.
