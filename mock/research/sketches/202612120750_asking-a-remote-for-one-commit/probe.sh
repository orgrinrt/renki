#!/bin/sh
# Asks a local bare remote for single commits, the way a launcher would ask whether the commit a
# lock holds is still on its remote: a fetch of that one commit, at depth one, into an empty bare
# repository. Run from this directory. Everything it makes is under ./scratch and is removed at the
# end; what it found is written to text files beside this script, with relative paths only.
#   git-version.txt  the git that answered
#   ls-remote.txt    what the remote's refs name, to show which commits no ref names
#   fetch.txt        each ask: its name, git's exit code and git's standard error
#   fetch-v0.txt     the same asks under protocol version 0
set -u
here=$(pwd)
rm -rf scratch
mkdir scratch
cd scratch
git init -q --bare remote.git
git init -q work
cd work
git config user.email sketch@example.invalid
git config user.name sketch
git config commit.gpgsign false
git config push.negotiate false
echo a > f && git add f && git commit -q -m a
A=$(git rev-parse HEAD)
echo b > f && git commit -q -a -m b
B=$(git rev-parse HEAD)
git push -q ../remote.git HEAD:refs/heads/main
git checkout -q -b gone
echo c > f && git commit -q -a -m c
C=$(git rev-parse HEAD)
git push -q ../remote.git HEAD:refs/heads/gone
git push -q ../remote.git :refs/heads/gone
cd ..
Z=0123456789abcdef0123456789abcdef01234567

git --version > "$here/git-version.txt"
# Asked from inside the bare repository: run from a directory under another work tree, git moves
# to that tree's top before it reads a relative remote path, and finds nothing there.
git -C remote.git ls-remote . | sed "s/$A/<A>/; s/$B/<B>/; s/$C/<C>/" > "$here/ls-remote.txt"

ask() {
    rm -rf probe.git
    git init -q --bare probe.git
    out=$(git -C probe.git -c protocol.version="$3" fetch --depth=1 --no-tags ../remote.git "$2" 2>&1)
    code=$?
    printf '%s exit=%s\n%s\n\n' "$1" "$code" "$out" \
        | sed "s/$A/<A>/g; s/$B/<B>/g; s/$C/<C>/g; s/$Z/<Z>/g"
}

for v in 2 0; do
    {
        ask 'B, the tip of main' "$B" "$v"
        ask 'A, an ancestor of main that no ref names' "$A" "$v"
        ask 'C, the tip of a deleted branch, still in the object store' "$C" "$v"
        ask 'Z, a commit the remote never had' "$Z" "$v"
    } > "$here/fetch-v$v.txt"
done
mv "$here/fetch-v2.txt" "$here/fetch.txt"

cd "$here"
rm -rf scratch
