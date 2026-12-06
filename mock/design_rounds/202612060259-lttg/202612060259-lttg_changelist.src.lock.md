# src changelist

Descends from `202612060259-lttg_changelist.doc.lock.md`, whose claims it carries out.

## What lands

- CHANGE `mock/crates/renki-config/src/layer.rs`: the walk of the order list matches `Literal::Str(w)` for the word and sends every other literal, in one arm, to `BadLayer::NotAWord(MetaList::Order, other.got())`. The three arms naming `Got::Bool`, `Got::Int` and `Got::List` go. No other place in `renki-config` maps a literal to its `Got`: `kind.rs` names `Got::List` for a run, which is no literal, and the `Display` of `Got` words each shape.
- CHANGE `mock/crates/renki-config/tests/layers_and_their_order.rs`: a test over the toy store that reads, for each shape an item can hold (a boolean, an integer, a list, and the text as the control), the `Got` that `Literal::got` answers from the store and requires the refusal of `Order::read` for an order holding that item to carry the same `Got`. It fails when an arm of the walk names another shape than the method answers, shown by changing one arm in a scratch copy of the crate.
- CHANGE `mock/crates/renki-manifest/src/sizing.rs`: the rustdoc of `Toml::nodes_for` says it is usable where a concrete constant is and no more; the rustdoc of `Toml::spelling_for` says, each in a clause, what it answers for a text that spells nothing (`Ok(0)`), for a refused text (`Unread::Refused` with its line) and for a node shelf that falls short (`Unread::Short` on the index); `Toml::parsed` and `Toml::spelling_of` move here from `toml.rs`, unchanged in body and still `pub(crate)`.
- CHANGE `mock/crates/renki-manifest/src/toml.rs`: loses `parsed` and `spelling_of`; `each_escaped`, `each_key`, `dotted_len` and `Seg` become `pub(crate)`; the imports that only `parsed` used go; the file ends no longer than the 514 lines of the trunk.
- CHANGE `mock/crates/renki-manifest/tests/the_shelves_a_text_needs.rs`, each with its failing case:
  - The first test stops comparing `Toml::nodes_for` with the parser's own number. It pins what a caller relies on: `Toml::nodes_for` is usable as the length of an array of a concrete constant, never falls as the text grows, and covers the nodes a read of each text uses.
  - The empty text: `Toml::nodes_for(0)` nodes read `""` and `Toml::spelling_for("", ..)` answers 0.
  - A sweep of dense texts (a long array, a long array of empty arrays, many table headers, many array-of-tables headers, many dotted keys, long deep keys, long keys with escapes), each read with exactly `Toml::nodes_for` of its length in nodes and the spelling `Toml::spelling_for` answers, the read succeeding and answering a key; the controls are a node shelf of one, refused on the index, and a spelling shelf of one byte fewer, refused on the spelling shelf with the number the answer gave.
- No dependency, feature or version moves.

## Public items added

- None. No public item is removed or changed in meaning.
