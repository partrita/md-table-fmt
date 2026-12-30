#!/usr/bin/env bash
# Regenerate the committed example outputs from examples/messy.md, examples/data.csv and examples/data.json.
# Used by CI to dogfood the CLI: after running, `git diff --exit-code -- examples/` must be clean.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -n "${MD_TABLE_FMT_BIN:-}" ]; then
  BIN="$MD_TABLE_FMT_BIN"
elif command -v md-table-fmt >/dev/null 2>&1; then
  BIN="md-table-fmt"
elif [ -x target/release/md-table-fmt ]; then
  BIN="target/release/md-table-fmt"
else
  BIN="cargo run --quiet --release --"
fi

run() {
  $BIN "$@"
}

expect_exit() {
  # expect_exit <expected code> <command...>
  local expected="$1"
  shift
  local status=0
  run "$@" >/dev/null 2>&1 || status=$?
  if [ "$status" -ne "$expected" ]; then
    echo "::error::expected exit $expected from '$*' but got $status" >&2
    exit 1
  fi
}

# fmt: messy.md is unaligned -> --check exits 1; formatted output with numeric columns right-aligned
expect_exit 1 fmt examples/messy.md --check
run fmt examples/messy.md --align-numbers --output examples/formatted.md 2>/dev/null

# fmt --check on the formatted file passes; the 15-wide 비고 column trips --max-width 12
expect_exit 0 fmt examples/formatted.md --check
expect_exit 1 fmt examples/formatted.md --check --max-width 12

# CSV / JSON -> Markdown table
run from-csv examples/data.csv --headers --output examples/from_csv.md 2>/dev/null
run from-json examples/data.json --output examples/from_json.md 2>/dev/null

# Markdown table -> JSON / CSV (table 0 = the branch table in formatted.md)
run to-json examples/formatted.md --table 0 --output examples/to_json.json 2>/dev/null
run to-csv examples/formatted.md --table 0 --output examples/to_csv.csv 2>/dev/null

echo "examples regenerated: formatted.md from_csv.md from_json.md to_json.json to_csv.csv"
