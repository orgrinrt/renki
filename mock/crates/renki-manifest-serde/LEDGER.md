# Ledger of tracked gaps

Each ignored test in this crate stands for a gap the design names and the code
does not close yet, and says which row here tracks it. A row is the id of the
ticket that carries the work, and the `catalogue-ignore` lint resolves every id
an ignore names against this file.

- #a_toml_name_holding_a_dot_is_unreachable_through_the_store_s Reach a name that holds a dot. A key is spelled dotted with its names unquoted, so `"a 1.0.0"` under `[v1]` is split at its dots and never found. The test is `a_table_whose_names_hold_dots_reads_as_a_map_of_its_keys` in `tests/reading_one_layer_built_by_hand.rs`.
