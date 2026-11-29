# Review of a moved pin under any cargo layout, pass 2

Branch `work/renki-launcher-fresh-build` at 30ac423 against `dev` at 14fdce5; the new part is d3bd880..30ac423. The repository declares no canon, so the design stands in for it. Nothing was built or run in this pass.

## Verdict

No blockers. Every pass-1 blocker is fixed or shown by measurement not to occur.

## Pass 1

- Blocker 1 is fixed: the clean runs against the installed package (`cargo.rs:177-180`), tested on a checkout with no `[workspace]` (`a_new_revision_shapes.rs:95`).
- Blocker 2 does not occur: the probe shows `clean -p` matches by name with only a warning; the test at `a_new_revision_shapes.rs:119` guards the shape, and the ids are still passed as cargo reported them.
- Blocker 3 is fixed: a failed clean is `NotStarted` through `failed_clean`, no second install runs, and the binary is removed (`cargo.rs:325-328`), tested with a stand-in cargo whose clean exits 1.
- Items 4 to 10 are answered: the sketch's findings, the newer-layout outputs of the pinned nightly, the consuming-workspace and lock-wait runs, a toolchain file per arm, `NotStarted` asserted, the label per selector, the motivation restated.

## Findings

1. **should-fix**, `cargo.rs:188` and `:206-208`. The lockfile check and its removal can race: two installs of one revision share one checkout, so a clean that wrote the lockfile can remove it after another install chose `--frozen` on seeing it, which then fails with a misleading refusal. A lockfile that existed before the check is never removed. Fix: an advisory lock in the cache keyed on the workspace root from the check through the removal, or a retry under `--offline` when a `--frozen` clean fails and the lockfile is gone. A failed removal is discarded silently; say it in the refusal.
2. **should-fix**, `cargo.rs:186-188`, `:223-230`. Where `locate-project` fails the code falls back to `--frozen`, which the design does not say, and the refusal drops `locate-project`'s own error. Fix: a sentence in the design, and a stand-in whose `locate-project` exits 1 over a locked and an unlocked arm.
3. **should-fix**, `a_new_revision_shapes.rs:111,136,158,201`. The four shape tests run the older layout only; run each over both.
4. **should-fix**, needs a run, `a_new_revision.rs:40-58`. A missing pinned channel fails loudly naming the install command, which suits a repository with no CI workflows; a cargo without rustup fails every fixture test, which the crate's test notes should say.
5. **nit**, `a_new_revision.rs:434,451`. A fixture id names another tool's crate; it predates this branch. Rename it to something neutral.
6. **nit**, fixed at the head: the topic of round 202611292025 now states the reason for the revision label without pointing at anyone.
7. **nit**, `cargo.rs:188`. `is_file()` is false for a dangling `Cargo.lock` symlink, which a later removal would delete; `symlink_metadata` closes it.

## Verified

Commit subjects follow the convention. The design text matches the clean's flags, the target and build directories. Probe outputs scrub their paths. The round records are consistent. `cargo.rs` and both test files are under 500 lines.
