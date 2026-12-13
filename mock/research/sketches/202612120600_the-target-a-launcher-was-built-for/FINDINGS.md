# Sketch findings: the target a launcher was built for is known to its code at compile time, spelled as the toolchain names targets, and every name the toolchain lists fits one grammar

**Date:** 2026-12-12
**Outcome:** WORKS
**Unblocks:** keying a built file's row by the target the launcher binary was compiled for, through a build script, with no toolchain needed at run time; checking a row's key by a grammar rather than a list; stating that `renki-config` builds for targets that are not unix.

## Hypothesis
A build script sees cargo's `TARGET` and can hand it to the crate through `cargo:rustc-env`, so `env!` in the crate reads the triple the binary was compiled for. That triple equals what `rustc -vV` names as host on a native build. Every name `rustc --print target-list` prints is two to four segments joined by `-`, each segment non-empty and made of `a-z`, `0-9`, `_` and `.`. `renki-config` checks for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf`. Settled by running `probe.sh` under the repository's pinned toolchain (`nightly-2026-05-28`), with the build directory set outside the sketch.

## What was tried, in order
1. `cargo run` of the sketch's default binary. Its `build.rs` prints `cargo:rustc-env=SKETCH_TARGET=$TARGET`, and `main` prints that beside `std::env::consts`. Then `rustc -vV | grep '^host:'`. Recorded in `host.txt`:
   ```
   target=x86_64-unknown-linux-gnu
   arch=x86_64
   os=linux
   family=unix
   fits=true
   host: x86_64-unknown-linux-gnu
   ```
2. `rustc --print target-list | cargo run -- --grammar`, recorded in `grammar.txt`:
   ```
   read=322 refused=0
   ```
3. Shown able to fail: five malformed names through the same reader, recorded in `negative.txt`:
   ```
   refused X86_64-unknown-linux-gnu
   refused x86_64
   refused a-b-c-d-e
   refused x86_64--linux
   refused x86_64-unknown-linux gnu
   read=5 refused=5
   ```
4. `cargo build --target wasm32-unknown-unknown --bins`, which builds the sketch's binary and its control, `src/bin/control.rs`. The control is the same package with the same build script and does not read `SKETCH_TARGET`. Each `.wasm` was then searched for the triple. Recorded in `wasm.txt`:
   ```
   the-target-a-launcher-was-built-for: lines holding the triple: 1
   control: lines holding the triple: 0
   ```
   The first run of the extended probe failed before any output, because `cargo run` had two binaries to choose from: `` error: `cargo run` could not determine which binary to run. Use the `--bin` option to specify a binary, or the `default-run` manifest key. `` Setting `default-run` in `Cargo.toml` fixed it, and the run above is the one after.
5. `cargo check --manifest-path ../../../crates/renki-config/Cargo.toml --target <t>` for the two installed targets that are not unix. Recorded in `config-any.txt`, with each standard error in `config-<t>.err`; both files are empty:
   ```
   wasm32-unknown-unknown checks
   thumbv7em-none-eabihf checks
   ```
The whole probe exited 0.

## The result
- A build script's `TARGET`, handed on through `cargo:rustc-env`, can be read by `env!` in the crate.
- On a native build it equals the host triple `rustc -vV` names.
- A build for another target embeds that target's triple. The control, which does not read the variable, holds no copy of it. So the triple is in the binary because the crate reads the variable the build script hands on, and not because of the build script alone or the standard library of the target.
- `std::env::consts` gives `x86_64`, `linux` and `unix`: no vendor and no environment.
- All 322 target names of the pinned toolchain fit the grammar. The grammar refuses an upper-case letter, a single segment, five segments, an empty segment and a space.
- `renki-config` checks for `wasm32-unknown-unknown` and `thumbv7em-none-eabihf` with no error output.

## What is NOT established
- That `std::env::consts` reads the same for a gnu and a musl build. Its documentation says so, but it is unobserved here, since no musl target is installed.
- A custom target given by a JSON file: its `TARGET` is the file's stem, untested here.
- That later toolchains keep every name inside the grammar.
- Anything that needs a network: what an https address answers for a private or a missing release file, and how a redirect from a forge looks. Observing those needs a fetch from a public and a private release with `curl -sS -o /dev/null -w '%{http_code} %{redirect_url}'`.
- That `renki-manifest-serde`, `renki-dirs` or `renki` build for any of these targets. They are not meant to.
