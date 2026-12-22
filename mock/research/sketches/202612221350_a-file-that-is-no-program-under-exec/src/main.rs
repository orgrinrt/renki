//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// Whether an ELF file for this machine that is no program comes back from `Command::exec`.
//
// This binary's own header is written with its `e_type` changed, one file a type, and each is
// started the way the launcher starts an engine, in a child that prints the error where the `exec`
// came back. A line `exec returned` is the call coming back; anything else is what replaced it.
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("exec") {
        let err = Command::new(&args[2]).exec();
        println!("exec returned: errno={}", err.raw_os_error().unwrap_or(-1));
        std::process::exit(99);
    }
    let me = std::env::current_exe().expect("this binary's path");
    let own = fs::read(&me).expect("this binary's bytes");
    let dir = std::env::temp_dir().join(format!("no-program-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("a scratch directory");
    println!("own e_type: {:02x}{:02x}", own[17], own[16]);
    for (name, kind) in [("none", 0u8), ("relocatable", 1), ("core", 4)] {
        let mut bytes = own[.. 64].to_vec();
        bytes[16] = kind;
        bytes.resize(4096, 0);
        case(&me, &dir, name, &bytes);
    }
    case(
        &me,
        &dir,
        "missing-interpreter",
        b"#!/nonexistent/interpreter\n",
    );
    fs::remove_dir_all(&dir).expect("the scratch directory removed");
}

fn case(me: &Path, dir: &Path, name: &str, bytes: &[u8]) {
    let path = dir.join(name);
    fs::write(&path, bytes).expect("write a case");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("make it executable");
    let out = Command::new(me)
        .arg("exec")
        .arg(&path)
        .current_dir(dir)
        .output()
        .expect("run the child");
    println!(
        "{name}: exit {:?}\n  stdout: {}\n  stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim(),
        String::from_utf8_lossy(&out.stderr)
            .trim()
            .replace(&dir.display().to_string(), "<dir>")
    );
}
