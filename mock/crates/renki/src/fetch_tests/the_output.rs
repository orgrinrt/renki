//! What the child's standard output is, and how far a child can get with it.

use std::path::Path;
use std::time::Duration;

use super::*;

/// A line that ends the stand-in with a refusal unless its standard output is one end of a
/// connected pair of unix sockets.
const OUTPUT_IS_A_SOCKET: &str =
    "if [ ! -S /dev/stdout ]; then echo 'standard output is no socket' >&2; exit 3; fi";

/// Every file of the temporary directory the launcher's scratch files are named in, of any name.
fn temporary_files() -> Vec<std::path::PathBuf> {
    std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .map(|entry| entry.path())
        .collect()
}

/// Whether any file of the temporary directory holds `marker`; a file gone or unreadable while it
/// is read holds nothing.
fn some_file_holds(marker: &str) -> bool {
    temporary_files().iter().any(|file| {
        std::fs::read(file)
            .map(|bytes| bytes.windows(marker.len()).any(|w| w == marker.as_bytes()))
            .unwrap_or(false)
    })
}

fn a_marker(tag: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("marker-{tag}-{nanos}-{}", std::process::id())
}

// Fails if the child's standard output is a scratch file or a pipe and not one end of a pair of
// unix sockets: the stand-in refuses with `standard output is no socket`.
#[test]
fn the_childs_output_is_one_end_of_a_pair_of_unix_sockets() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), &format!("{OUTPUT_IS_A_SOCKET}\nprintf served"));
    let (out, sink, _) = fetched(curl, 1024, LONG);
    assert_eq!(out.unwrap().to_string(), digest_of(b"served"));
    assert_eq!(sink, b"served");
}

// Fails if what the child writes is kept in a file of the temporary directory, of any name: the
// stand-in writes a marker, then searches every file there for it while the read is still going,
// and the test searches them again after it. A copy of each chunk `take` writes to a file named
// `kept-<pid>` there fails it, which a search of `renki-ask-*` alone passed.
#[test]
fn no_file_of_the_childs_output_is_in_the_temporary_directory() {
    let dir = tempfile::tempdir().unwrap();
    let marker = a_marker("output");
    let found = dir.path().join("found");
    let body = format!(
        "printf '{marker}'\nsleep 0.3\nfind '{tmp}' -maxdepth 1 -type f -exec grep -l '{marker}' {{}} + \
         > '{found}' 2>/dev/null\nexit 0",
        tmp = std::env::temp_dir().display(),
        found = found.display(),
    );
    let curl = curl_standing_in(dir.path(), &body);
    let (out, sink, _) = fetched(curl, 1024, LONG);
    out.unwrap();
    assert_eq!(sink, marker.as_bytes());
    let during = std::fs::read_to_string(&found).unwrap();
    assert_eq!(during, "", "the marker was in {during}");
    assert!(!some_file_holds(&marker));
}

// Fails if a child is let write past the limit to anything the launcher has not read: the stand-in
// writes sixteen megabytes and then a file, which it can reach only if something took the bytes,
// and the sink must hold exactly the limit.
#[test]
fn a_child_writing_past_the_limit_is_held_back_by_what_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let reached = dir.path().join("reached");
    let body = format!(
        "head -c 16777216 /dev/zero\necho written > '{}'",
        reached.display()
    );
    let curl = curl_standing_in(dir.path(), &body);
    let (out, sink, elapsed) = fetched(curl, 40, LONG);
    let why = err_of(out);
    assert!(why.contains("40 bytes"), "{why}");
    assert_eq!(sink, [0_u8; 40]);
    assert!(!Path::new(&reached).exists(), "the child wrote all of it");
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

// Fails if a refusal over the limit digests or keeps the byte after it: the sink holds the first
// forty bytes of the stand-in's hundred and the child is ended before its sleep is out.
#[test]
fn the_sink_holds_exactly_the_limit_of_a_larger_file() {
    let dir = tempfile::tempdir().unwrap();
    // One write of a hundred bytes, so a read that takes more than the limit holds takes the byte
    // past it with the rest.
    let body = format!(
        "printf '{}{}'\nexec sleep 8",
        "a".repeat(40),
        "b".repeat(60)
    );
    let curl = curl_standing_in(dir.path(), &body);
    let (out, sink, elapsed) = fetched(curl, 40, LONG);
    err_of(out);
    assert_eq!(sink, [b'a'; 40]);
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

// Fails if the end of the child's output is taken for its exit: the stand-in closes its standard
// output and holds the line for eight seconds, and the deadline is a fifth of one.
#[test]
fn a_child_that_closes_its_output_and_stalls_is_ended_at_the_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "printf abc\nexec 1>&-\nexec sleep 8");
    let (out, sink, elapsed) = fetched(curl, 1024, Duration::from_millis(200));
    let why = err_of(out);
    assert!(why.contains("200ms"), "{why}");
    assert_eq!(sink, b"abc");
    assert!(elapsed >= Duration::from_millis(200), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
}

// Fails if the read ends before the output does: four megabytes are far more than a socket holds,
// so the child is held at each full buffer and the read has to take every chunk to the last byte.
#[test]
fn a_large_file_is_read_to_its_last_byte() {
    let dir = tempfile::tempdir().unwrap();
    let curl = curl_standing_in(dir.path(), "head -c 4194304 /dev/zero | tr '\\0' 'z'");
    let (out, sink, _) = fetched(curl, 8 << 20, LONG);
    out.unwrap();
    assert_eq!(sink.len(), 4 << 20);
    assert!(sink.iter().all(|b| *b == b'z'));
}
