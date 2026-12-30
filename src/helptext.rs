//! Verbatim argparse help and usage texts (generated from the v0.1.0 baseline at COLUMNS=80).

pub const TOP_HELP: &str = r##"usage: md-table-fmt [-h] [--version] COMMAND ...

Align pipe Markdown tables with exact Hangul/CJK display widths, convert
between CSV/JSON and Markdown tables, and check table layout in CI. Zero
dependencies.

positional arguments:
  COMMAND
    fmt        format (align) pipe tables in a Markdown file
    from-csv   convert CSV to a formatted Markdown table
    from-json  convert JSON rows to a formatted Markdown table
    to-csv     convert a Markdown table to CSV
    to-json    convert a Markdown table to a JSON array of objects
    version    print the version and exit

options:
  -h, --help   show this help message and exit
  --version    show program's version number and exit
"##;

pub const TOP_USAGE: &str = r##"usage: md-table-fmt [-h] [--version] COMMAND ...
"##;

pub const FMT_HELP: &str = r##"usage: md-table-fmt fmt [-h] [--write | --check | --output FILE]
                        [--align-numbers] [--max-width N]
                        [FILE]

Re-align every pipe table outside code fences. Without
--write/--check/--output the formatted document is printed to stdout. --check
never writes; it exits 1 when a table is not aligned or a column exceeds
--max-width.

positional arguments:
  FILE             Markdown file or - for stdin (default: -)

options:
  -h, --help       show this help message and exit
  --write          rewrite FILE in place
  --check          report unformatted tables / width violations; exit 1 on
                   failure
  --output FILE    write the formatted document to FILE
  --align-numbers  right-align numeric columns whose alignment was not
                   specified (---)
  --max-width N    maximum display width of any column (exit 1 when exceeded)
"##;

pub const FMT_USAGE: &str = r##"usage: md-table-fmt fmt [-h] [--write | --check | --output FILE]
                        [--align-numbers] [--max-width N]
                        [FILE]
"##;

pub const FROM_CSV_HELP: &str = r##"usage: md-table-fmt from-csv [-h] [--delimiter CHAR] [--headers]
                             [--output FILE]
                             FILE

positional arguments:
  FILE              CSV file or - for stdin

options:
  -h, --help        show this help message and exit
  --delimiter CHAR  field delimiter (default: , ; tab or \t for TSV)
  --headers         use the first CSV row as the table header
  --output FILE     write to FILE instead of stdout
"##;

pub const FROM_CSV_USAGE: &str = r##"usage: md-table-fmt from-csv [-h] [--delimiter CHAR] [--headers]
                             [--output FILE]
                             FILE
"##;

pub const FROM_JSON_HELP: &str = r##"usage: md-table-fmt from-json [-h] [--columns c1,c2] [--output FILE] FILE

positional arguments:
  FILE             JSON file or - for stdin

options:
  -h, --help       show this help message and exit
  --columns c1,c2  column names / order to keep
  --output FILE    write to FILE instead of stdout
"##;

pub const FROM_JSON_USAGE: &str = r##"usage: md-table-fmt from-json [-h] [--columns c1,c2] [--output FILE] FILE
"##;

pub const TO_CSV_HELP: &str = r##"usage: md-table-fmt to-csv [-h] [--table INDEX] [--output FILE] FILE

positional arguments:
  FILE           Markdown file or - for stdin

options:
  -h, --help     show this help message and exit
  --table INDEX  0-based table index (default: 0)
  --output FILE  write to FILE instead of stdout
"##;

pub const TO_CSV_USAGE: &str = r##"usage: md-table-fmt to-csv [-h] [--table INDEX] [--output FILE] FILE
"##;

pub const TO_JSON_HELP: &str = r##"usage: md-table-fmt to-json [-h] [--table INDEX] [--output FILE] FILE

positional arguments:
  FILE           Markdown file or - for stdin

options:
  -h, --help     show this help message and exit
  --table INDEX  0-based table index (default: 0)
  --output FILE  write to FILE instead of stdout
"##;

pub const TO_JSON_USAGE: &str = r##"usage: md-table-fmt to-json [-h] [--table INDEX] [--output FILE] FILE
"##;

pub const VERSION_HELP: &str = r##"usage: md-table-fmt version [-h]

options:
  -h, --help  show this help message and exit
"##;

pub const VERSION_USAGE: &str = r##"usage: md-table-fmt version [-h]
"##;
