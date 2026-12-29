"""Command line interface for md-table-fmt."""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence
from pathlib import Path

from . import __version__
from .convert import (
    csv_to_markdown,
    json_to_markdown,
    parse_columns_arg,
    parse_delimiter,
    select_table,
    table_to_csv,
    table_to_json,
)
from .errors import TableFmtError
from .table import (
    check_document,
    find_width_violations,
    format_document,
    parse_tables,
    render_check_report,
)

PROG = "md-table-fmt"


def _read_input(path: str | None) -> str:
    if path is None or path == "-":
        return sys.stdin.read()
    p = Path(path)
    if not p.exists():
        raise TableFmtError(f"file not found: {path}")
    if p.is_dir():
        raise TableFmtError(f"not a file: {path}")
    try:
        return p.read_text(encoding="utf-8")
    except UnicodeDecodeError as exc:
        raise TableFmtError(f"{path}: not valid UTF-8 text") from exc
    except OSError as exc:
        raise TableFmtError(f"cannot read {path}: {exc.strerror or exc}") from exc


def _write_output(path: str, text: str) -> None:
    p = Path(path)
    try:
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")
    except OSError as exc:
        raise TableFmtError(f"cannot write {path}: {exc.strerror or exc}") from exc


def _emit(text: str, output: str | None, label: str) -> None:
    if output:
        _write_output(output, text)
        print(f"{PROG}: wrote {output} ({label})", file=sys.stderr)
    else:
        sys.stdout.write(text)


def _cmd_fmt(args: argparse.Namespace) -> int:
    if args.max_width is not None and args.max_width < 1:
        raise TableFmtError("--max-width must be a positive integer")
    text = _read_input(args.file)
    label = "-" if args.file in (None, "-") else args.file

    if args.check:
        report = check_document(text, label, align_numbers=args.align_numbers, max_width=args.max_width)
        sys.stdout.write(render_check_report(report))
        return 0 if report.passed else 1

    document = format_document(text, align_numbers=args.align_numbers)
    violations = find_width_violations(document, args.max_width)
    if violations:
        details = "; ".join(
            f'table {v.table} column {v.column} "{v.header}" is {v.width} wide' for v in violations
        )
        print(
            f"{PROG}: error: --max-width {args.max_width} exceeded: {details}; nothing was written",
            file=sys.stderr,
        )
        return 1

    if args.write:
        if args.file in (None, "-"):
            raise TableFmtError("--write needs a file path (cannot write to stdin)")
        if document.text == text:
            print(
                f"{PROG}: {label} is already formatted ({document.tables} table(s))",
                file=sys.stderr,
            )
            return 0
        _write_output(args.file, document.text)
        print(
            f"{PROG}: wrote {label} "
            f"({document.changed_tables} of {document.tables} table(s) reformatted)",
            file=sys.stderr,
        )
        return 0

    if args.output:
        _write_output(args.output, document.text)
        print(
            f"{PROG}: wrote {args.output} ({document.tables} table(s) formatted)",
            file=sys.stderr,
        )
        return 0

    sys.stdout.write(document.text)
    return 0


def _cmd_from_csv(args: argparse.Namespace) -> int:
    text = _read_input(args.file)
    delimiter = parse_delimiter(args.delimiter)
    markdown = csv_to_markdown(text, delimiter=delimiter, headers=args.headers)
    rows = max(markdown.count("\n") - 2, 0)
    _emit(markdown, args.output, f"from-csv, {rows} row(s)")
    return 0


def _cmd_from_json(args: argparse.Namespace) -> int:
    text = _read_input(args.file)
    columns = parse_columns_arg(args.columns)
    markdown = json_to_markdown(text, columns=columns)
    rows = max(markdown.count("\n") - 2, 0)
    _emit(markdown, args.output, f"from-json, {rows} row(s)")
    return 0


def _cmd_to_csv(args: argparse.Namespace) -> int:
    text = _read_input(args.file)
    tables = parse_tables(text)
    table = select_table(tables, args.table)
    csv_text = table_to_csv(table)
    _emit(csv_text, args.output, f"table {args.table}, {len(table.rows)} row(s)")
    return 0


def _cmd_to_json(args: argparse.Namespace) -> int:
    text = _read_input(args.file)
    tables = parse_tables(text)
    table = select_table(tables, args.table)
    json_text = table_to_json(table)
    _emit(json_text, args.output, f"table {args.table}, {len(table.rows)} row(s)")
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog=PROG,
        description=(
            "Align pipe Markdown tables with exact Hangul/CJK display widths, convert between "
            "CSV/JSON and Markdown tables, and check table layout in CI. Zero dependencies."
        ),
    )
    parser.add_argument("--version", action="version", version=f"%(prog)s {__version__}")
    sub = parser.add_subparsers(dest="command", metavar="COMMAND")

    p_fmt = sub.add_parser(
        "fmt",
        help="format (align) pipe tables in a Markdown file",
        description=(
            "Re-align every pipe table outside code fences. Without --write/--check/--output the "
            "formatted document is printed to stdout. --check never writes; it exits 1 when a "
            "table is not aligned or a column exceeds --max-width."
        ),
    )
    p_fmt.add_argument("file", nargs="?", default="-", metavar="FILE", help="Markdown file or - for stdin (default: -)")
    mode = p_fmt.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="rewrite FILE in place")
    mode.add_argument("--check", action="store_true", help="report unformatted tables / width violations; exit 1 on failure")
    mode.add_argument("--output", metavar="FILE", help="write the formatted document to FILE")
    p_fmt.add_argument(
        "--align-numbers",
        action="store_true",
        help="right-align numeric columns whose alignment was not specified (---)",
    )
    p_fmt.add_argument(
        "--max-width", type=int, metavar="N", help="maximum display width of any column (exit 1 when exceeded)"
    )
    p_fmt.set_defaults(func=_cmd_fmt)

    p_csv = sub.add_parser("from-csv", help="convert CSV to a formatted Markdown table")
    p_csv.add_argument("file", metavar="FILE", help="CSV file or - for stdin")
    p_csv.add_argument("--delimiter", default=",", metavar="CHAR", help="field delimiter (default: , ; tab or \\t for TSV)")
    p_csv.add_argument("--headers", action="store_true", help="use the first CSV row as the table header")
    p_csv.add_argument("--output", metavar="FILE", help="write to FILE instead of stdout")
    p_csv.set_defaults(func=_cmd_from_csv)

    p_json = sub.add_parser("from-json", help="convert JSON rows to a formatted Markdown table")
    p_json.add_argument("file", metavar="FILE", help="JSON file or - for stdin")
    p_json.add_argument("--columns", metavar="c1,c2", help="column names / order to keep")
    p_json.add_argument("--output", metavar="FILE", help="write to FILE instead of stdout")
    p_json.set_defaults(func=_cmd_from_json)

    p_to_csv = sub.add_parser("to-csv", help="convert a Markdown table to CSV")
    p_to_csv.add_argument("file", metavar="FILE", help="Markdown file or - for stdin")
    p_to_csv.add_argument("--table", type=int, default=0, metavar="INDEX", help="0-based table index (default: 0)")
    p_to_csv.add_argument("--output", metavar="FILE", help="write to FILE instead of stdout")
    p_to_csv.set_defaults(func=_cmd_to_csv)

    p_to_json = sub.add_parser("to-json", help="convert a Markdown table to a JSON array of objects")
    p_to_json.add_argument("file", metavar="FILE", help="Markdown file or - for stdin")
    p_to_json.add_argument("--table", type=int, default=0, metavar="INDEX", help="0-based table index (default: 0)")
    p_to_json.add_argument("--output", metavar="FILE", help="write to FILE instead of stdout")
    p_to_json.set_defaults(func=_cmd_to_json)

    sub.add_parser("version", help="print the version and exit")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command == "version":
        print(f"{PROG} {__version__}")
        return 0
    if not hasattr(args, "func"):
        parser.print_help(sys.stderr)
        return 2
    try:
        return int(args.func(args))
    except TableFmtError as exc:
        print(f"{PROG}: error: {exc}", file=sys.stderr)
        return 2
    except OSError as exc:
        print(f"{PROG}: error: {exc.strerror or exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
