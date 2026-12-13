# Sketch findings: a fetch of one commit under protocol version 2 tells a commit the remote lacks from one no ref names

**Date:** 2026-12-12
**Outcome:** WORKS
**Unblocks:** saying a locked commit is lost only where the remote does not have it, by one `git fetch --depth=1` of that commit under protocol version 2, and leaving a build's own refusal for every other answer.

## Hypothesis
`git ls-remote` lists only the tips of refs, so a commit no ref names (an ancestor of a branch, or a tip whose branch was deleted) cannot be told from a commit the remote never had. A fetch of the one commit can tell them apart. Settled by running `probe.sh` with `git version 2.43.0` (recorded in `git-version.txt`) against a local bare repository it builds under `./scratch` and removes. Every path in the outputs is relative, and each commit is written as `<A>`, `<B>`, `<C>` or `<Z>`.

## What was tried, in order
1. The probe makes a remote whose `main` holds two commits, `A` then `B`. It pushes a branch `gone` with a third commit `C` on top of `B`, then deletes that branch. `git -C remote.git ls-remote .` then names only `B`, recorded in `ls-remote.txt`:
   ```
   <B>	refs/heads/main
   ```
2. Under protocol version 2, git's default, one ask per commit: `git -C probe.git -c protocol.version=2 fetch --depth=1 --no-tags ../remote.git <commit>` into a new empty bare repository. Recorded in `fetch.txt`:
   ```
   B, the tip of main exit=0
   From ../remote
    * branch            <B> -> FETCH_HEAD

   A, an ancestor of main that no ref names exit=0
   From ../remote
    * branch            <A> -> FETCH_HEAD

   C, the tip of a deleted branch, still in the object store exit=0
   From ../remote
    * branch            <C> -> FETCH_HEAD

   Z, a commit the remote never had exit=128
   fatal: remote error: upload-pack: not our ref <Z>
   fatal: git upload-pack: not our ref <Z>
   ```
3. The same four asks under protocol version 0, recorded in `fetch-v0.txt`:
   ```
   B, the tip of main exit=0
   From ../remote
    * branch            <B> -> FETCH_HEAD

   A, an ancestor of main that no ref names exit=1
   error: Server does not allow request for unadvertised object <A>

   C, the tip of a deleted branch, still in the object store exit=1
   error: Server does not allow request for unadvertised object <C>

   Z, a commit the remote never had exit=1
   error: Server does not allow request for unadvertised object <Z>
   ```
4. Two earlier runs of the probe were corrected before this one:
   - The repository's global configuration has push negotiation on, which printed `fatal: expected 'acknowledgments', received 'packfile'` and `warning: push negotiation failed; proceeding anyway with push` around each push. The probe now sets `push.negotiate false` in its own work repository.
   - `git ls-remote ./remote.git`, run from a directory under another work tree, answered `fatal: './remote.git' does not appear to be a git repository`, because git moves to that tree's top before it reads a relative remote path. The probe now asks from inside the bare repository.

## The result
- Under protocol version 2, a local remote serves a fetch of any commit its object store holds, whether or not a ref names it: an ancestor of `main`, and the tip of a deleted branch. It refuses only a commit it never had, with exit 128 and `not our ref <commit>`. So `not our ref` from a version-2 fetch of one commit means the remote does not have that commit.
- Under protocol version 0, the same remote refuses every commit no ref advertises with one message, whether it has the commit or not. So a version-0 answer says nothing about whether a commit is lost.
- The ask that fails (`Z`) is the probe's control: the same command that fetches `A`, `B` and `C` refuses a commit the remote lacks.

## What is NOT established
- What a hosted forge answers. GitHub and others may refuse an unadvertised commit under version 2 by their own policy, with another message, or serve a commit still in their store after its branch was deleted. Observing it needs the same fetch against a public repository with a deleted branch, which needs a network.
- Whether a remote's garbage collection changes the answer for `C` once the object is pruned. The probe ran no `git gc` on the remote.
- How older or newer git versions answer. Only 2.43.0 was run.
- That `--depth=1` fetches nothing beyond the one commit and its tree. The probe checked only the exit code and the messages.
