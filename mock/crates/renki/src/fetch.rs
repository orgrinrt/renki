//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Reading the file an address names, counted and digested as it is read.
//!
//! An https address is read with `curl`, as git is asked with `git` and an
//! engine is built with `cargo`, and no client is linked. A `file:` address is
//! read from the file by the same loop, with no `curl`. Each chunk of at most
//! 64 KiB is counted against the limit, refused where the count passes it,
//! digested, and written to the sink, in that order, so no byte past the limit
//! is digested or written. At the deadline from the start the child is ended
//! and the read refused, whatever `curl` is doing.
//!
//! The sink is the caller's and so is what becomes of it: a read that is
//! refused leaves in it whatever came before the refusal, and the caller
//! discards it.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use renki_config::{Address, Sha256};

use crate::ask::Scratch;
use crate::digest::EngineDigest;

/// The most a chunk holds.
const CHUNK: usize = 64 * 1024;

/// What a refusal says of `curl`'s own words, at most, in bytes read.
const WORDS: u64 = 4096;

/// How often a read that has nothing new looks at the child and the clock.
const LOOK: Duration = Duration::from_millis(5);

/// The file `address` names, read through `curl`, written to `sink`, and its
/// digest, or why it could not be read.
pub(crate) fn fetch(
    address: Address<'_>,
    sink: &mut impl Write,
    limit: u64,
    deadline: Duration,
) -> Result<Sha256, String> {
    fetch_through(Command::new("curl"), address, sink, limit, deadline)
}

/// [`fetch`] with the command that runs `curl` handed in, which is where its
/// environment is set for the child alone.
pub(crate) fn fetch_through(
    curl: Command,
    address: Address<'_>,
    sink: &mut impl Write,
    limit: u64,
    deadline: Duration,
) -> Result<Sha256, String> {
    let started = Instant::now();
    let mut take = Take::new(limit, sink);
    if address.is_local() {
        read_file(Path::new(address.path()), &mut take, started, deadline)?;
    } else {
        read_curl(curl, address, &mut take, started, deadline)?;
    }
    Ok(take.finish())
}

/// What happens to each chunk, in the one order.
struct Take<'w, W: Write> {
    count:  u64,
    limit:  u64,
    digest: EngineDigest,
    sink:   &'w mut W,
}

impl<'w, W: Write> Take<'w, W> {
    fn new(limit: u64, sink: &'w mut W) -> Self {
        Self {
            count: 0,
            limit,
            digest: EngineDigest::new(),
            sink,
        }
    }

    /// Count the chunk, refuse where the count passes the limit, digest it,
    /// write it. A refused chunk is not digested and not written.
    fn take(&mut self, chunk: &[u8]) -> Result<(), String> {
        let count = self
            .count
            .checked_add(chunk.len() as u64)
            .filter(|count| *count <= self.limit)
            .ok_or_else(|| format!("it is larger than the limit of {} bytes", self.limit))?;
        self.count = count;
        self.digest.update(chunk);
        self.sink
            .write_all(chunk)
            .map_err(|e| format!("it could not be written: {e}"))
    }

    fn finish(self) -> Sha256 {
        self.digest.finish()
    }
}

/// Why a read past `deadline` is refused.
fn past(deadline: Duration) -> String {
    format!("it was not read within {deadline:?}")
}

/// The next chunk of `from`, at most `CHUNK` bytes, and `0` where it holds no
/// more for now.
fn next(from: &mut File, chunk: &mut [u8], what: &str) -> Result<usize, String> {
    loop {
        match from.read(chunk) {
            Err(e) if e.kind() == ErrorKind::Interrupted => {},
            Err(e) => return Err(format!("{what} could not be read: {e}")),
            Ok(n) => return Ok(n),
        }
    }
}

/// A local file, opened only where it is a regular file, and read in chunks.
///
/// The kind is asked of the path before the open, since opening a named pipe
/// waits for a writer, and again of the open file, so a path swapped for
/// something else in between is not read.
fn read_file(
    path: &Path,
    take: &mut Take<'_, impl Write>,
    started: Instant,
    deadline: Duration,
) -> Result<(), String> {
    let what = path.display().to_string();
    let regular = |meta: std::io::Result<std::fs::Metadata>| meta.map(|m| m.is_file());
    match regular(std::fs::metadata(path)) {
        Ok(true) => {},
        Ok(false) => return Err(format!("{what} is not a regular file")),
        Err(e) => return Err(format!("{what} could not be read: {e}")),
    }
    let mut file = File::open(path).map_err(|e| format!("{what} could not be opened: {e}"))?;
    match regular(file.metadata()) {
        Ok(true) => {},
        Ok(false) => return Err(format!("{what} is not a regular file")),
        Err(e) => return Err(format!("{what} could not be read: {e}")),
    }
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        if started.elapsed() >= deadline {
            return Err(past(deadline));
        }
        match next(&mut file, &mut chunk, &what)? {
            0 => return Ok(()),
            n => take.take(&chunk[.. n])?,
        }
    }
}

/// The seconds `--max-time` is given: the deadline rounded up, so `curl`
/// never ends the read before the deadline does.
fn whole_seconds(deadline: Duration) -> u64 {
    deadline.as_secs() + u64::from(deadline.subsec_nanos() > 0)
}

/// An https address, read through `curl`.
///
/// `-q` reads no `.curlrc`, no `--netrc` and no user are passed, and an
/// `Address` holds no user information, so no credential is sent. A redirect
/// is followed only to https, and a read that stalls ends.
///
/// `curl`'s standard output is a scratch file the launcher reads as it grows,
/// in chunks, and its standard error another, read into the line. The
/// launcher owns no thread and no pipe a child that stops writing could hold
/// it on, so the deadline is kept whatever the child is doing. A child that
/// writes faster than a look is taken can pass the limit by what it writes in
/// that time, and none of that is digested or written.
fn read_curl(
    mut curl: Command,
    address: Address<'_>,
    take: &mut Take<'_, impl Write>,
    started: Instant,
    deadline: Duration,
) -> Result<(), String> {
    let body = Scratch::new("curl")?;
    let words = Scratch::new("curl")?;
    let mut growing = body.reader("curl")?;
    let mut child = curl
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "5",
            "--speed-limit",
            "1024",
            "--speed-time",
            "30",
            "--max-time",
        ])
        .arg(whole_seconds(deadline).to_string())
        .args(["--output", "-", "--"])
        .arg(address.as_str())
        .stdin(Stdio::null())
        .stdout(body.for_child("curl")?)
        .stderr(words.for_child("curl")?)
        .spawn()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                "curl is not on the path".to_string()
            } else {
                format!("curl could not be run: {e}")
            }
        })?;
    let status = match follow(&mut child, &mut growing, take, started, deadline) {
        Ok(status) => status,
        Err(why) => {
            // Ended whatever it is doing.
            let _ = child.kill();
            let _ = child.wait();
            return Err(why);
        },
    };
    if status.success() {
        return Ok(());
    }
    let mut said = Vec::new();
    if let Ok(file) = words.reader("curl") {
        let _ = file.take(WORDS).read_to_end(&mut said);
    }
    let said: String = String::from_utf8_lossy(&said)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Err(if said.is_empty() {
        format!("curl failed ({status})")
    } else {
        format!("curl failed ({status}): {said}")
    })
}

/// Hand the chunks of what `child` writes to `take` as they come, until it has
/// exited and what it wrote is read, or the deadline, a refusal of `take` or a
/// failed read ends it.
fn follow(
    child: &mut Child,
    growing: &mut File,
    take: &mut Take<'_, impl Write>,
    started: Instant,
    deadline: Duration,
) -> Result<ExitStatus, String> {
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        if started.elapsed() >= deadline {
            return Err(past(deadline));
        }
        match next(growing, &mut chunk, "curl's output")? {
            0 => {},
            n => {
                take.take(&chunk[.. n])?;
                continue;
            },
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                // What it wrote between the last read and its exit.
                loop {
                    match next(growing, &mut chunk, "curl's output")? {
                        0 => return Ok(status),
                        n => take.take(&chunk[.. n])?,
                    }
                }
            },
            Ok(None) => std::thread::sleep(LOOK),
            Err(e) => return Err(format!("curl could not be waited for: {e}")),
        }
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
