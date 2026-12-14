# `renki-manifest-serde`

> A layered manifest read straight into a tool's own type through serde, borrowing from memory the caller gives. no_std, no alloc, unix.

`renki-manifest` reads a manifest off the disk with its layers and answers every key of the merged view. This crate hands that view to serde, so a tool gets its manifest as a type of its own and nothing is built on the way: a list appended across the layers is visited layer by layer, and every string the type takes borrows from the memory the manifest was read into. When the type refuses something, the refusal names the file, the line and the key that wrote it, on one line.

A name the file spells quoted reaches the type without its quotes, borrowed from the memory where it holds no escape. One that holds an escape is decoded into 256 bytes the deserializer keeps and handed as a passing string, and a longer one is refused at its key.

A tool that only wants the dump or the stack takes `renki-manifest` alone, and no serde comes with it.

## Usage

```toml
[dependencies]
renki-manifest-serde = "0.0.1-rc.2"
renki-manifest = "0.0.1-rc.2"
serde = { version = "1", default-features = false, features = ["derive"] }
```

```rust,no_run
use renki_manifest::Rooms;
use renki_manifest_serde::{read, BadManifest};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct App<'a> {
    name: &'a str,
}

let mut rooms = Rooms::<{ 64 * 1024 }, 4096, { 16 * 1024 }, 16>::new();
match read::<App<'_>>("app.toml", &mut rooms.room()) {
    Ok(app) => { let _ = app.name; },
    Err(refused @ BadManifest::Schema(_)) => eprintln!("{refused}"),
    Err(refused) => eprintln!("{refused}"),
}
```

`from_manifest` reads a manifest already found, and `from_view` a stack of layers built by hand, such as one layer over a text parsed with no manifest to find.

## License

MPL-2.0.
