# src changelist

Descends from `202612231932-nsum_changelist.doc.lock.md`.

The crate `renki` changes. No version and no lock line of a published crate moves, no changelog is written, and nothing is published.

- `mock/crates/renki/src/manifest.rs`: why the version key's text is no version, with the layer it stands in.
- `mock/crates/renki/src/run_files.rs`: `PinFiles` holds that reason, said by the `Base` of the file, and takes the `Base` in place of its path.
- `mock/crates/renki/src/pin_source.rs`: a pin whose text is no version is refused by it.
- `mock/crates/renki/src/config/mod.rs`: `user_file` gives a whole path.
- `mock/crates/renki/src/discover.rs`: an empty root variable is passed over in one place, for the walk and for its refusal.
- Tests of each, and of a refused value of the environment, a base whose path is not text, and a root reached through a link.
