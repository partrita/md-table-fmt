"""Convert between CSV / JSON and Markdown pipe tables."""

from __future__ import annotations

import csv
import io
import json
from typing import Any

from .errors import TableFmtError
from .table import Table, format_table


def escape_cell(value: str) -> str:
    """Make a value safe for a Markdown table cell: newlines to <br>, pipes escaped."""
    text = value.strip()
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    text = text.replace("\n", "<br>")
    text = text.replace("|", "\\|")
    return text


def unescape_cell(cell: str) -> str:
    return cell.replace("\\|", "|")


def table_from_rows(
    header: list[str], rows: list[list[str]], alignments: list[str] | None = None
) -> str:
    ncols = len(header)
    escaped_header = [escape_cell(h) for h in header]
    normalized: list[list[str]] = []
    for row in rows:
        cells = [escape_cell(c) for c in row]
        if len(cells) < ncols:
            cells += [""] * (ncols - len(cells))
        normalized.append(cells[:ncols])
    aligns = alignments or ["none"] * ncols
    table = Table(0, 0, escaped_header, aligns, normalized)
    lines, _, _ = format_table(table, align_numbers=False)
    return "\n".join(lines) + "\n"


def parse_delimiter(raw: str) -> str:
    value = raw
    if value.lower() == "tab":
        value = "\t"
    elif value == "\\t":
        value = "\t"
    if len(value) != 1:
        raise TableFmtError(f"--delimiter must be a single character (got {raw!r})")
    return value


def csv_to_markdown(text: str, delimiter: str = ",", headers: bool = False) -> str:
    if text.startswith("\ufeff"):
        text = text[1:]
    reader = csv.reader(io.StringIO(text, newline=""), delimiter=delimiter)
    try:
        rows = [list(row) for row in reader]
    except csv.Error as exc:
        raise TableFmtError(f"invalid CSV: {exc}") from exc
    rows = [row for row in rows if any(cell.strip() for cell in row)]
    if not rows:
        raise TableFmtError("no CSV rows found")
    ncols = max(len(row) for row in rows)
    if headers:
        header = list(rows[0])
        data = rows[1:]
    else:
        header = []
        data = rows
    if len(header) < ncols:
        header += [f"Column {i}" for i in range(len(header) + 1, ncols + 1)]
    header = header[:ncols]
    padded = [list(row) + [""] * (ncols - len(row)) for row in data]
    return table_from_rows(header, padded)


def _json_value(value: Any) -> str:
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return str(value)
    if isinstance(value, str):
        return value
    return json.dumps(value, ensure_ascii=False, separators=(", ", ": "))


def parse_columns_arg(raw: str | None) -> list[str] | None:
    if raw is None:
        return None
    columns = [part.strip() for part in raw.split(",")]
    if not columns or any(not part for part in columns):
        raise TableFmtError("--columns must be a comma-separated list of non-empty names")
    return columns


def _json_shape_to_rows(data: Any, columns: list[str] | None) -> tuple[list[str], list[list[str]]]:
    if isinstance(data, list):
        if not data:
            raise TableFmtError("no rows to convert (empty JSON array)")
        if all(isinstance(item, dict) for item in data):
            if columns:
                header = list(columns)
            else:
                header = []
                for item in data:
                    for key in item:
                        if key not in header:
                            header.append(key)
                if not header:
                    raise TableFmtError("JSON objects have no keys to use as columns")
            rows = [[_json_value(item.get(col)) for col in header] for item in data]
            return header, rows
        if all(isinstance(item, list) for item in data):
            ncols = max(len(row) for row in data)
            header = list(columns) if columns else [f"Column {i}" for i in range(1, ncols + 1)]
            if len(header) != ncols:
                raise TableFmtError(
                    f"--columns has {len(header)} name(s) but the data has {ncols} column(s)"
                )
            rows = [[_json_value(v) for v in row] + [""] * (ncols - len(row)) for row in data]
            return header, rows
        if columns and len(columns) != 1:
            raise TableFmtError("--columns must name exactly one column for a list of scalars")
        header = [columns[0]] if columns else ["Value"]
        rows = [[_json_value(item)] for item in data]
        return header, rows
    if isinstance(data, dict):
        if data and all(isinstance(v, list) for v in data.values()):
            lengths = {len(v) for v in data.values()}
            if len(lengths) == 1:
                n = next(iter(lengths))
                header = list(columns) if columns else list(data.keys())
                rows = []
                for i in range(n):
                    row: list[str] = []
                    for col in header:
                        values = data.get(col)
                        row.append(_json_value(values[i]) if isinstance(values, list) and i < len(values) else "")
                    rows.append(row)
                return header, rows
        header = list(columns) if columns else list(data.keys())
        if not header:
            raise TableFmtError("JSON object has no keys to use as columns")
        rows = [[_json_value(data.get(col)) for col in header]]
        return header, rows
    raise TableFmtError(
        "unsupported JSON shape: expected an array of objects, an array of arrays, or an object"
    )


def json_to_markdown(text: str, columns: list[str] | None = None) -> str:
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        raise TableFmtError(f"invalid JSON: {exc.msg} (line {exc.lineno}, column {exc.colno})") from exc
    header, rows = _json_shape_to_rows(data, columns)
    return table_from_rows(header, rows)


def select_table(tables: list[Table], index: int) -> Table:
    if not tables:
        raise TableFmtError("no pipe table found in the input")
    count = len(tables)
    if index < -count or index >= count:
        raise TableFmtError(f"--table {index} is out of range: found {count} table(s) (0-based index)")
    return tables[index]


def table_to_csv(table: Table) -> str:
    out = io.StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow([unescape_cell(c) for c in table.header])
    for row in table.rows:
        writer.writerow([unescape_cell(c) for c in row])
    return out.getvalue()


def table_to_json(table: Table) -> str:
    headers: list[str] = []
    counts: dict[str, int] = {}
    for i, name in enumerate(table.header):
        base = unescape_cell(name).strip() or f"Column {i + 1}"
        counts[base] = counts.get(base, 0) + 1
        if counts[base] == 1:
            headers.append(base)
        else:
            headers.append(f"{base} ({counts[base]})")
    records = [
        {headers[i]: unescape_cell(row[i]) for i in range(len(headers))} for row in table.rows
    ]
    return json.dumps(records, ensure_ascii=False, indent=2) + "\n"
