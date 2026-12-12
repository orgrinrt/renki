use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use notko::Outcome;
use renki_config::Address;

use super::*;

const URL: &str = "https://example.test/engine";
const LONG: Duration = Duration::from_secs(900);

fn address(text: &str) -> Address<'_> {
    match Address::parse(text) {
        Outcome::Ok(address) => address,
        Outcome::Err(why) => panic!("{text}: {why}"),
    }
}

/// The digest of `text`, spelled as a row spells it.
fn digest_of(text: &[u8]) -> String {
    let mut digest = EngineDigest::new();
    digest.update(text);
    digest.finish().to_string()
}

/// A command for `curl` whose `PATH`, and the `PATH` of nothing else, has a
/// `curl` of `body` first. The test process's own environment is not touched,
/// so no other test can reach the stand-in.
fn curl_standing_in(dir: &Path, body: &str) -> Command {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let curl = bin.join("curl");
    std::fs::write(&curl, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut path = OsString::from(&bin);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    let mut command = Command::new("curl");
    command.env("PATH", path);
    command
}

/// A command for `curl` on a `PATH` that holds nothing.
fn curl_nowhere(dir: &Path) -> Command {
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut command = Command::new("curl");
    command.env("PATH", &empty);
    command
}

/// The fetch of `URL` through `curl`, with what it wrote and how long it took.
fn fetched(
    curl: Command,
    limit: u64,
    deadline: Duration,
) -> (Result<Sha256, String>, Vec<u8>, Duration) {
    let started = Instant::now();
    let mut sink = Vec::new();
    let out = fetch_through(curl, address(URL), &mut sink, limit, deadline);
    (out, sink, started.elapsed())
}

fn err_of(out: Result<Sha256, String>) -> String {
    match out {
        Ok(digest) => panic!("expected a refusal, got {digest}"),
        Err(why) => why,
    }
}

// Fails if the bytes the child serves are not digested and written whole, in
// order.
#[test]
fn what_curl_serves_is_digested_and_written() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "printf abc");
    let (out, sink, _) = fetched(curl, 1024, LONG);
    assert_eq!(out.unwrap().to_string(), digest_of(b"abc"));
    assert_eq!(sink, b"abc");
}

// Fails if any flag of the call is dropped, added or reordered: no `.curlrc`,
// no credential, https only for the first request and every redirect, a bound
// on redirects, on connecting, on a stall and on the whole, the body on
// standard output, and the url after `--` so it is never read as a flag.
#[test]
fn the_call_is_the_one_the_design_gives() {
    let dir = tempfile::tempdir().unwrap();
    let args = dir.path().join("args");
    let body = format!(
        "for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\nprintf ok",
        args.display()
    );
    let curl = curl_standing_in(dir.path(), &body);
    let (out, ..) = fetched(curl, 1024, Duration::from_secs(900));
    out.unwrap();
    let said = std::fs::read_to_string(&args).unwrap();
    let said: Vec<&str> = said.lines().collect();
    assert_eq!(said, [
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
        "900",
        "--output",
        "-",
        "--",
        URL,
    ]);
}

// Fails if the deadline is handed to `--max-time` rounded down: 1.2 seconds is
// given as 2, never as 1, so curl never ends the read earlier than the fetch.
#[test]
fn a_part_of_a_second_is_handed_to_curl_rounded_up() {
    let dir = tempfile::tempdir().unwrap();
    let args = dir.path().join("args");
    let body = format!(
        "for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'",
        args.display()
    );
    let curl = curl_standing_in(dir.path(), &body);
    let (out, ..) = fetched(curl, 1024, Duration::from_millis(1200));
    out.unwrap();
    let said = std::fs::read_to_string(&args).unwrap();
    let said: Vec<&str> = said.lines().collect();
    let at = said.iter().position(|a| *a == "--max-time").unwrap();
    assert_eq!(said[at + 1], "2");
}

// Fails if the child is handed the terminal's or the test's standard input:
// with it closed `cat` reads nothing, and with it inherited this would wait.
#[test]
fn the_child_reads_a_closed_standard_input() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "cat\nprintf done");
    let (out, sink, elapsed) = fetched(curl, 1024, LONG);
    out.unwrap();
    assert_eq!(sink, b"done");
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
}

// Fails if a machine with no `curl` is reported as anything but the fetch's
// refusal, or reads something from nowhere.
#[test]
fn no_curl_on_the_path_is_a_refusal_naming_curl() {
    let dir = tempfile::tempdir().unwrap();
    let (out, sink, _) = fetched(curl_nowhere(dir.path()), 1024, LONG);
    let why = err_of(out);
    assert!(why.contains("curl"), "{why}");
    assert!(why.contains("not on the path"), "{why}");
    assert!(sink.is_empty());
}

// Fails if a nonzero exit of curl is taken as a read file, or if curl's own
// words are not in the reason.
#[test]
fn a_refusal_from_the_server_carries_curls_words() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(
        dir.path(),
        "echo 'curl: (22) The requested URL returned error: 404' >&2\nexit 22",
    );
    let (out, ..) = fetched(curl, 1024, LONG);
    let why = err_of(out);
    assert!(
        why.contains("The requested URL returned error: 404"),
        "{why}"
    );
}

// Fails if a child that wrote some of the file and then failed is taken as
// having read it: a digest is only ever given for a read that ended well.
#[test]
fn a_child_failing_after_some_bytes_is_a_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(
        dir.path(),
        "printf partial\necho 'curl: (18) transfer closed' >&2\nexit 18",
    );
    let (out, ..) = fetched(curl, 1024, LONG);
    let why = err_of(out);
    assert!(why.contains("transfer closed"), "{why}");
}

// Fails if the call does not hold `--proto-redir =https`: the stand-in refuses
// a redirect to http as curl does exactly where that flag is given, and serves
// the http body where it is not.
#[test]
fn a_redirect_to_http_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(
        dir.path(),
        "case \" $* \" in\n*\" --proto-redir =https \"*)\n echo 'curl: (1) Protocol \"http\" disallowed' >&2\n exit 1;;\nesac\nprintf 'served over http'",
    );
    let (out, sink, _) = fetched(curl, 1024, LONG);
    let why = err_of(out);
    assert!(why.contains("disallowed"), "{why}");
    assert!(sink.is_empty());
}

// Fails if a file of exactly the limit is refused: the count passing the limit
// is a count above it.
#[test]
fn a_file_of_exactly_the_limit_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "head -c 40 /dev/zero");
    let (out, sink, _) = fetched(curl, 40, LONG);
    out.unwrap();
    assert_eq!(sink.len(), 40);
}

// Fails if a file over the limit is read, if no byte of it past the limit is
// held back from the file, or if the child is waited for instead of ended: the
// stand-in would sleep for eight seconds after the bytes, and the fetch must
// return long before.
#[test]
fn a_file_over_the_limit_is_refused_with_no_byte_past_it_written() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "head -c 100 /dev/zero\nexec sleep 8");
    let (out, sink, elapsed) = fetched(curl, 40, LONG);
    let why = err_of(out);
    assert!(why.contains("40 bytes"), "{why}");
    assert!(sink.len() <= 40, "{} bytes written", sink.len());
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

// Fails if a stall is waited out: the stand-in writes three bytes and then
// holds the line for eight seconds, and the deadline is a fifth of one.
#[test]
fn a_stall_past_the_deadline_ends_the_child_and_refuses() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "printf abc\nexec sleep 8");
    let (out, sink, elapsed) = fetched(curl, 1024, Duration::from_millis(200));
    let why = err_of(out);
    assert!(why.contains("200ms"), "{why}");
    assert_eq!(sink, b"abc");
    assert!(elapsed >= Duration::from_millis(200), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

// Fails if the deadline counts from the first byte and not from the start: a
// child that never writes anything is ended too.
#[test]
fn a_child_that_writes_nothing_is_ended_at_the_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "exec sleep 8");
    let (out, sink, elapsed) = fetched(curl, 1024, Duration::from_millis(200));
    err_of(out);
    assert!(sink.is_empty());
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

/// A sink that holds what it is given and counts the writes.
struct Counting {
    held:   Vec<u8>,
    writes: usize,
}

impl Write for Counting {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(bytes);
        self.writes += 1;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// Fails if a chunk that takes the count past the limit is digested or written
// before it is refused, or only part of it is: two chunks of thirty against a
// limit of forty give the first whole and nothing of the second.
#[test]
fn a_chunk_past_the_limit_is_neither_digested_nor_written() {
    let mut sink = Counting {
        held:   Vec::new(),
        writes: 0,
    };
    let mut take = Take::new(40, &mut sink);
    take.take(&[1; 30]).unwrap();
    let why = take.take(&[2; 30]).unwrap_err();
    assert!(why.contains("40 bytes"), "{why}");
    let digest = take.finish();
    assert_eq!(digest.to_string(), digest_of(&[1; 30]));
    assert_eq!(sink.held, [1; 30]);
    assert_eq!(sink.writes, 1);
}

// Fails if a sink that cannot be written is ignored: the digest would then be
// of bytes that were never kept.
#[test]
fn a_sink_that_cannot_be_written_is_a_refusal() {
    struct Full;
    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("no space left"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut full = Full;
    let mut take = Take::new(40, &mut full);
    let why = take.take(&[1; 4]).unwrap_err();
    assert!(why.contains("no space left"), "{why}");
}

fn file_address(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// The fetch of a `file:` address, with `curl` nowhere on the path of the
/// command it is given, so any call of it is a refusal that shows.
fn fetched_file(
    dir: &Path,
    path: &Path,
    limit: u64,
    deadline: Duration,
) -> (Result<Sha256, String>, Vec<u8>) {
    let text = file_address(path);
    let mut sink = Vec::new();
    let out = fetch_through(
        curl_nowhere(dir),
        address(&text),
        &mut sink,
        limit,
        deadline,
    );
    (out, sink)
}

// Fails if a `file:` address is read through `curl`, or its bytes are not
// digested and written as a fetched file's are.
#[test]
fn a_local_file_is_read_with_no_curl() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("engine");
    let bytes: Vec<u8> = (0 .. 200_000_u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&file, &bytes).unwrap();
    let (out, sink) = fetched_file(dir.path(), &file, 1 << 20, LONG);
    assert_eq!(out.unwrap().to_string(), digest_of(&bytes));
    assert_eq!(sink, bytes);
}

// Fails if a local file over the limit is read past it.
#[test]
fn a_local_file_over_the_limit_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("engine");
    std::fs::write(&file, [7_u8; 100]).unwrap();
    let (out, sink) = fetched_file(dir.path(), &file, 40, LONG);
    let why = err_of(out);
    assert!(why.contains("40 bytes"), "{why}");
    assert!(sink.len() <= 40);
}

// Fails if a directory is opened and read as a file.
#[test]
fn a_directory_is_no_regular_file() {
    let dir = tempfile::tempdir().unwrap();
    let (out, sink) = fetched_file(dir.path(), dir.path(), 1024, LONG);
    let why = err_of(out);
    assert!(why.contains("not a regular file"), "{why}");
    assert!(sink.is_empty());
}

// Fails if a named pipe is opened: an open of one with no writer waits for
// ever, so the refusal has to come before the open.
#[test]
fn a_named_pipe_is_no_regular_file() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success(), "mkfifo failed: {made}");
    let (out, sink) = fetched_file(dir.path(), &pipe, 1024, LONG);
    let why = err_of(out);
    assert!(why.contains("not a regular file"), "{why}");
    assert!(sink.is_empty());
}

// Fails if a path that is not there is read as an empty file.
#[test]
fn a_file_that_is_not_there_is_a_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nothing");
    let (out, sink) = fetched_file(dir.path(), &missing, 1024, LONG);
    err_of(out);
    assert!(sink.is_empty());
}

// Fails if the deadline binds only a child: a read of a file that has passed
// it is refused too, by the same loop.
#[test]
fn a_local_read_past_the_deadline_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("engine");
    std::fs::write(&file, [1_u8; 10]).unwrap();
    let (out, sink) = fetched_file(dir.path(), &file, 1024, Duration::ZERO);
    let why = err_of(out);
    assert!(why.contains("0ns"), "{why}");
    assert!(sink.is_empty());
}
