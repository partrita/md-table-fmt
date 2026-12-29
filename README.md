# md-table-fmt

[![CI](https://github.com/partrita/md-table-fmt/actions/workflows/ci.yml/badge.svg)](https://github.com/partrita/md-table-fmt/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/partrita/md-table-fmt?color=blue)](https://github.com/partrita/md-table-fmt/releases)
[![Python 3.10+](https://img.shields.io/badge/python-3.10%2B-3776AB.svg?logo=python&logoColor=white)](pyproject.toml)
[![dependencies: none](https://img.shields.io/badge/dependencies-none-brightgreen.svg)](pyproject.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow.svg)](LICENSE)

**Align Markdown tables so Hangul, Chinese and Japanese text actually line up — then convert CSV/JSON to tables and back, from one zero-dependency CLI.**

`md-table-fmt` is a zero-dependency Python 3.10+ CLI for pipe Markdown tables:

- **`fmt`** — re-align every pipe table outside code fences with exact display widths computed from
  `unicodedata.east_asian_width` (한글/漢字/カナ full-width = 2 columns, combining marks = 0).
  Alignment markers (`:---`, `:---:`, `---:`) are preserved; `--align-numbers` right-aligns numeric columns;
  `--check` fails CI when a table is not aligned or a column exceeds `--max-width N`.
- **`from-csv`** — CSV/TSV → aligned Markdown table (quoted fields, commas, pipes escaped, newlines → `<br>`).
- **`from-json`** — array of objects / arrays / scalars / dict-of-lists → aligned Markdown table, `--columns` to pick and order columns.
- **`to-csv` / `to-json`** — pick the Nth table (`--table INDEX`) and export CSV or a JSON array of objects.

- **Zero runtime dependencies** — Python 3.10+ standard library only
- **CJK-width aware** — `한글`, `東京`, `旗舰店`, full-width punctuation count as 2 columns
- **Code-aware** — tables inside ```` ``` ```` / `~~~` fences are untouched; `\|` never splits a cell; pipes inside `` `code spans` `` stay in the cell
- **Idempotent** — running `fmt` twice is a no-op, so `git diff --exit-code` works as a CI dogfood test
- **CI-ready** — `0` ok · `1` `--check` mismatch / width exceeded · `2` error

## Install

No install needed — run straight from git with [`uvx`](https://docs.astral.sh/uv/):

```bash
uvx --from git+https://github.com/partrita/md-table-fmt \
  md-table-fmt fmt README.md --check
```

Or install it:

```bash
pip install git+https://github.com/partrita/md-table-fmt
# PyPI release is planned — until then install from git (or clone + pip install -e .)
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

RFC 4180-style quoting via Python's `csv` module. A UTF-8 BOM is stripped, fully empty rows are dropped, short rows are padded,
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

## CI

A ready-to-use GitHub Actions workflow lives at [`ci/ci.yml`](ci/ci.yml) (Python 3.10–3.13, `ruff`, `pytest`, demo diff, build).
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
uv venv && uv pip install -e ".[dev]"
pytest            # test suite
ruff check .      # lint
bash examples/run_demo.sh   # regenerate the committed example outputs
uv build          # wheel + sdist
```

## License

MIT — see [LICENSE](LICENSE).
