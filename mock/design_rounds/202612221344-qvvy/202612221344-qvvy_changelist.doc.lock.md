# doc changelist

Descends from `202612221344-qvvy_topic.a-commit-that-travels-as-one.md`, `202612221344-qvvy_topic.the-words-git-answers-in.md`, `202612221344-qvvy_topic.what-an-apple-execve-answers.md` and `202612221344-qvvy_topic.which-file-a-refused-key-is-in.md`. The sketch under them is `mock/research/sketches/202612221350_a-file-that-is-no-program-under-exec`.

## Comparison to deprecated changelist

This changelist answers the deprecated ones of the round, `202612221344-qvvy_changelist.doc.deprecated.md` and `202612221344-qvvy_changelist.doc.deprecated.2.md`. The second differs from the first in the corrections below, and this one from the second where a correction is called its own.

### Comparison to deprecated changelist

`202612221344-qvvy_changelist.doc.deprecated.3.md` is `202612221344-qvvy_changelist.doc.deprecated.4.md` without this heading, and the fourth is this one but for what a step of `misplaced_keys` holds, the key held among it.

### CHANGE: the design of `renki-config`, "Pins and the row of a built file", FROM a commit borrowing its text TO a commit as a value

Kept as it was: `Commit` is a value beside `Sha256`, and `Commit::as_str` lends its digits.

### CHANGE: the design of `renki-config`, "Scopes, as types", FROM a person's setting refused by its own key TO that key and every key under it

Corrected: the setting a key is of is the nearest one declared at or above it, so a setting declared under a person's is itself. `misplaced_keys` answers the setting's key as before, and beside it the key held, by which a reader passes over a key of its own.

### CHANGE: the design of `renki`, "Configuration", FROM a refused key named by a file name both files share TO each refusal naming the one file the key is in

Corrected in the order: a person's setting in the repository's files is refused before any key there is refused as unknown, so a table written at it reads the same whoever else reads the file. Its own: a key the launcher reads apart from the settings is the launcher's under a person's setting too, and is not refused. The three lines are as they were.

### CHANGE: the design of `renki`, "A pin resolves to one commit", FROM a resolution holding text TO a resolution holding a `Revision`

Added to: a branch's last resolution and the record of a daily ask are read back as a `Commit`, and one that holds none where one belongs is none. Its own: of the record that is said of the newer head alone, the locked commit in it being compared with the lock's; and what is said of every other call is said of git's. `Revision`, `Revision::commit`, `Revision::as_str` and the locale of the one fetch whose words are matched, `LC_ALL` set to `C`, are as they were.

### CHANGE: the design of `renki`, "The lock", FROM a `Locked` of public text fields TO one of private fields read through accessors, each checked by what it repeats or by its kind

Corrected: a `Version` is read for a range alone, an exact version's being the pin's own text, which `BadLock::Written` holds it to, so the launcher writes no lock it then refuses with `BadLock::Version`. `Locked::parse`, `Locked::reference`, `Locked::url`, `Locked::commit`, `Locked::tag` and `Locked::version` are as they were, and `BadLock::Rev` is gone as before.

### CHANGE: the design of `renki`, "An engine read as a built file", FROM a look at the format, and at the machine on ELF, TO a look at the kind of file as well

Corrected: a thin Mach-O program the kernel begins to load and cannot has the launcher killed and does not come back; `ESHLIBVERS` is not among the errors that evict, which are `EBADEXEC`, `EBADARCH` and `EBADMACHO`; its own, `EBADEXEC` is named on the kernel's list of answers with no path to it read, and an ELF library is among what the look does not show; two entries of one cpu type and subtype are refused; and on ELF the kind, and a machine the kernel does not run, are alone said to fail with `ENOEXEC`. The kinds taken, `ET_EXEC`, `ET_DYN` and `MH_EXECUTE`, the five magics and the new reason are as they were.

### CHANGE: the generated `docs/` FROM the designs before TO after

Kept as it was.

### Left as it is, read and current

Kept as it was. The sentence on a key of the built table that spells an escape is neither read nor written, and `BadBuilt` changes in no field.

### Claims the source changelist will carry

Kept, with `misplaced_keys` answering the nearest setting and `BadLock::Version` a range's alone. `Built::rev`, `Copy`, `Revision`, `Locked`, `BadLock::Written` and the development dependency `trybuild` are as they were.

## CHANGE: the design of `renki-config`, "Pins and the row of a built file", FROM a commit borrowing its text TO a commit as a value
File: `mock/crates/renki-config/DESIGN.md.tmpl`
Verification: the sentence on the parsers says that `Commit` and `Sha256` are values and the other kinds borrow their text. The bullet on `Commit` says it keeps its digits as written and borrows nothing, that a commit read once travels as a `Commit`, and that `Commit::as_str` lends the digits.

## CHANGE: the design of `renki-config`, "Scopes, as types", FROM a person's setting refused by its own key TO that key and every key under it
File: `mock/crates/renki-config/DESIGN.md.tmpl`
Verification: the paragraph says that a key under a person's setting is that setting in a shape its kind does not take and is refused as the setting is; that the setting a key is of is the nearest declared one at or above it; that `misplaced_keys` answers the setting's key, the key held and the layer; and that a key above a person's setting is not refused by this check.

## CHANGE: the design of `renki`, "Configuration", FROM a refused key named by a file name both files share TO each refusal naming the one file the key is in
File: `mock/crates/renki/DESIGN.md.tmpl`
Verification: a paragraph after the one on the check says the person's file is named by its whole path, that of the layer holding the key, and the repository's as the repository's with the layer's file name; that a person's setting written as a table is refused by the setting's key, before any key is refused as unknown, and that a key the launcher reads apart from the settings is not; what is not taken, a key above a setting and a misspelt one; and that `config set` names the file it would write. Three lines in a block give the words.

## CHANGE: the design of `renki`, "A pin resolves to one commit", FROM a resolution holding text TO a resolution holding a `Revision`
File: `mock/crates/renki/DESIGN.md.tmpl`
Verification: a paragraph names `Revision`, what it is made from, `Revision::commit` and `Revision::as_str`; says a remote's answer is text until it is read and a `Revision` after; that an engine kept from before a lock has none; and that a kept resolution that is no full commit, or a record of an ask whose newer head is none, is none. The paragraph on the ask for a lost commit says the fetch runs with `LC_ALL` set to `C`, why, that it is the one call whose words are matched, and what a server's own language does.

## CHANGE: the design of `renki`, "The lock", FROM a `Locked` of public text fields TO one of private fields read through accessors, each checked by what it repeats or by its kind
File: `mock/crates/renki/DESIGN.md.tmpl`
Verification: the paragraph names the accessors `Locked::reference`, `Locked::url`, `Locked::commit`, `Locked::tag` and `Locked::version`, says a `Locked` is made by `Locked::parse` or the launcher alone, and gives the three fields that repeat a pin, a range's version read as a `Version`, and what is not checked and why. The block of refusals has `BadLock::Written` in place of `BadLock::Rev`, with a line for each of the three fields, the rev's unchanged, and `BadLock::Version`.

## CHANGE: the design of `renki`, "An engine read as a built file", FROM a look at the format, and at the machine on ELF, TO a look at the kind of file as well
File: `mock/crates/renki/DESIGN.md.tmpl`
Verification: the bullets take an ELF file whose `e_type` is `ET_EXEC` or `ET_DYN` and a thin Mach-O file whose `filetype` is `MH_EXECUTE`, each in its own byte order, and name five Mach-O magics, `ca fe ba bf` not among them. The paragraph on Mach-O says what an apple `execve` answers each file with, and which file has the launcher killed, that it is read from the kernel's published source and the manual and run nowhere here, and what the 20 bytes do not show. The errors that evict on apple targets are `EBADEXEC`, `EBADARCH` and `EBADMACHO`. The reasons of a file that cannot be run gain `it is a library, an object file or a core dump and no program`.

## CHANGE: the generated `docs/` FROM the designs before TO after
Files: `docs/RENKI.md` and `docs/CONFIG.md`, and `docs/STRUCTURE.md` where it carries either
Verification: regenerated by `cargo mock`, never edited by hand.

## Left as it is, read and current

- The sentence of `renki-config`'s design on a key of the built table that spells an escape, and the one on a predicate's name that does. No line of this round reads or writes either, and a `Commit` by value changes no field of `BadBuilt`.
- `mock/crates/renki/README.md`: it says a file that is not an executable for this target is thrown away, and that the person's file is checked for keys that are no setting. Both stay so.
- The designs of `renki-manifest`, `renki-manifest-serde` and `renki-dirs`.

## Claims the source changelist will carry

- `renki_config::Commit` has no lifetime and is `Copy`; `Built::rev` answers it.
- `renki` gains the public type `Revision` and the accessors of `Locked`, and `Locked` has no public field. `BadLock::Rev` is gone, `BadLock::Written` and `BadLock::Version` are new.
- `misplaced_keys` walks the settings misplaced, by the setting's key.
- The one fetch whose words are matched sets `LC_ALL`.
- The look refuses a file of a kind that is no program, and `ca fe ba bf`.
- No version, manifest version or release moves. `renki` gains the development dependency `trybuild`, which `renki-dirs` has.
