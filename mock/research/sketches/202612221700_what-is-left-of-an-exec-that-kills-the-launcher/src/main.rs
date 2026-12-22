//! What a launcher can leave behind of an `exec` that kills it, beside one that starts its engine.
//!
//! The program is the harness, the launcher and the engine, told apart by its first argument. The
//! launcher writes a mark and calls `Command::exec`; the harness reads what is left of it.

use std::fs::{self, File};
use std::io::Read;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MARK: &str = "SKETCH_MARK";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("engine") => {
            // an engine that says it has started: the first thing its `main` does
            if args.get(2).map(String::as_str) == Some("says-so") {
                let _ = fs::remove_file(std::env::var_os(MARK).expect("a mark is named"));
            }
        },
        Some("launcher") => {
            fs::write(std::env::var_os(MARK).expect("a mark is named"), "tried").expect("marked");
            let e = Command::new(&args[2]).args(&args[3 ..]).exec();
            println!("exec returned: errno={}", e.raw_os_error().unwrap_or(0));
            std::process::exit(99);
        },
        _ => harness(),
    }
}

/// `n` bytes of `b` from `i`, lowest first, as a number.
fn number(b: &[u8], i: usize, n: usize) -> usize {
    b[i .. i + n]
        .iter()
        .rev()
        .fold(0, |v, x| v << 8 | usize::from(*x))
}

fn harness() {
    let own = std::env::current_exe().expect("its own path");
    let dir = std::env::temp_dir().join(format!("sketch-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("made");
    let file = |name: &str, bytes: &[u8]| -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, bytes).expect("written");
        fs::set_permissions(&path, fs::metadata(&own).expect("read").permissions()).expect("set");
        path
    };
    // a library the C compiler makes, whose header is a program's to the look: ET_DYN
    let library = dir.join("library");
    let made = Command::new("cc")
        .args(["-shared", "-nostdlib", "-x", "c", "/dev/null", "-o"])
        .arg(&library)
        .status()
        .expect("cc runs");
    assert!(made.success());
    // this program with every segment to load moved to an address nothing is mapped at
    let mut bytes = fs::read(&own).expect("read");
    let (table, size, count) = (
        number(&bytes, 32, 8),
        number(&bytes, 54, 2),
        number(&bytes, 56, 2),
    );
    for i in 0 .. count {
        let entry = table + i * size;
        if number(&bytes, entry, 4) == 1 {
            bytes[entry + 16 .. entry + 24]
                .copy_from_slice(&0xFFFF_8000_0000_0000_u64.to_le_bytes());
        }
    }
    let broken = file("broken", &bytes);
    let missing = file("missing-interpreter", b"#!/no/such/interpreter\n");

    let says_so = &["engine", "says-so"][..];
    for (name, engine, args) in [
        ("starts, says nothing", &own, &["engine"][..]),
        ("starts, says so", &own, says_so),
        ("library, would say so", &library, says_so),
        ("broken segments, would say so", &broken, says_so),
        ("control: comes back", &missing, &[]),
    ] {
        tried(name, &own, engine, args, &dir);
    }
    fs::remove_dir_all(&dir).expect("removed");
}

fn tried(name: &str, own: &Path, engine: &Path, args: &[&str], dir: &Path) {
    let mark = dir.join("mark");
    let mut child = Command::new(own)
        .arg("launcher")
        .arg(engine)
        .args(args)
        .env(MARK, &mark)
        .stdout(Stdio::piped())
        .stderr(File::create(dir.join("stderr")).expect("made"))
        .spawn()
        .expect("started");
    let mut said = String::new();
    child
        .stdout
        .take()
        .expect("piped")
        .read_to_string(&mut said)
        .expect("read");
    let status = child.wait().expect("waited");
    println!(
        "{name}: exit {:?} signal {:?}, mark {}, said {:?}",
        status.code(),
        status.signal(),
        if mark.exists() { "left" } else { "gone" },
        said.trim()
    );
    let _ = fs::remove_file(&mark);
}
