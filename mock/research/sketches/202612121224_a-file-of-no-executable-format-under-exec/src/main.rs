// Whether a file this machine cannot run comes back from `Command::exec` as `ENOEXEC`, and whether
// a look at its leading bytes, against the launcher's own executable, tells it apart before it is
// run.
//
// `probe <dir>` writes the cases into `<dir>`, an empty directory, and runs each as a child that
// is this binary in `exec` mode, which calls `Command::exec` on the case's path the way the
// launcher starts an engine. For each case it prints whether the `exec` came back with an error,
// what the child printed and how it ended, and what the look at the leading bytes says.
//
// `exec <path>` replaces this process with `<path>`; where the `exec` comes back, it prints the
// error's number and words and exits 99.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("exec") => {
            let err = Command::new(&args[2]).exec();
            println!(
                "exec returned: errno={} ({err})",
                err.raw_os_error().unwrap_or(-1)
            );
            ExitCode::from(99)
        },
        Some("hello") => {
            println!("the copy of this binary ran");
            ExitCode::SUCCESS
        },
        Some("probe") => probe(Path::new(&args[2])),
        _ => {
            eprintln!("usage: probe <empty dir> | exec <path>");
            ExitCode::from(2)
        },
    }
}

/// The leading bytes of a file, up to 64.
fn head(path: &Path) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Ok(f) = fs::File::open(path) {
        let _ = f.take(64).read_to_end(&mut buf);
    }
    buf
}

/// What the look at the leading bytes says of `file`, against `own`, the leading bytes of the
/// executable running this look: a script, or the same format, word size, byte order and machine.
fn look(file: &[u8], own: &[u8]) -> String {
    if file.starts_with(b"#!") {
        return "taken: a script".into();
    }
    if own.starts_with(b"\x7fELF") && own.len() >= 20 {
        if file.len() < 20 || !file.starts_with(b"\x7fELF") {
            return "refused: not ELF, which the launcher's own executable is".into();
        }
        // EI_CLASS (word size) and EI_DATA (byte order) at 4 and 5, e_machine at 18 and 19, in
        // the byte order both share once EI_DATA agrees.
        if file[4] != own[4] || file[5] != own[5] {
            return "refused: ELF of another word size or byte order".into();
        }
        if file[18 .. 20] != own[18 .. 20] {
            return format!(
                "refused: ELF for machine {:02x}{:02x}, where this one is {:02x}{:02x}",
                file[19], file[18], own[19], own[18]
            );
        }
        return "taken: ELF of the launcher's word size, byte order and machine".into();
    }
    "no look: the launcher's own executable is of a format this sketch does not read".into()
}

fn write_case(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    let mut f = fs::File::create(&path).expect("create a case");
    f.write_all(bytes).expect("write a case");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("make it executable");
    path
}

fn probe(dir: &Path) -> ExitCode {
    let me = std::env::current_exe().expect("this binary's path");
    let own = fs::read(&me).expect("this binary's bytes");
    let own_head = &own[.. 64.min(own.len())];

    // This binary's ELF header with its machine changed, and zeros after it: the kernel refuses
    // it on the header alone, and a shell that reads it as a script meets no command in it.
    // aarch64 is 0xb7, written in the file's own byte order, little-endian on this machine.
    let mut other_machine = own_head.to_vec();
    other_machine[18] = 0xB7;
    other_machine[19] = 0x00;
    other_machine.resize(4096, 0);

    // A zero byte and then bytes of no character a shell gives a meaning to.
    let no_format: Vec<u8> = std::iter::once(0u8)
        .chain((0x80u8 ..= 0xFF).cycle().take(4095))
        .collect();

    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("text-with-no-shebang", b"echo ran-by-the-shell\n".to_vec()),
        ("empty", Vec::new()),
        ("bytes-of-no-format", no_format),
        ("elf-for-another-machine", other_machine),
        (
            "script-naming-a-missing-interpreter",
            b"#!/nonexistent/interpreter\n".to_vec(),
        ),
        ("a-copy-of-this-binary", own.clone()),
    ];
    for (name, bytes) in cases {
        let path = write_case(dir, name, &bytes);
        let mut child = Command::new(&me);
        if name == "a-copy-of-this-binary" {
            // The copy is run directly, with an argument this binary answers.
            child = Command::new(&path);
            child.arg("hello");
        } else {
            child.arg("exec").arg(&path);
        }
        // Inside the case directory, with no command on the path, so a shell that reads a case
        // as a script runs nothing but its own builtins and writes nowhere else.
        child.current_dir(dir).env("PATH", "");
        let out = child.output().expect("run the case");
        println!("case {name}");
        println!("  look: {}", look(&head(&path), own_head));
        println!("  status: {}", out.status);
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            println!("  stdout: {line}");
        }
        for line in String::from_utf8_lossy(&out.stderr).lines() {
            println!("  stderr: {line}");
        }
    }
    ExitCode::SUCCESS
}
