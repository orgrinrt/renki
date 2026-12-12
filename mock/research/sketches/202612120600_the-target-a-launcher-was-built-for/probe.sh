#!/bin/sh
# Run from this directory. Writes each answer to a text file beside this script.
#   host.txt        the binary's own answer on this machine, and rustc's host line
#   grammar.txt     every name rustc can target, through the grammar
#   negative.txt    names the grammar must refuse, through the same reader
#   wasm.txt        the triple a build for another target embeds, read from its bytes
#   config-any.txt  whether renki-config checks for targets that are not unix
set -eu
target_dir="${CARGO_TARGET_DIR:-target}"

cargo run --quiet > host.txt
rustc -vV | grep '^host:' >> host.txt

rustc --print target-list | cargo run --quiet -- --grammar > grammar.txt

printf '%s\n' \
    'X86_64-unknown-linux-gnu' \
    'x86_64' \
    'a-b-c-d-e' \
    'x86_64--linux' \
    'x86_64-unknown-linux gnu' \
    | cargo run --quiet -- --grammar > negative.txt

cargo build --quiet --target wasm32-unknown-unknown
if grep -a -o 'wasm32-unknown-unknown' \
    "$target_dir/wasm32-unknown-unknown/debug/the-target-a-launcher-was-built-for.wasm" \
    | head -1 > wasm.txt; then :; else echo 'not found in the bytes' > wasm.txt; fi

: > config-any.txt
for t in wasm32-unknown-unknown thumbv7em-none-eabihf; do
    if cargo check --quiet --manifest-path ../../../crates/renki-config/Cargo.toml --target "$t" \
        > /dev/null 2> "config-$t.err"; then
        echo "$t checks" >> config-any.txt
    else
        echo "$t fails, see config-$t.err" >> config-any.txt
    fi
done
