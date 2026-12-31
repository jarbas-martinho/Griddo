#!/usr/bin/env bash
# The TypeScript types of the interface have to be the ones that the Rust types generate.
# When they are not, this fails and leaves the right ones in place, ready to be committed.
set -euo pipefail
cd "$(dirname "$0")/.."

bindings=apps/desktop/src/bindings
before=$(mktemp -d)
restore() {
  rm -rf "$bindings"
  cp -R "$before" "$bindings"
}

# The generator never deletes, so a type that no longer exists only shows up in an empty folder.
cp -R "$bindings/." "$before"
rm -rf "$bindings"
trap restore ERR
cargo test --locked -p griddo-core -p griddo-ai -p griddo-contacts -p griddo-media -p griddo-service --all-features export_bindings
trap - ERR

if ! diff -ru "$before" "$bindings"; then
  echo "The types in $bindings were out of date. Commit what this script wrote." >&2
  exit 1
fi
echo "The types in $bindings are up to date."
