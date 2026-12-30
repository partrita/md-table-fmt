# md-table-fmt

[![CI](https://github.com/partrita/md-table-fmt/actions/workflows/ci.yml/badge.svg)](https://github.com/partrita/md-table-fmt/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/partrita/md-table-fmt?color=blue)](https://github.com/partrita/md-table-fmt/releases)
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-orange.svg?logo=rust&logoColor=white)](Cargo.toml)
[![zero dependencies](https://img.shields.io/badge/crate%20dependencies-zero-brightgreen.svg)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow.svg)](LICENSE)

**Align Markdown tables so Hangul, Chinese and Japanese text actually line up — then convert CSV/JSON to tables and back, from one zero-dependency static binary.**

`md-table-fmt` is a zero-dependency Rust CLI for pipe Markdown tables:

- **`fmt`** — re-align every pipe table outside code fences with exact display widths computed from
  Unicode East Asian Width (한글/漢字/カナ full-width = 2 columns, combining marks = 0).
  Alignment markers (`:---`, `:---:`, `---:`) are preserved; `--align-numbers` right-aligns numeric columns;
  `--check` fails CI when a table is not aligned or a column exceeds `--max-width N`.
- **`from-csv`** — CSV/TSV → aligned Markdown table (quoted fields, commas, pipes escaped, newlines → `<br>`).
- **`from-json`** — array of objects / arrays / scalars / dict-of-lists → aligned Markdown table, `--columns` to pick and order columns.
- **`to-csv` / `to-json`** — pick the Nth table (`--table INDEX`) and export CSV or a JSON array of objects.

- **Zero crate dependencies** — one static binary with zero crate dependencies (`Cargo.lock` has 1 package); no Python, no libc, no config files
- **CJK-width aware** — `한글`, `東京`, `旗舰店`, full-width punctuation count as 2 columns (Unicode tables generated from Python 3.12 `unicodedata`, UCD 15.0.0)
- **Code-aware** — tables inside ```` ``` ```` / `~~~` fences are untouched; `\|` never splits a cell; pipes inside `` `code spans` `` stay in the cell
- **Idempotent** — running `fmt` twice is a no-op, so `git diff --exit-code` works as a CI dogfood test
- **CI-ready** — `0` ok · `1` `--check` mismatch / width exceeded · `2` error

`md-table-fmt` **v0.2.0 is a pure Rust rewrite (single static binary)**: same commands, same reports, same exit codes and
byte-identical output to v0.1.0 (version string aside), verified by a 670-case Python-vs-Rust parity harness (670/670
byte-identical) plus a full-codepoint width check covering all 1,112,064 Unicode scalar values. The v0.1.0 Python
implementation is preserved at git tag `v0.1.0`.

<sub>v0.2.0 drops the Python runtime and has no crate dependencies at all (1 package in `Cargo.lock`; Unicode width tables,
the JSON parser/serializer and the CSV reader/writer are in-crate). The release asset is a statically linked x86_64 Linux
musl binary (598,712 B / 0.57 MB, stripped).</sub>

## Install

**Prebuilt static binary (Linux x86_64, musl — no libc, no Python):** download the
`md-table-fmt-x86_64-unknown-linux-musl` asset from the
[v0.2.0 release](https://github.com/partrita/md-table-fmt/releases/tag/v0.2.0), `chmod +x` it and run it:

```bash
curl -LO https://github.com/partrita/md-table-fmt/releases/download/v0.2.0/md-table-fmt-x86_64-unknown-linux-musl
chmod +x md-table-fmt-x86_64-unknown-linux-musl
mv md-table-fmt-x86_64-unknown-linux-musl ~/.local/bin/md-table-fmt
md-table-fmt version
```

**From source** (Rust 1.80+):

```bash
git clone https://github.com/partrita/md-table-fmt && cd md-table-fmt
cargo build --release                                   # target/release/md-table-fmt
# or install into ~/.cargo/bin:
cargo install --path .
# or a static musl build:
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

## Quick start

```bash
# 1. print the formatted document to stdout
md-table-fmt fmt README.md

# 2. rewrite the file in place, right-aligning numeric columns whose alignment was not set
md-table-fmt fmt docs/report.md --write --align-numbers

# 3. CI gate: exit 1 when a table is misaligned or a column is wider than 24 columns
md-table-fmt fmt README.md --check
md-table-fmt fmt README.md --check --max-width 24

# 4. CSV / TSV and JSON to Markdown tables
md-table-fmt from-csv data.csv --headers
md-table-fmt from-csv data.tsv --delimiter tab --headers --output table.md
md-table-fmt from-json data.json --columns name,role,years --output table.md

# 5. the other direction: table #0 (default) or #-1 (last) -> CSV / JSON
md-table-fmt to-csv report.md --table 0
md-table-fmt to-json report.md --table -1 --output rows.json
```

## Demo (real output)

[`examples/messy.md`](examples/messy.md) mixes Korean, Chinese, Japanese, English, escaped pipes and a code span with a pipe —
plus a fake table inside a code fence that must not be touched.

`md-table-fmt fmt examples/messy.md --align-numbers --output examples/formatted.md` produces
[`examples/formatted.md`](examples/formatted.md):

````markdown
# 주간 매출 리포트 (Week 42)

아래 표들은 정리가 안 된 원본입니다. 열 너비가 제각각이고 한글·영문·전각 문자가 섞여 있습니다.

| 지점         | 매출(₩) | 방문자수 | 성장률 | 비고              |
| ------------ | ------: | :------: | -----: | :---------------- |
| 강남旗舰店   | 1250000 |  3,420   | +12.5% | 리뉴얼 오픈       |
| 마곡         |  987654 |   1200   |  -3.2% | 신규              |
| Seoul Forest |      42 |    7     |     0% | `a|b` 코드        |
| 東京         |  300000 |   560    |  +1.0% | 海外 \| 이스케이프 |

코드 펜스 안의 표는 손대지 않습니다.

```text
| not | a | table |
|---|---|---|
| inside | code | fence |
```

두 번째 표: 정렬 지정이 없는 숫자 열(성장률)은 `--align-numbers` 로 오른쪽 정렬됩니다.

| 항목         |   값 |
| :----------- | ---: |
| 응답시간(ms) |   12 |
| 오류율       | 0.4% |

마지막 줄입니다.
````

Every line of a formatted table has the same display width: `지점` (4 columns) is padded to 12 because `Seoul Forest` is 12;
`강남旗舰店` is 10 columns (4 Hangul + 6 CJK); `海外 \| 이스케이프` renders as 17 columns because `\|` is one `|`.
The `성장률` column was specified as `---` and holds only numbers, so `--align-numbers` turned it into `---:` (right).
The code-fence table is byte-for-byte unchanged.

`md-table-fmt fmt examples/messy.md --check` (exit `1`):

```text
md-table-fmt fmt --check
  file   : examples/messy.md
  tables : 2

  [1] line 5    FAIL  needs formatting
  [2] line 22   FAIL  needs formatting

Result: FAIL — 2 of 2 table(s) need formatting
```

`md-table-fmt fmt examples/formatted.md --check --max-width 12` (exit `1` — the `비고` column is 17 wide):

```text
md-table-fmt fmt --check
  file   : examples/formatted.md
  tables : 2

  [1] line 5    FAIL  column 5 "비고" is 17 wide (max-width 12)
  [2] line 22   OK

Result: FAIL — 0 of 2 table(s) need formatting, 1 column(s) exceed --max-width 12
```

`md-table-fmt from-csv examples/data.csv --headers` → [`examples/from_csv.md`](examples/from_csv.md):

```markdown
| 상품          | 카테고리 | 가격  | 재고 | 비고             |
| ------------- | -------- | ----- | ---- | ---------------- |
| 노트북 거치대 | 액세서리 | 29000 | 120  | 알루미늄, 접이식 |
| 무선 키보드   | 입력기기 | 89000 | 15   | 한/영 \| 블루투스 |
| USB-C 허브    | 액세서리 | 45000 | 0    |                  |
```

`md-table-fmt from-json examples/data.json` → [`examples/from_json.md`](examples/from_json.md):

```markdown
| name         | role           | years | skills          | active | note        |
| ------------ | -------------- | ----- | --------------- | ------ | ----------- |
| 김태윤       | Bioinformatics | 10    | ["Python", "R"] | true   |             |
| Ada Lovelace | Analyst        | 7     | ["SQL"]         | false  |             |
| 이순신       | Reviewer       | 12    | []              | true   | 해양 \| 방어 |
```

`md-table-fmt to-json examples/formatted.md --table 0` → [`examples/to_json.json`](examples/to_json.json) (first record):

```json
[
  {
    "지점": "강남旗舰店",
    "매출(₩)": "1250000",
    "방문자수": "3,420",
    "성장률": "+12.5%",
    "비고": "리뉴얼 오픈"
  }
]
```

`md-table-fmt to-csv examples/formatted.md --table 0` → [`examples/to_csv.csv`](examples/to_csv.csv):

```csv
지점,매출(₩),방문자수,성장률,비고
강남旗舰店,1250000,"3,420",+12.5%,리뉴얼 오픈
마곡,987654,1200,-3.2%,신규
Seoul Forest,42,7,0%,`a|b` 코드
東京,300000,560,+1.0%,海外 | 이스케이프
```

All outputs are regenerated by [`examples/run_demo.sh`](examples/run_demo.sh).

## `fmt`

```
md-table-fmt fmt [FILE|-] [--write | --check | --output FILE] [--align-numbers] [--max-width N]
```

| Option | Meaning |
|---|---|
| `FILE` | Markdown file, or `-` for stdin (default: `-`) |
| *(no mode)* | print the formatted document to stdout |
| `--write` | rewrite `FILE` in place (needs a real file; unchanged files are not touched) |
| `--check` | never writes; prints a report and exits `1` when any table needs formatting or a column exceeds `--max-width` |
| `--output FILE` | write the formatted document to `FILE` |
| `--align-numbers` | right-align numeric columns whose delimiter was plain `---` (explicit `:---`, `:---:`, `---:` are kept) |
| `--max-width N` | maximum display width of a column (widest cell incl. header, minimum 3); exceeding it exits `1` and nothing is written |

### How formatting works

- **Display width** — `unicodedata.east_asian_width`: `W`/`F` characters count 2 columns, combining marks and zero-width
  characters count 0, everything else counts 1. An escaped pipe `\|` counts as one rendered `|`.
- **Table detection** — a line containing `|` followed by a delimiter row (`|---|:---:|---:|`, optionally without outer pipes)
  with the same number of cells. Tables inside fenced code blocks (```` ``` ```` / `~~~`, any fence length) are never touched.
- **Cells** — trimmed; `\|` never splits a cell; a `|` inside a `` `code span` `` stays inside the cell; rows with too few cells
  are padded with empty cells and rows with too many are truncated to the header width.
- **Alignment** — `:---` left, `:---:` center, `---:` right, `---` default (left). Padding is space-only; the delimiter row is
  stretched to the column width (minimum 3 dashes).
- **Output style** — every table is normalised to leading and trailing pipes, `| cell | cell |`.
- **Numbers** — `--align-numbers` detects columns where every non-empty body cell matches
  `[-+]?[$₩€£¥]?(digits with optional , groups)(.decimals)?%?` (e.g. `1,200`, `-3.2%`, `₩1,000`).
- **Line endings** — LF documents stay LF, CRLF documents stay CRLF; text outside tables is copied byte-for-byte.

## `from-csv`

```
md-table-fmt from-csv FILE|- [--delimiter CHAR] [--headers] [--output FILE]
```

| Option | Meaning |
|---|---|
| `--delimiter` | single character (default `,`); `tab` or `\t` for TSV |
| `--headers` | first CSV row becomes the table header; without it headers are `Column 1`, `Column 2`, ... |
| `--output FILE` | write to `FILE` instead of stdout |

RFC 4180-style quoting via an in-crate port of CPython's `csv` module (excel dialect: `"` quoting, doubled quotes, `\r\n`/`\n`/`\r` record breaks, embedded newlines kept). A UTF-8 BOM is stripped, fully empty rows are dropped, short rows are padded,
and pipes in cells are escaped (`|` → `\|`) while embedded newlines become `<br>`.

## `from-json`

```
md-table-fmt from-json FILE|- [--columns c1,c2] [--output FILE]
```

| Option | Meaning |
|---|---|
| `--columns` | comma-separated column names: picks and orders columns (missing keys become empty cells) |

Accepted shapes:

- **array of objects** — columns are the union of keys in first-appearance order (or `--columns`); nested arrays/objects are
  rendered as compact JSON, `null` as empty, booleans as `true`/`false`;
- **array of arrays** — columns `Column 1..N` or `--columns` (must match the column count);
- **array of scalars** — one column named `Value` (or the single `--columns` name);
- **object of equal-length arrays** — keys are columns, arrays are rows;
- **single object** — one row.

## `to-csv` / `to-json`

```
md-table-fmt to-csv  FILE|- [--table INDEX] [--output FILE]
md-table-fmt to-json FILE|- [--table INDEX] [--output FILE]
```

| Option | Meaning |
|---|---|
| `--table INDEX` | 0-based table index (default `0`; negative indexes count from the end) |
| `--output FILE` | write to `FILE` instead of stdout |

`to-csv` unescapes `\|` → `|` and quotes fields containing commas/quotes/newlines (LF line endings).
`to-json` emits a JSON array of objects keyed by header (`to-json` keeps every value as a string so `"007"` is not lost;
duplicate header names get ` (2)`, ` (3)` suffixes and an empty header becomes `Column N`).

## Exit codes

| Code | Meaning |
|---|---|
| `0` | ok — formatted/check passed, conversion succeeded |
| `1` | `fmt --check` found a misaligned table or a column wider than `--max-width`; `fmt` (format mode) found a `--max-width` violation (nothing written) |
| `2` | error — missing file, unreadable input, invalid JSON/CSV, empty input, bad `--table` index, invalid option, unwritable output |

## Benchmark (Python v0.1.0 vs Rust v0.2.0)

Warm median of 3 runs after one warm-up, stdout/stderr/exit code verified byte-identical on every case (same seed and
datasets under `work/rust-migration/scratch` during the migration; scripts kept with the migration notes). Datasets:
`docs_big.md` (2.0 MB, 1,500 tables × 8 cols × 12 rows + code fences), `table_big.md` (60,000 rows × 6 cols, 3.9 MB),
`data_big.csv` (150,000 rows × 8 cols, 12.2 MB), `data_big.json` (60,000 objects, 9.4 MB).

| Workload | Python v0.1.0 | Rust v0.2.0 | Speed-up |
|---|---:|---:|---:|
| `fmt docs_big.md` (2.0 MB, 1,500 tables) | 0.5146 s | 0.1391 s | **3.70×** |
| `fmt docs_big.md --align-numbers` | 0.5262 s | 0.1433 s | **3.67×** |
| `fmt docs_big.md --check` (exit 1) | 0.5009 s | 0.1434 s | **3.49×** |
| `fmt docs_big.md --check --max-width 16` (exit 1) | 0.5007 s | 0.1454 s | **3.44×** |
| `fmt table_big.md` (60,000 rows, 3.9 MB) | 1.1117 s | 0.3097 s | **3.59×** |
| `fmt table_big.md --align-numbers` | 1.0968 s | 0.3086 s | **3.55×** |
| `fmt table_big.md --check` (exit 1) | 1.1129 s | 0.3183 s | **3.50×** |
| `fmt table_big.md --align-numbers --output out.md` | 1.1540 s | 0.3375 s | **3.42×** |
| `from-csv data_big.csv --headers` (150,000 rows, 12.2 MB) | 4.2850 s | 1.2064 s | **3.55×** |
| `from-csv data_big.csv --headers --output out_csv.md` | 4.4193 s | 1.2383 s | **3.57×** |
| `from-json data_big.json` (60,000 objects, 9.4 MB) | 1.7755 s | 0.4341 s | **4.09×** |
| `from-json data_big.json --columns name,role,years,city,score` | 1.1380 s | 0.3168 s | **3.59×** |
| `to-csv table_big.md` (60,000 rows) | 0.4103 s | 0.1865 s | **2.20×** |
| `to-json table_big.md` (60,000 rows) | 0.6212 s | 0.2342 s | **2.65×** |
| `version` (process startup) | 0.0349 s | 0.0005 s | **69.12×** |

## Parity with v0.1.0

- A Python-vs-Rust parity harness (`parity_results_md_table_fmt.json`, kept with the migration notes) ran **670 cases**
  comparing stdout, stderr, exit code and every generated file: **670/670 byte-identical, 0 mismatches**. Cases cover the
  full argparse surface (help texts, `--version`, invalid choices, missing required arguments, mutually exclusive
  `--write/--check/--output`, invalid int values, ignored explicit flag arguments, unknown arguments, `--`), every
  subcommand on files/stdin/`--output`/`--write`/`--check`, CRLF/LF/BOM/no-trailing-newline documents, code fences
  (` ``` ` / `~~~`, longer fences, indented fences, unclosed fences), escaped pipes and code-span pipes, alignment
  markers, numeric-column detection (currencies, `%`, `1,200`, Unicode digits), ragged rows, malformed delimiter rows,
  CSV (quotes, embedded newlines, CRLF/lone CR, BOM, blank rows, `;` and tab delimiters), JSON shapes (objects, arrays,
  scalars, dict-of-lists, nested values, floats, NaN/Infinity, duplicate/empty headers, dotted column names) and 40 seeded
  fuzz documents × 6 invocations + 30 fuzz CSVs × 2 + 25 fuzz JSON documents.
- Display widths were additionally checked across **every Unicode code point** (U+0000–U+10FFFF, 5 chunks, 8.9 MB of
  one-column tables through the real CLI): **5/5 chunks byte-identical** (`parity_results_md_table_fmt_width.json`).
- In-crate CPython-compatible components: Unicode width tables generated from Python 3.12 `unicodedata` (UCD 15.0.0),
  JSON parser/serializer with `JSONDecodeError` positions, `repr(float)` and unbounded ints (`src/json.rs`), `csv.reader`/
  `csv.writer` port (excel dialect, `newline=""` record breaks; `src/csv.rs`), `str.strip`/`repr`/`splitlines`/
  `Path.read_text()` universal newlines (`src/pytext.rs`), and the `NUMERIC_RE`/`SETEXT`-style checks written without
  regex using the Unicode `Nd` digit table.
- Deliberate differences: long options must be spelled out in full — argparse's unambiguous-prefix abbreviation is not
  supported and is reported as `unrecognized arguments`; invalid UTF-8 on stdin is reported as
  `md-table-fmt: error: stdin: not valid UTF-8 text` (Python 3.12 passes raw bytes through via `surrogateescape`).
- CLI input newlines match v0.1.0 exactly: files are read with `Path.read_text()` universal newlines (CRLF/CR → LF),
  while stdin is read verbatim (Python's `sys.stdin.read()` does not translate CRLF), and CRLF detection inside
  `format_document` is exercised by the library tests.

## CI

A ready-to-use GitHub Actions workflow lives at [`ci/ci.yml`](ci/ci.yml) (Rust: `cargo fmt --check`, `clippy -D warnings`,
`cargo test`, release build, CLI exit-code smoke tests, example dogfood diff, static x86_64-musl build + artifact).
GitHub Apps without `workflows` permission cannot push `.github/workflows/`, so copy it from the GitHub web UI:

```bash
mkdir -p .github/workflows && cp ci/ci.yml .github/workflows/ci.yml
```

Then gate your docs with:

```yaml
- run: md-table-fmt fmt README.md docs/report.md --check
```

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked        # 113 tests (78 unit + 27 CLI integration + 8 example dogfood)
cargo build --release
bash examples/run_demo.sh  # regenerate the committed example outputs (uses target/release binary by default)
```

## How this project is tested

- Width: East Asian wide/full-width = 2, combining marks & format characters = 0, escaped pipe = 1 column, plus the
  full-codepoint CLI parity check against Python's `unicodedata`.
- Table parsing: optional outer pipes, escaped pipes (`\|`, `\\|`), code spans (matching backtick-run length),
  fenced code blocks of any fence length, alignment markers, ragged rows padded/truncated, numeric-column detection.
- Formatting: left/center/right/default padding, minimum width 3, delimiter row stretching, `--align-numbers` respecting
  explicit alignment, idempotence, LF/CRLF/no-trailing-newline preservation, byte-for-byte text outside tables.
- Conversions: CSV quoting/BOM/blank rows/ragged rows/delimiters (`,` `;` tab), JSON object/array/scalar/dict-of-lists
  shapes, nested values, `--columns`, duplicate/empty header handling, round-trips.
- CLI (real binary): exit codes (`0`/`1`/`2`), `--check` report and `--max-width`, `--write`/`--output`/stdin, unwritable
  output, invalid UTF-8 file, argparse error texts.
- Dogfood: the committed `examples/formatted.md`, `from_csv.md`, `from_json.md`, `to_json.json` and `to_csv.csv` must match
  fresh runs byte-for-byte, and `examples/run_demo.sh` must succeed.

## License

MIT — see [LICENSE](LICENSE).
