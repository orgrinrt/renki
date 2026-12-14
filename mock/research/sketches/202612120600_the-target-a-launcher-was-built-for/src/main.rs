// Two questions in one binary.
//
// With no argument: print the triple the build script handed in, beside what `std::env::consts`
// says, so the two can be compared on one machine.
//
// With `--grammar`: read one name per line on standard input and print every name the grammar
// refuses, then a count. The grammar is the one a row's key would be checked by: two to four
// segments joined by `-`, each segment non-empty and made of `a-z`, `0-9`, `_` and `.`.

const TARGET: &str = env!("SKETCH_TARGET");

fn fits(name: &str) -> bool {
    let segments: Vec<&str> = name.split('-').collect();
    (2 ..= 4).contains(&segments.len())
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
        })
}

fn main() {
    let grammar = std::env::args().nth(1).is_some_and(|a| a == "--grammar");
    if !grammar {
        println!("target={TARGET}");
        println!("arch={}", std::env::consts::ARCH);
        println!("os={}", std::env::consts::OS);
        println!("family={}", std::env::consts::FAMILY);
        println!("fits={}", fits(TARGET));
        return;
    }
    let mut read = 0;
    let mut refused = 0;
    for line in std::io::stdin().lines() {
        let line = line.expect("standard input is text");
        let name = line.trim();
        if name.is_empty() {
            continue;
        }
        read += 1;
        if !fits(name) {
            refused += 1;
            println!("refused {name}");
        }
    }
    println!("read={read} refused={refused}");
}
