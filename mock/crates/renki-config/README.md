# `renki-config`

[![Crates.io](https://img.shields.io/crates/v/renki-config)](https://crates.io/crates/renki-config) [![docs.rs](https://img.shields.io/docsrs/renki-config)](https://docs.rs/renki-config)

> A tool's configuration as contracts. Kinds and scopes as marker types, a typed setting and its erased row, a store contract, a resolver with provenance, and the kinds a pin is written in. no_std, no alloc, one dependency and serde behind a feature.


A tool's settings each have a kind, a scope and a default, and something has to read every one of them from the places a value can come from, in one fixed order, and say which place won. This crate is that schema and that resolver, as contracts. A kind is a marker type saying how text and a file's value become one of its values and back, a scope says which files are read, and a setting carries both in its type, so a default of the wrong shape is refused where it is declared. A store is what a file format implements, and the resolver runs over any store and yields the value and its source for each setting.

Nothing here reads a file or the environment, allocates, or names `std`. The reader beside it, `renki-manifest`, implements the store for TOML and does the reading, and an engine in rust reads the same contracts back out of its environment. Strings are borrowed `&str` and integers are `i64` for now, and it builds on any target, unix or not.

The kinds a launcher reads a pin and a built file in are here too, `Commit`, `Target`, `Address`, `Sha256`, `Version`, `Requirement` and the row `Built`, so anything else reading the same manifest on any platform takes the same types and refuses a bad value with the same line. The feature `serde` reads each of them through serde, and is the only thing here that brings serde in. The module `dotted` reads a key by its segments, and a segment spelled quoted is one name, dots and all.

Which layers git is not to track is answered here once, by `Stack::untracked`, which gives the words of `meta.overlays.untracked` from the base, or from `defaults` where the base sets none, and nothing where neither does, which reads as `local`, `secret` and `private`, so a reader beside the launcher keeps no list of its own that could part from the launcher's. `StackedBuilt` walks the rows of built files of every layer in a stack, lowest first, and refuses a `file:` row in a layer git tracks, while which row of a target is kept is left to the reader.

## Usage

```toml
[dependencies]
renki-config = "0.0.3-rc.2"
```

A tool declares its settings as a static table of rows, each built from a typed setting for the store it keeps its file in:

```rust
use renki_config::{Choice, Declared, Either, Int, Setting, Store, Text, User, choices};

choices!(Theme = "dark" | "light");

fn table<S: Store>() -> [Declared<'static, S>; 3] {
    [
        Setting::<Choice<Theme>, User>::new("theme", "dark", "Which of the two the pages use.").row(),
        Setting::<Int, Either>::new("server.port", "8787", "The port the server listens on.").row(),
        Setting::<Text, User>::new("model.base", "", "The model the scorer runs on.").row(),
    ]
}
```

The kinds that ship are `Bool`, `Int`, `Text`, `PathText`, `List<K>`, `Choice<C>` and `PredicateName`, and the scopes are `User`, `Repo` and `Either`. `resolve` takes the table, the tool's short name, something answering flags and variables, and two stacks of layers, the repository's and the person's, each a base file and the layers over it, and says for each setting which place and which layer won.

## License

> The project is licensed under the **Mozilla Public License 2.0**.

`SPDX-License-Identifier: MPL-2.0`

> You can check out the full license [here](https://github.com/orgrinrt/renki/blob/main/LICENSE)
