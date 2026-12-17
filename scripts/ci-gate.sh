#!/usr/bin/env bash
# Local CI gate: runs the same checks as .github/workflows/build.yml, in order, stopping at the first failure.
# usage: scripts/ci-gate.sh            (run from anywhere inside the repo)
# Toolchain: CI_TOOLCHAIN (default 1.100.0). Override with CI_TOOLCHAIN=stable if that toolchain is not installed.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

TC="${CI_TOOLCHAIN:-1.100.0}"
# Incremental caches filled the build volume on the dev box; CI does not need them.
export CARGO_INCREMENTAL=0
CARGO=(cargo "+${TC}")

step() {
  local id="$1" label="$2"
  shift 2
  echo
  echo "==> [$id] $label"
  if ! "$@"; then
    echo "FAIL at step [$id] $label" >&2
    exit 1
  fi
}

step a "cargo fmt --check" "${CARGO[@]}" fmt --all -- --check
step b "cargo clippy -D warnings" "${CARGO[@]}" clippy --workspace --all-targets --locked --keep-going -- -D warnings
step c "cargo test" "${CARGO[@]}" test --workspace --exclude vx-shell --locked --no-fail-fast
step c2 "cargo test vx-shell (no UI)" "${CARGO[@]}" test -p vx-shell --no-default-features --locked --no-fail-fast
step d "ledger check" "${CARGO[@]}" xtask ledger check --upto 8
step e "lint-size" "${CARGO[@]}" run --quiet -p xtask --no-default-features -- lint-size
step f "package --native" "${CARGO[@]}" xtask package --native

echo
echo "PASS"
