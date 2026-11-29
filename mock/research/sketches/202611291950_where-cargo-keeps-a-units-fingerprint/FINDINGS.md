# Sketch findings: where cargo keeps a unit's fingerprint, and what `cargo clean -p` reaches

**Date:** 2026-11-29
**Outcome:** WORKS
**Unblocks:** forgetting a moved pin's path units through cargo itself, whatever layout the build directory has, as rounds 202611291956 and 202611292025 do.

## Hypothesis

A git install over a shared build directory reuses another revision's path units when cargo finds them fresh. The earlier guard removed their fingerprints under `release/.fingerprint/`. If newer cargo keeps a unit somewhere else, the guard removes nothing and the moved pin runs the old revision. If `cargo clean -p` against the installed package removes those units wherever cargo keeps them, the guard need not know the layout.

It would be settled by installing two revisions of one repository over one build directory with each toolchain, and by reading what the second one prints.

## What was tried

1. `tests/probe.rs`: a two-package workspace installed by `--git` at two revisions over one build directory, with each toolchain in a scratch directory of its own and its own cargo home. Outputs: `probe-output-<toolchain>.txt`.
2. The same with cargo's unstable newer layout switched on (`RUSTC_BOOTSTRAP=1`, `CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT=true`): `probe-output-<toolchain>+new-layout.txt`.
3. `tests/clean.rs`: the shipped clean against several repository shapes (`clean-output-<toolchain>.txt`): a root package with a path dependency and no `[workspace]`; a path package sharing its name with a git one; a consuming workspace with a same-named package in the same build directory, with a clean run while it builds; a checkout with no `Cargo.lock` under `--locked`, `--frozen` and `--offline`.

## What was found

- cargo 1.97.0 and the nightly of 2026-05-28 keep a unit's fingerprint under `release/.fingerprint/<name>-<hash>`, beside `release/deps` and `release/build`. The earlier guard works there.
- cargo 1.100.1, the nightly of 2026-11-18, and either older cargo with the newer layout switched on keep each unit under `release/build/<name>/<hash>/{fingerprint,out}`, with no `.fingerprint` or `deps`. The earlier guard removes nothing, and the second revision prints the first one's word.
- `cargo clean --release -p <id>...` against the installed package's manifest removes those packages' units under both layouts, and the second revision then prints its own word. Against the first unit's manifest, in a root package with no `[workspace]`, it fails with "package ID specification ... did not match any packages".
- `clean -p` matches by name on every toolchain tried: a full package id's version and url qualifiers are ignored with a warning, and a path and a git package sharing a name are both cleaned, with no ambiguity error.
- The clean reaches more than the install: a consuming workspace's same-named units in the same build directory are removed and rebuilt by its next build; its other units stay fresh. A clean run while another build holds the build directory waits for its lock and then succeeds.
- In a checkout with no `Cargo.lock`, `--offline` writes one into the checkout; `--locked` and `--frozen` refuse to.

## What this means

Forgetting a moved pin's units is done by cargo, against the installed package's manifest, under `--frozen` where the checkout has a lockfile and under `--offline` with the written lockfile removed where it has none; a clean that fails is the error. The cost is that a consuming workspace sharing the build directory rebuilds its same-named packages after a moved pin.
