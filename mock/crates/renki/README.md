# `renki`

[![Crates.io](https://img.shields.io/crates/v/renki)](https://crates.io/crates/renki) [![docs.rs](https://img.shields.io/docsrs/renki)](https://docs.rs/renki)

> A library for building the launcher half of a two-part command line tool. Repo discovery, the version pin and its lock, a shared cache, a backend contract and the handover. Unix only, eight dependencies, six of them ours.

Tools that come in two halves, an engine that does the work and a launcher that finds the repo, reads the version the repo pins, builds that exact engine once into a shared cache and hands over to it, end up with the same second half every time. `renki` is that half, with everything specific to any one tool taken back out of it. A const `Tool` names the config file, the pin keys, the engine crate and a few other things, and the rest comes with it. Anything that is one tool's and nobody else's goes through a named hook.

The engine has to be a rust crate that `cargo install` can build, since that is what the build path shells out to, and it has to accept a flag taking an absolute path, because the launcher always puts that flag and the working directory in front of whatever the user typed. It's unix only, and a build error elsewhere, since the handover is `exec`. It's under active development and the api hasn't settled, so I'd not put anything load-bearing on it yet.

## Usage

```bash
cargo add renki
```

```toml
[dependencies]
renki = "0.0.5-rc.8"
```

Pin the exact version rather than a range, since `0.0.x` releases are incompatible with each other anyway, and a new field on `Tool` breaks the build unless the literal spreads `Tool::CONVENTIONS` and lets the base answer the ones it has no opinion about. `renki` is a library and not installed as a command. What goes on `PATH` is the launcher built with it.

A launcher for a tool called `widget` comes to about this much:

```rust,no_run
use renki::{pin_keys, Tool};

const TOOL: Tool = Tool {
    short:           "widget",     // WIDGET_ROOT, WIDGET_CACHE, `widget: ...` on diagnostics
    config_file:     "widget.toml",
    pin_keys:        pin_keys!("widget"),   // widget_version, _rev, _branch, _tag, _git, _built
    engine_crate:    "widget-engine",
    cache_namespace: "widget",     // ~/.cache/widget/, the tool's alone
    default_url:     "https://github.com/o/widget.git",
    launcher_crate:  "widget",     // how it finds itself in cargo's install ledger
    ..Tool::CONVENTIONS            // .git anchor, --dir, --engine, a `locate` query,
                                   // no hooks, and it chases its own branch
};

// checked at build time, not on the first run: every name here ends up in a
// path, a command line or a config key, and an empty one runs and misbehaves
const _: () = assert!(TOOL.defect().is_none());

fn main() -> std::process::ExitCode {
    // SAFETY: first statement of main, before any thread exists
    unsafe { renki::run(&TOOL) }
}
```

`run` is unsafe because it drops the repo-location `GIT_*` variables out of the environment before anything else happens, which is process-global, so it belongs as the first statement of `main` and nowhere else. A `main` that has to do something first can use `run_without_sanitizing` and keep those variables from confusing the engine itself.

A repo using it then carries a `widget_version = "0.4.1"` in its `widget.toml`, and what `widget` runs in that repo is the commit that version's tag points at, built once per tag and commit, source url and toolchain, or once per version where the registry builds it, and shared by every repo that lands on the same ones. A `rustup update` rebuilds the cached engines next time they're wanted, since the compiler is part of the compilation input. The config holds the pin keys, the working directory's key where the tool has one, and the settings the tool declares, and where the tool declares settings, a key that is neither is refused by name. A tool whose engine reads keys of its own out of the same file says so with `Tool::repo_file` set to `RepoFile::EngineReadsToo`, and then only the person's file is checked for keys that are no setting.

The version can be a range too, `widget_version = "^0.4"`, which takes the highest release tag inside it. Every pin from a tracked file is resolved once and the answer kept in `widget.lock` beside `widget.toml`, which the repo commits, so every clone runs the same commit and a run with a lock never asks the remote what its pin means. A tag that moves on the remote changes nothing until the lock does. The lock moves when the pin is edited and on `widget pin update`, which has the new engine in hand before it writes, and a run says once a day if there is a newer version or a branch head past the lock. `widget pin` prints what the pin came to and where the engine came from, and `widget pin check` asks the remote for newer ones right now. A pin from an untracked layer like `widget.local.toml` is one machine's own and is resolved on every run, with no lock.

A run whose pin has moved to a commit that isn't built yet, by a pull or by a branch moving on, doesn't wait for it. It runs the engine this repo had last, says so in one line on stderr with both commits named, and has the new one built beside itself, so the first run after that build is on the new one. A fresh worktree does the same when another checkout of the repo has run the tool on the same pin. The engine that runs in the meantime is always one a pin of this repo named, from the same url and, where it was compiled here, by the same toolchain, and an untracked override and the repo's own pin never stand in for each other. Where there's no such engine the run builds and waits. `widget pin build` always waits, for a script that has to have the pin's own engine. A commit that doesn't build is said on every run with where its log is, and it's tried again an hour after it failed, or right away with that verb.

A repo can also name files of the engine built elsewhere, in a `widget_built` table keyed by target, each row holding the `rev`, the `url` and the `sha256` of the file. Where a row is for the target the launcher was built for and its `rev` is the commit the pin resolved to, the file is read, checked against the digest and against what this machine runs, and run in place of a build, so the machine needs no toolchain. An https address is read with `curl`, so that needs to be on the path. A file that can't be read, doesn't match its digest or isn't an executable for this target is thrown away and the engine is built from source as it would have been, and `WIDGET_NO_BUILT_ENGINE` set to anything but empty makes a run take no row at all. A `file:` address is only taken from an untracked layer, since a path is one machine's own.

The anchor is worth deciding rather than taking the default. `Anchor::Marker` walks up to the nearest directory holding a given name and suits a config inside a repository, and `Anchor::ConfigFile` walks up to the nearest directory holding the config itself, which suits a config sitting above a pile of repositories. The `VersionSource::GitTag` default resolves a version pin to the tag of the same name in the pinned url and nothing else, and `RegistryThenGitTag` is for once the engine's name on crates.io is yours.

The launcher answers `widget locate` itself, printing the repo root, the config and the working directory as `key=value` lines for scripts to read. `--engine <path>` builds from a checkout instead of the pin, for working on the engine, `widget config` reads and writes the tool's settings through `renki-config`, and `widget pin` answers for the pin as above. A tool can add questions of its own with `Tool::commands`, which run before the launcher looks for a root. Verbs of the engine that are about the directory you're in and not about a repo can run outside every repo too, with `Tool::outside` naming them and the person's setting that says which repo's engine to use there.

## Where it keeps things

Builds, built files read from a row, materialised tools and the last head of a branch pin that has no lock go in the cache, and the one small registry of which repos have run the tool and the record of the daily ask go in the state directory, both placed by `renki-dirs`. Emptying the cache only costs a rebuild, so deleting it is always safe. An engine compiles its dependencies where the repository's own cargo builds them, and in a linked worktree that's the main checkout's directory, so only its binary stays in the cache, and a pin that moved to another revision of the same repository is still built from that revision's own sources. A build nothing points at any more is removed by the next run, and one still pinned that nobody has wanted for `Tool::cache_retention`, thirty days by default, goes the same way.

A launcher started from a cargo build script builds nothing, since cargo holds the build directory's lock for as long as the script runs and a build started under it would wait for that lock forever. An engine already built for the pin runs like always, and a pin with no engine yet is refused with a line telling to run `widget pin build` from a shell first. A `cargo run` and a test binary are not build scripts and build as usual.

The environment variables are all named after the tool's short name. `WIDGET_ROOT` replaces the walk up for the anchor, and `WIDGET_CACHE` and `WIDGET_STATE` put the cache and the registry at a whole path, not a parent. `WIDGET_CONFIG` does the same for the person's config directory, and `WIDGET_NO_SELF_UPDATE` skips the check on whether the launcher itself has moved on, which is otherwise done at most once an hour. A tool command is handed `WIDGET_WORKSPACE` and `WIDGET_TOOL_ROOT`, and the engine reads one variable per setting, like `WIDGET_CFG_MODEL_BASE` for `model.base`, and `WIDGET_CONFIG_FILE` naming the settings file. It's also told where it came from in `WIDGET_ENGINE_FROM`, `built`, `source` or `registry`, the commit it was built from in `WIDGET_ENGINE_COMMIT`, and the source that commit is of in `WIDGET_ENGINE_URL`. A registry build and an engine kept from before the lock get neither of those two, and an engine run by `--engine` gets none of the three.

An engine, or any other tool reading the same manifest beside the launcher, can read it as the launcher does. `with_manifest` reads a manifest with its layers into memory it grows until the text fits, within eight reads, and hands the merged stack to the closure it is given, and `Header::of_keys` reads the pin and its url out of that stack by the names of the pin's keys, with no `Tool` to build for it, and says whether a layer git is not to track held either of them. The pin comes out as the launcher reads it, so a tool beside it has no reading of its own that could part from the launcher's.

Fetching and building is a contract, `Backend`, with `Cargo`, `Local`, `Git` and `BuiltFile` shipping and a tool's own going beside them. A host reads tool descriptors out of its own config, where `Descriptor` is a parsed `tool.toml` and `Located` is what it becomes once a backend has put it somewhere. `Descriptor::check` refuses values that would read as something other than data, like a `rev` that's a flag to git or a `run` that climbs out of the tool.

This is not a version manager. It has no toolchains and no shims, and the repo names a version and that is the one it builds and runs.

## License

> The project is licensed under the **Mozilla Public License 2.0**.

`SPDX-License-Identifier: MPL-2.0`

> You can check out the full license [here](https://github.com/orgrinrt/renki/blob/main/LICENSE)
