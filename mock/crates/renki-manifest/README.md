# `renki-manifest`

> A manifest read off the disk with its layers, through the C library and into memory the caller gives. no_std, no alloc, unix.

A manifest is a base file `name.ext` and any number of layers `name.<word>.ext` beside it or reached through `meta.overlays.include`, which `renki-config` says how to find, order and merge. This crate is the part that reads them off the disk without `std` or an allocator, so a tool that only reads its manifest needs neither.

`Manifest::find` is the call that does it, given a path and a `Room`, which is the memory a read uses, lent by the caller or owned in fixed arrays by `Rooms` for a tool with no allocator. It finds the base and every layer beside it or included, answers the predicates that decide which of them count from the environment and, with the feature `processes`, a shell, and hands out the merged view as a `renki-config` `Stack` over `Toml`, the TOML store this crate implements on `tomlfuse-parse`, with every refusal naming its file. A room that falls short is refused with how much it held and how much the read wanted, so a caller with an allocator can read again with a bigger one. `Toml` and `TomlDocument` are exported as they are, for a tool that wants to read a TOML text of its own through the same contract, and `write_key` and `write_string` spell a key or a string the way the store reads them. A key is a dotted path, and a segment that holds anything but a bare key's characters is spelled quoted, as TOML writes it, so a quoted segment is one name with its dots and all.

To size the memory for a text of your own, `Toml::nodes_for` of its length says how many nodes of the index the parser can need at most, and `Toml::spelling_for` reads the text into the nodes you lend and says how many bytes of spelling it takes. Neither allocates, so a caller with an allocator allocates what they say and one without lends arrays.

Under the read is `Host`, the i/o it needs as one trait, and `Unix`, which implements it over the C library for linux, macOS, freebsd, netbsd, openbsd and illumos. It reads a whole file into a buffer the caller gives, lists a directory, resolves a path, copies an environment variable, and with the feature `processes` runs `/bin/sh -c` in a directory and answers its exit. A directory or a FIFO named like a file is refused rather than read or waited on.

Calling the C library straight like that is `unsafe` in Rust, and the crate allows it as a whole instead of hiding it behind a dependency. Every such call lives in `Unix`, so that is the one place to read to check them.

The deserialiser is the sibling crate `renki-manifest-serde`, which reads the merged view into a tool's own type through serde and depends on this one, while this crate takes none. A POSIX shell reader of the same manifests sits in the repository under `posix/`.

## Usage

```toml
[dependencies]
renki-manifest = "0.0.1-rc.2"
notko = { version = "0.0.1", default-features = false }
```

```rust,no_run
use renki_manifest::{Host, Unix};
use notko::Outcome;

let mut text = [0u8; 4096];
match Unix::read(c"app.toml", &mut text) {
    Outcome::Ok(n) => { let _ = &text[.. n]; },
    Outcome::Err(refused) => eprintln!("{refused}"),
}
```

## License

MPL-2.0.
