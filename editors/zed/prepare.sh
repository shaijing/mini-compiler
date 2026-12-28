#!/bin/sh
# Zed fetches a Git revision even for local grammars. Snapshot only the C
# sources in a private build repository, independent of the user's Git index.
set -eu
cd "$(dirname "$0")"
grammar="$(pwd -P)/target/mini-grammar"
mkdir -p "$grammar/src/tree_sitter"
cp ../../tree-sitter-mini/src/*.c "$grammar/src/"
cp ../../tree-sitter-mini/src/tree_sitter/*.h "$grammar/src/tree_sitter/"
git init -q "$grammar"
git -C "$grammar" add src
if ! git -C "$grammar" diff --cached --quiet; then
    git -C "$grammar" -c user.name=Mini -c user.email=build@localhost -c commit.gpgsign=false commit -qm 'Build Mini grammar'
fi
{
    cat extension.toml.in
    printf 'repository = "file://%s"\nrev = "%s"\n' "$grammar" "$(git -C "$grammar" rev-parse HEAD)"
} > extension.toml
