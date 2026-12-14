// The triple this compilation is for, handed to the crate's own code. Cargo sets `TARGET` for a
// build script alone; the crate it belongs to sees it only where the script passes it on.
fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for every build script");
    println!("cargo:rustc-env=SKETCH_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
