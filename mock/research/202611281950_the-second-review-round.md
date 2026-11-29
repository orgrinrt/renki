# The second review round on the layers branch

Round 202611281934, closed at 4c1ba0d on `work/renki-layers-3`.

- Nine of the ten suppressions are gone by their causes: the three test helpers are cut along what each binary uses, the refusal test's types are read by a control test that reads each from a sound manifest, the type refusing at length is an empty enum read at the root, and `Ambient`'s directory is a field of the feature `processes`. Tests build with no warning with and without `processes`.
- `#[allow(unsafe_code)]` on `mod unix` (`mock/crates/renki-manifest/src/lib.rs:44`) stays: the crate is `no_std` and reads files and lists directories through the C library, and every such call is `unsafe`. The ways out are `rustix`, whose own unsafe does the reading, or `unix` as a crate of its own for the boundary. The maintainer's call.
- `names_collide`'s doc and `renki/Cargo.toml`'s readme comment are current.
- `Registry::load` is held to a file the trunk's `Registry::save` wrote, made by running the trunk's own code: `mock/crates/renki/src/registry_tests/older.rs`, shown failing with the file's `last_gc` made a string.
- The 221 `lint:allow` lines of `renki-config`: 194 cite `renki_config_s_strings_port_to_the_string_crate_s_str`, `renki_config_s_booleans_port_to_arvo_s_bool` or `renki_config_s_numbers_port_to_arvo_s_numeric_types`, whose jobs remove them once each crate is on the registry; the other 27 sit on a core trait's own signature and stay.
