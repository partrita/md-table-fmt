# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-29

### Added

- `md-table-fmt fmt [FILE|-] [--write | --check | --output FILE] [--align-numbers] [--max-width N]` — re-aligns every pipe
  Markdown table outside fenced code blocks. Without a mode the formatted document goes to stdout; `--write` rewrites the file
  in place (untouched when nothing changes); `--output FILE` saves to a new file.
- Exact display-width calculation from `unicodedata.east_asian_width`: `W`/`F` characters (Hangul, Han, Kana, full-width
  punctuation) count 2 columns, combining marks / zero-width characters count 0, escaped pipes `\|` count as one rendered `|`.
- Table parser: optional leading/trailing pipes, delimiter rows with `:---` / `:---:` / `---:` / `---` alignment markers,
  escaped pipes `\|` never split a cell, pipes inside `` `code spans` `` stay in the cell, inline code-span matching by
  backtick-run length, ragged rows padded/truncated to the header width, tables inside ```` ``` ```` / `~~~` fences
  (any fence length, including longer fences containing triple backticks) left untouched.
- Alignment and padding: left / center / right / default, space-only padding with the delimiter row stretched to the column
  width (minimum 3 dashes), `--align-numbers` right-aligns numeric columns whose alignment was not specified
  (`1,200`, `-3.2%`, `₩1,000`, `0%`; explicit alignment always wins).
- `--check` report (exit `1` on mismatch): per-table line numbers, "needs formatting", and `--max-width N` column violations;
  `--max-width` in format mode exits `1` and writes nothing when a column is wider than N.
- `md-table-fmt from-csv FILE|- [--delimiter CHAR] [--headers] [--output FILE]` — RFC 4180 CSV/TSV → aligned table;
  `tab` / `\t` delimiter aliases, BOM stripping, blank rows dropped, short rows padded, pipes escaped, newlines → `<br>`,
  `Column 1..N` headers when `--headers` is absent.
- `md-table-fmt from-json FILE|- [--columns c1,c2] [--output FILE]` — array of objects (union of keys or `--columns`),
  array of arrays, array of scalars, object of equal-length arrays, single object; nested values rendered as compact JSON,
  `null` → empty cell, booleans → `true`/`false`.
- `md-table-fmt to-csv FILE|- [--table INDEX] [--output FILE]` and `to-json FILE|- [--table INDEX] [--output FILE]` —
  0-based (negative allowed) table selection, `\|` unescaping, CSV quoting, JSON array of objects with duplicate header
  suffixes ` (2)` and empty-header fallback `Column N`.
- Line endings preserved (LF stays LF, CRLF stays CRLF); text outside tables copied byte-for-byte; formatting is idempotent.
- Exit codes: `0` ok, `1` `--check` mismatch / `--max-width` exceeded, `2` error (missing file, invalid JSON/CSV, empty input,
  bad `--table` index, invalid option, unwritable output).
- `md-table-fmt version`, `--version`, `--help`, `python -m md_table_fmt`.
- Demo assets under `examples/`: `messy.md` (Korean/Chinese/Japanese/English, escaped pipe, code-span pipe, fence table),
  `data.csv`, `data.json`, `run_demo.sh`, and committed outputs `formatted.md`, `from_csv.md`, `from_json.md`,
  `to_json.json`, `to_csv.csv`.
- Test suite (`pytest`) covering display widths, cell splitting, table parsing, alignment/padding, numeric alignment,
  document formatting and idempotence, CSV/JSON conversions both ways, CLI exit codes and stdin/output modes, and
  committed-example dogfooding.
- CI workflow template in `ci/ci.yml` (Python 3.10–3.13, ruff, pytest, demo diff, build).

[0.1.0]: https://github.com/partrita/md-table-fmt/releases/tag/v0.1.0
