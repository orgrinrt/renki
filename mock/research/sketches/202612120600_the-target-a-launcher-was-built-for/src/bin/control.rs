// The control for the search of a built file's bytes: the same package, the same build script,
// the same target, and no read of `SKETCH_TARGET`. Where the triple is found in this binary too,
// finding it in the other one shows nothing about the build script.
fn main() {
    println!("arch={}", std::env::consts::ARCH);
}
