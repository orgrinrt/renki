# Changelog

## 0.0.5-rc.6 (2026-11-30)

### fix

- fix: forget fresh path units after a git install and run it again `6327f1a`
- fix: forget a build's path units at most once `1a3a013`
- fix: forget fresh path units after a failed install too `8005a07`

### docs

- docs: name the shipped version in the readme `ec3e2e5`
- docs: say the readme round changes no source `41216b0`
- docs: name the shipped version in the readme again `ae0d543`
- docs: file the topic on the readme naming the shipped version `a8a1eee`
- docs: pin the next candidate in the readme `9138e9e`
- docs: say the readme round changes no source `8140d56`
- docs: pin rc.6 in the readme ahead of its release `28e6060`
- docs: file the topic on the readme pinning the next candidate `b21abea`
- docs: say a build forgets its path units at most once `ba2b658`
- docs: file the topic on a build forgetting once `2f3171b`
- docs: forget fresh units after a failed install too `34400b4`
- docs: open a round for a failed install that took fresh units `e136808`

### chore

- chore: close design round 202611300859 `df9a433`
- chore: lock src changelist 202611300859 `917d753`
- chore: lock doc changelist 202611300859 `c4c92d5`
- chore: close design round 202611300833 `2c354c8`
- chore: lock src changelist 202611300833 `908684c`
- chore: lock doc changelist 202611300833 `fb738a0`
- chore: merge the 0.0.5-rc.5 release back into dev `20d0f3e`
- chore: close design round 202611300738 `f41d213`
- chore: lock src changelist 202611300742 `3edd034`
- chore: lock doc changelist 202611300738 `6a3a5c4`
- chore: close design round 202611300648 `4e21f05`
- chore: lock src changelist 202611300650 `a9c2c6a`
- chore: lock doc changelist 202611300648 `f2f8d50`

## 0.0.5-rc.5 (2026-11-29)

### feat

- feat: layer manifests in a declared order with a `no_std` reading `14fdce5`
- feat: layer manifests in a declared order with a `no_std` reading `09bdfdf`
- feat: give the writer's spelling of a key and a string `fd95eef`
- feat: read a manifest into a type through serde `15b1627`
- feat: walk a document by `TomlEntry` with its strings and lines `4a07df9`
- feat: find a manifest's layers and dump the merged view `000a92f`
- feat: say where a refusal of the stack and the table stands `0ef7f60`
- feat: lend the room a fifth shelf of layer slots `46abd38`
- feat: hold a layer's document by value and stack layers in slots `8e8d166`
- feat: move the launcher onto the toml store of `renki-manifest` `f9871f6`
- feat: let `Store::set` write from the document it parsed `8a041db`
- feat: give the store `Shelves` and walk its keys by `Walk` `6dac289`
- feat: lend the room four shelves and answer the host in `Outcome` `5ca1e6b`
- feat: lend `Store::parse` its index and walk lists by the store handle `646b0a3`
- feat: read manifests and their layers in posix sh and awk `f993128`
- feat: read files into a caller's `Room` through the C library `b1ef9d2`
- feat: add the manifest layer rules and resolve over two stacks `495508e`

### fix

- fix: clear every clippy finding the release gate refuses `2afd81c`
- fix: import the place narrowing where a refusal is built `7340142`
- fix: keep a refusal of renki-manifest-serde under 128 bytes `a8c73bc`
- fix: name the answer of `stacked` and clear lints in tests `78e0acc`
- fix: rebuild a moved pin under either build directory layout `513ecbb`
- fix: rebuild a moved pin under either build directory layout `f1039c3`
- fix: clean against the installed package and refuse on a failed clean `3e85b79`
- fix: have cargo forget a moved pin's units under any layout `a1590da`
- fix: allow `unsafe` at the manifest reader root and build `processes` `ca4793b`
- fix: remove the dead-code suppressions by their causes `39119f4`
- fix: edit a key in place where the old writer edited the wrong text `6618c8b`
- fix: keep the imports the untracked check takes where processes run `f66b6f5`
- fix: dump the multi-line string fixture with its newline escaped `056f50e`
- fix: refuse meta's first wrong key, a failed shell and a bare return `3db1909`
- fix: answer an exit above 128 as no exit `88c75f1`
- fix: give each refusal one text in contracts, host and posix reader `29233dc`
- fix: take the eight decisions on layers into the posix reader `b7d9c93`
- fix: refuse what is no regular file and copy what the host reads `e88382c`
- fix: refuse non-string meta items, hidden files and bad predicates `70e563c`
- fix: check a stack whole and tell arrays of tables from lists `438a58f`

### docs

- docs: add the source changelist for the members as candidates `1e37f85`
- docs: name the members as release candidates in the install blocks `e1bb418`
- docs: open a round for the members as candidates `22cfad4`
- docs: keep a refusal of renki-manifest-serde under 128 bytes `c6f890e`
- docs: open the source changelist that names the answer of `stacked` `5d455fd`
- docs: name the answer of `stacked` in the `renki-config` design `00f6f11`
- docs: open a round that names the answer of `stacked` `491a5a7`
- docs: open a round so the readmes compile and name notko `60829ef`
- docs: open a round so the package ships what its tests read `f1065b8`
- docs: open a round so the shipped tests name no other tool `c44d02b`
- docs: describe renki-manifest as it ships, install renki-dirs 0.0.3 `f908e3f`
- docs: file the topic that moves renki-dirs to 0.0.3 `2a2fae4`
- docs: record the second review of a moved pin under any layout `9b5c529`
- docs: state why the revision label stays without naming anyone `3f2e3a9`
- docs: record the findings of the cargo layout sketch `30ac423`
- docs: aim the clean at the installed package and read its exit `4aeaddc`
- docs: open a round for forgetting installed packages by their ids `e33007a`
- docs: add the first review of a moved pin under any layout `84f1ce1`
- docs: forget a moved pin's units through cargo under any layout `75170bb`
- docs: open a round for a moved pin under any cargo layout `81f6e4a`
- docs: report allowing `unsafe` at the manifest reader root `ffe1605`
- docs: say the manifest reader allows `unsafe` at its root `9e1a2e4`
- docs: open a topic on allowing unsafe at the crate root `dd6f1cd`
- docs: report the round on the suppressions the gate refused `4d3835b`
- docs: lock the doc changelist `7d9e7f8`
- docs: read a registry the previous release wrote `da14e5d`
- docs: open a round on the suppressions the gate refused `d582e44`
- docs: report the serde reader and the last of `toml` `2f26c11`
- docs: count the launcher's dependencies as they are now `d84e941`
- docs: walk cargo's record by entries and give the reader its readme `6a4ac24`
- docs: design the serde reader without notko and the last of `toml` `89c15f6`
- docs: open a round for the serde reader and the last of `toml` `ba680b8`
- docs: report the reading of a manifest into a type `dcfc5df`
- docs: open the src changelist of the fourteenth reopening `7334606`
- docs: read a manifest into a type in a crate of its own `ec4c768`
- docs: name what the thirteenth src changelist keeps `e967562`
- docs: open the src changelist of the thirteenth reopening `3b999f9`
- docs: say where a refusal of the stack and the table stands `cc71e3b`
- docs: open the src changelist of the twelfth reopening `0d77ad4`
- docs: lend the room a fifth shelf of layer slots `1550020`
- docs: open the src changelist of the tenth reopening `64d1bd7`
- docs: let `Store::set` write from the document it parsed `7ece23b`
- docs: open the src changelist of the tenth reopening `0cfefb3`
- docs: give the store its shelves through `Shelves` and walk by `Walk` `6c54b76`
- docs: record where the store has no shelf for what it spells `725cac7`
- docs: name what stands in the src changelist comparison `2829e93`
- docs: open the src changelist of the ninth reopening `30c521c`
- docs: lend every shelf through `Lend` and read no arvo in the manifest `f98fbf0`
- docs: claim meta's order and a failed shell in the src changelist `c2bf1bc`
- docs: say the awks parted in a probe, not in the run `63d2377`
- docs: keep a run of the posix reader under every shell and awk `9657bb1`
- docs: open the src changelist for meta's order and a failed shell `362f2d0`
- docs: order meta's defects by the file and give a failed shell its line `c253575`
- docs: say what copying a variable does not guard `58a75cc`
- docs: name what stands in the src changelist's comparison `5ff5b88`
- docs: claim the refusal texts and their readers in the src changelist `ca2d1c8`
- docs: open the src changelist for the refusal texts `c76d615`
- docs: read an exit above 128 as none and name the exit with none `57f98df`
- docs: open the src changelist for the refusal texts `3983cb9`
- docs: write a merge refusal at its key, narrow the variable rule `09aa081`
- docs: open the src changelist for the refusal texts `c0246dd`
- docs: state every refusal once and settle where the readers differ `4d1e7fd`
- docs: name the host's calls in the changelist's comparison `e5bc034`
- docs: open the src changelist for the readme and the open points `d706a38`
- docs: decide what the fixes met and give the reader its readme `1f71a46`
- docs: open the src changelist for regular files and meta items `10daeb0`
- docs: decide what the readers had each decided alone `cd33e68`
- docs: open the src changelist for the checked stack `07c5e27`
- docs: check a stack by asking the one walk of the merge rule `3388bbc`
- docs: open the src changelist for the checked stack `f1be236`
- docs: check a stack whole and name what the posix reader decided `8af31c1`
- docs: name the port off bare types as held on the registry `3b46b45`
- docs: amend the reading against the store contract `5485fc1`
- docs: record where the no_std reading meets the store contract `be1c06e`
- docs: reopen the reading as no_std over the stack's own toml parser `4abdf1c`
- docs: sketch a no_std toml reader against toml-test `612e624`
- docs: sketch no_std file reading on the unix targets `05b8519`
- docs: read a manifest in one call and need no git to read it `0e40ea6`
- docs: design renki-manifest and the layer rules in renki-config `eaffbf0`
- docs: open the manifest layers round with three topics `f42f94a`
- docs: land the records of the unlanded branches `9ef23ae`
- docs: land the records of the unlanded branches `441494e`
- docs: land the records of the unlanded branches `957aa31`

### refactor

- refactor: read every TOML file through the stack's own parser `2333b9d`
- refactor: read the manifest into a type with no notko `8db7291`
- refactor: lend a variable's value for its own lifetime in `Answers` `dff7278`
- refactor: hold the predicate table's two layers by value `8fab19b`

### chore

- chore: ship the members as release candidates beside `renki` `becc836`
- chore: close design round 202611292345-apds `34e1599`
- chore: lock src changelist 202611292346 `03208e3`
- chore: ship the members as release candidates beside `renki` `7880be0`
- chore: lock doc changelist 202611292345-apds `bb14aef`
- chore: close design round 202611292314 `ec3ef87`
- chore: lock src changelist 202611292317 `044ce0d`
- chore: lock doc changelist 202611292314 `7c7607d`
- chore: close design round 202611292302-d5vg `65a3b7a`
- chore: lock src changelist 202611292302-d5vg `114aa21`
- chore: lock doc changelist 202611292302-d5vg `fdb7601`
- chore: take tomlfuse-parse from the registry, ready the members `cb61647`
- chore: take tomlfuse-parse from the registry, ready the members `06fd2d5`
- chore: close design round 202611292237 `f586c03`
- chore: lock src changelist 202611292238 `50832b7`
- chore: lock doc changelist 202611292237 `f897c3e`
- chore: close design round 202611292219 `fe70ea2`
- chore: lock src changelist 202611292220 `90de045`
- chore: lock doc changelist 202611292219 `8116c91`
- chore: close design round 202611292203 `91cff62`
- chore: lock src changelist 202611292204 `3160bf7`
- chore: lock doc changelist 202611292203 `49f8e4a`
- chore: close design round 202611292143 `36eec8b`
- chore: lock src changelist 202611292145 `126c77d`
- chore: ship the toml store test and explain the pin in the siblings `e91a2fe`
- chore: move renki-dirs to 0.0.3 and explain the exact pin in renki `17f8929`
- chore: lock doc changelist 202611292143 `ef54f4a`
- chore: close design round 202611292128 `2027881`
- chore: lock src changelist 202611292129 `cd598ab`
- chore: write the src changelist 202611292129 `34b6481`
- chore: lock doc changelist 202611292128 `c77ef7e`
- chore: move renki-config to 0.0.3 for its changed contracts `1565fb7`
- chore: take tomlfuse-parse from the registry `a37867a`
- chore: regenerate generated docs `3763027`
- chore: close design round 202611292025 `a04a223`
- chore: lock src changelist 202611292027 `bcb73d5`
- chore: lock doc changelist 202611292025 `d10604e`
- chore: regenerate generated docs `d3bd880`
- chore: close design round 202611291956 `b260bff`
- chore: lock src changelist 202611291957 `d280831`
- chore: lock doc changelist 202611291956 `ae492a1`
- chore: close round 202611282035 `23e3e98`
- chore: lock src changelist 202611282036 `cb9d029`
- chore: lock doc changelist 202611282035 `9fbabc0`
- chore: close round 202611281934 `7d6a77b`
- chore: lock src changelist 202611281934 `2417168`
- chore: regenerate generated docs `3aa6f37`
- chore: close design round 202611281755 `d68055c`
- chore: lock src changelist 202611281824 `ad57649`
- chore: lock doc changelist 202611281755 `82d5af6`
- chore: cite the ticket of every port marker `f91534a`
- chore: lock doc changelist 202611281755 `79feea6`
- chore: lock doc changelist 202611281755 `6e8c6f2`
- chore: close design round 202611272025-b9a2 `5559f76`
- chore: regenerate generated docs `30be048`
- chore: lock src changelist 202611281447 `3c050c4`
- chore: lock doc changelist 202611272025-b9a2 `187ab84`
- chore: unlock design round, deprecate src and unlock doc `21fbe7a`
- chore: lock doc changelist 202611272025-b9a2 `67bf820`
- chore: unlock design round, deprecate src and unlock doc `6c071f3`
- chore: lock doc changelist 202611272025-b9a2 `eabb191`
- chore: unlock design round, deprecate src and unlock doc `2b02552`
- chore: lock doc changelist 202611272025-b9a2 `928be1e`
- chore: unlock design round, deprecate src and unlock doc `2353963`
- chore: lock doc changelist 202611272025-b9a2 `6bb9f9f`
- chore: unlock design round, deprecate src and unlock doc `b1b62bc`
- chore: give renki-manifest's path and git deps their versions `c0ca6cd`
- chore: pin the lints to their scope by the replacement crate `9cbbda1`
- chore: lock doc changelist 202611272025-b9a2 `44fb80e`
- chore: unlock design round, deprecate src and unlock doc `df6b326`
- chore: regenerate generated docs `5b0669a`
- chore: lock doc changelist 202611272025-b9a2 `74d647c`
- chore: unlock design round, deprecate src and unlock doc `5c2a385`
- chore: lock doc changelist 202611272025-b9a2 `9605ad6`
- chore: unlock design round, deprecate src and unlock doc `fe68f59`
- chore: lock doc changelist 202611272025-b9a2 `0484114`
- chore: unlock design round, deprecate src and unlock doc `dd1b11d`
- chore: lock doc changelist 202611272025-b9a2 `9532b23`
- chore: unlock design round, deprecate src and unlock doc `568dd36`
- chore: lock doc changelist 202611272025-b9a2 `a46e94a`
- chore: unlock design round, deprecate src and unlock doc `214d583`
- chore: lock doc changelist 202611272025-b9a2 `cead17a`
- chore: unlock design round, deprecate src and unlock doc `64d6de4`
- chore: lock doc changelist 202611272025-b9a2 `4a85474`
- chore: unlock design round, deprecate src and unlock doc `7330d36`
- chore: lock doc changelist 202611272025-b9a2 `f35efd3`
- chore: unlock design round, deprecate src and unlock doc `555a8ad`
- chore: open the src changelist for the posix reader `f1e3da5`
- chore: lock doc changelist 202611272025-b9a2 `acea7d3`
- chore: unlock design round, deprecate src and unlock doc `6f97489`
- chore: open the src changelist of 202611272025-b9a2 again `613cd50`
- chore: lock doc changelist 202611272025-b9a2 `3e720a5`
- chore: unlock design round, deprecate src and unlock doc `5956b80`
- chore: open the src changelist of 202611272025-b9a2 `a76089b`
- chore: lock doc changelist 202611272025-b9a2 `a1c5cd0`

### test

- test: compile the readme examples of three crates as doctests `1adac3d`
- test: ship the registry fixture and name no other tool in renki tests `57064ab`
- test: name widget in the two shipped tests that named another tool `f744075`
- test: name nothing outside the crate in the renki-dirs tests `01b6a6c`
- test: a moved pin over other repository shapes and a failing clean, red `ae0a7ca`
- test: a moved pin over cargo's newer build dir layout, red `ecc0fc9`
- test: read a manifest into a type and name where a refusal stands `45eb1d2`
- test: refuse a short layer shelf and read stale slots as empty `19f5933`
- test: refuse a merge and a definition where they stand `aee490a`
- test: stack layers held by value in slots, an empty one passed over `653118a`
- test: the toml store reads, refuses and writes over the view `fbda448`
- test: set a key from the document the store parsed `8859db3`
- test: walk the held keys through `Walk` `693dc05`
- test: lend the toy store its shelves and walk by `Walk` `a56569c`
- test: refuse a short shelf of the room with its numbers `08904e0`
- test: name the toy list by its projection `9b4ec4b`
- test: lend the store an index and hand lists as its own handle `ea269d4`
- test: hold meta's defects to the file's order and a failed shell apart `aecc78d`
- test: read an exit above 128 as a command a signal ended `cae136c`
- test: provoke a listing error by its descriptor and link each awk once `77f2b69`
- test: hold a merge refusal to its shapes and a list item to its list `6cb6bd9`
- test: hold every refusal to the design and the suite to every shell `2556d39`
- test: hold the manifest reader's readme to what its package ships `9b690d7`
- test: pin every refusal of the posix reader in its suite `6abbe4d`
- test: hold the host and the contracts to regular files and meta items `baefedb`
- test: refuse a defective stack whatever key a reader asks `5b83a11`
- test: hold the posix reader of manifests to a conformance suite `1fe7a39`
- test: pin the writer's seven edits as fixtures `47eab53`

### other

- Merge remote-tracking branch 'origin/dev' into work/renki-layers-3 `98a19b9`
- build: name the feature `processes` and take the parser at 0.0.1-rc.1 `2237353`
- build: give the `tomlfuse-parse` git dependency its version `ea1eb31`

### crates

- `renki-config` 0.0.3-rc.1
- `renki-dirs` 0.0.3-rc.1
- `renki-manifest` 0.0.1-rc.1
- `renki-manifest-serde` 0.0.1-rc.1

## 0.0.5-rc.4 (2026-11-23)

### fix

- fix: re-export the unit helpers to the tests only `c518dec`
- fix: build each git revision from its own sources in the shared dir `15b1dd2`

### docs

- docs: add the source changelist for the unit re-export again `8a18bee`
- docs: open a round for the unit re-export again `ce6daed`
- docs: add the source changelist for the rc.4 readme `7df6201`
- docs: pin rc.4 in the readme ahead of its release `8bddffd`
- docs: open a round for the readme ahead of rc.4 `4224afe`
- docs: add the source changelist for the unit re-export `f4c6d03`
- docs: open a round for the unit re-export the tests read `e41577f`

### chore

- chore: bump renki to 0.0.5-rc.4 `b462e12`
- chore: bump renki to 0.0.5-rc.4 `ae7ccd1`
- chore: release 0.0.5-rc.4 `391aa34`
- chore: prepare renki 0.0.5-rc.4 `e6bf23e`
- chore: prepare renki 0.0.5-rc.4 `b1136e5`
- chore: close design round 202611222150-f0cy `1827b77`
- chore: lock src changelist 202611222150-f0cy `5728d2c`
- chore: lock doc changelist 202611222150-f0cy `b7892ab`
- chore: close design round 202611222148-fm3h `1a1d368`
- chore: lock src changelist 202611222148-fm3h `0e63730`
- chore: lock doc changelist 202611222148-fm3h `3693dc7`
- chore: ship `renki` as `0.0.5-rc.4` `2361d93`
- chore: close design round 202611222147-x34l `32cb14c`
- chore: lock src changelist 202611222147-x34l `9fa9e41`
- chore: lock doc changelist 202611222147-x34l `b24b5b6`

## 0.0.5-rc.4 (2026-11-23)

### fix

- fix: re-export the unit helpers to the tests only `c518dec`
- fix: build each git revision from its own sources in the shared dir `15b1dd2`

### docs

- docs: add the source changelist for the unit re-export again `8a18bee`
- docs: open a round for the unit re-export again `ce6daed`
- docs: add the source changelist for the rc.4 readme `7df6201`
- docs: pin rc.4 in the readme ahead of its release `8bddffd`
- docs: open a round for the readme ahead of rc.4 `4224afe`
- docs: add the source changelist for the unit re-export `f4c6d03`
- docs: open a round for the unit re-export the tests read `e41577f`

### chore

- chore: prepare renki 0.0.5-rc.4 `e6bf23e`
- chore: prepare renki 0.0.5-rc.4 `b1136e5`
- chore: close design round 202611222150-f0cy `1827b77`
- chore: lock src changelist 202611222150-f0cy `5728d2c`
- chore: lock doc changelist 202611222150-f0cy `b7892ab`
- chore: close design round 202611222148-fm3h `1a1d368`
- chore: lock src changelist 202611222148-fm3h `0e63730`
- chore: lock doc changelist 202611222148-fm3h `3693dc7`
- chore: ship `renki` as `0.0.5-rc.4` `2361d93`
- chore: close design round 202611222147-x34l `32cb14c`
- chore: lock src changelist 202611222147-x34l `9fa9e41`
- chore: lock doc changelist 202611222147-x34l `b24b5b6`

## 0.0.5-rc.3 (2026-11-19)

### fix

- fix: run no cargo from a launcher a build script started `75269b4`
- fix: build one pin once whatever toolchain the caller picked `0bcaa23`

### docs

- docs: pin rc.3 in the readme ahead of its release `7f2683c`

### chore

- chore: ship `renki` as `0.0.5-rc.3` `06974c6`

## 0.0.5-rc.2 (2026-11-16)

### fix

- fix: build engines in the shared build dir and keep one per pin `bef7c41`

## 0.0.5-rc.1, 2026-11-11

A release candidate. The launcher's self-update reinstalls into a target
directory under the cache, so it stops leaving `cargo install` scratch
directories behind in `/tmp`. `renki-dirs` and `renki-config` stay at `0.0.2`.

### fix

- reinstall the launcher into the cache target dir
- forget a refused rebuild only while the record names its revision
- give a remote branch lookup a deadline

### docs

- give `renki` its own `README.md` and shape the readmes of `renki-config` and `renki-dirs`
- take the second person out of the readme
- take the bold out of the `renki` rustdoc

## 0.0.4, 2026-10-28

Two launchers asking for the same engine install no longer build it twice.
`renki-dirs` and `renki-config` move to `0.0.2`, since six of their public
types took new names.

### fix

- build one engine install at a time, under a lock per key, so a second launcher waits for the first and reuses its result
- build each key in a target directory of its own, so an interrupted build resumes and a stuck one blocks only its own key
- spare a build in progress when old builds are collected
- build the scratch `--engine` install under the toolchain of the repository it is run for

### refactor

- rename `Kind` to `DirKind`, `Source` to `PathSource` and `Sealed` to `DirsSealed` in `renki-dirs`
- rename `Source` to `Origin`, `Resolved` to `ResolvedView` and `Sealed` to `ConfigSealed` in `renki-config`

### docs

- document the directory `CargoPlan` builds in, and which toolchain the build fingerprint reads

### test

- cover the lock being exclusive per key, a waiting launcher finding the holder's binary, and the collector sparing a build in progress
- cover a build compiling into a target directory inside its own key

## 0.0.3, 2026-09-04

The first release of `renki-dirs` and `renki-config`, at `0.0.1` each, and
the launcher taking both from the registry.

### feat

- a tool declares the subcommands its launcher answers itself
- `renki-config`, the contracts a tool's settings are read through
- `renki-dirs`, the typed table of where a tool's files go

### fix

- install an engine and the launcher under the source's own lockfile

### docs

- the rendered documents name no round
