"""Parse, align and check pipe Markdown tables.

* Tables are recognised outside fenced code blocks (```` ``` ```` / ``~~~``).
* Escaped pipes ``\\|`` never split a cell; pipes inside inline code spans are kept in the cell.
* Alignment markers (``:---``, ``:---:``, ``---:``) are preserved; ``--align-numbers`` right-aligns
  numeric columns whose alignment was left unspecified (``---``).
* Character widths are computed with ``unicodedata.east_asian_width`` so Hangul / CJK / full-width
  characters count as two columns.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from .width import cell_width

DELIM_CELL_RE = re.compile(r"^:?-+:?$")
FENCE_OPEN_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
NUMERIC_RE = re.compile(r"^[-+]?[$₩€£¥]?(?:\d{1,3}(?:,\d{3})*|\d+)(?:\.\d+)?%?$")

MIN_COL_WIDTH = 3

ALIGNMENTS = ("left", "center", "right", "none")


@dataclass
class Table:
    start_line: int  # 0-based index of the header line
    end_line: int  # exclusive
    header: list[str]
    alignments: list[str]
    rows: list[list[str]] = field(default_factory=list)

    @property
    def ncols(self) -> int:
        return len(self.header)


def _is_escaped(s: str, idx: int) -> bool:
    backslashes = 0
    i = idx - 1
    while i >= 0 and s[i] == "\\":
        backslashes += 1
        i -= 1
    return backslashes % 2 == 1


def split_row(line: str) -> list[str]:
    """Split a pipe table row into trimmed cells.

    Handles escaped pipes (``\\|``), inline code spans (a ``|`` inside backticks does not split),
    and optional leading/trailing pipes.
    """
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not _is_escaped(s, len(s) - 1):
        s = s[:-1]

    cells: list[str] = []
    buf: list[str] = []
    i = 0
    n = len(s)
    while i < n:
        ch = s[i]
        if ch == "\\":
            j = i
            while j < n and s[j] == "\\":
                j += 1
            run = j - i
            if j < n and s[j] == "|" and run % 2 == 1:
                # the last backslash escapes the pipe; earlier pairs are literal backslashes
                buf.append("\\" * (run - 1))
                buf.append("\\|")
                i = j + 1
                continue
            buf.append("\\" * run)
            i = j
            continue
        if ch == "`":
            j = i
            while j < n and s[j] == "`":
                j += 1
            ticks = j - i
            k = j
            close = -1
            while k < n:
                if s[k] == "`":
                    m = k
                    while m < n and s[m] == "`":
                        m += 1
                    if m - k == ticks:
                        close = m
                        break
                    k = m
                    continue
                k += 1
            if close != -1:
                buf.append(s[i:close])
                i = close
                continue
            buf.append(s[i:j])
            i = j
            continue
        if ch == "|":
            cells.append("".join(buf).strip())
            buf = []
            i += 1
            continue
        buf.append(ch)
        i += 1
    cells.append("".join(buf).strip())
    return cells


def alignment_from_cell(cell: str) -> str:
    c = cell.strip()
    left = c.startswith(":")
    right = c.endswith(":")
    if left and right:
        return "center"
    if right:
        return "right"
    if left:
        return "left"
    return "none"


def is_delimiter_row(line: str) -> bool:
    s = line.strip()
    if "|" not in s or "-" not in s:
        return False
    cells = split_row(s)
    if not cells:
        return False
    return all(DELIM_CELL_RE.match(c) for c in cells)


def _normalize_row(cells: list[str], ncols: int) -> list[str]:
    if len(cells) < ncols:
        return cells + [""] * (ncols - len(cells))
    return cells[:ncols]


def parse_tables(text: str) -> list[Table]:
    """Return every pipe table found outside fenced code blocks."""
    lines = text.split("\n")
    tables: list[Table] = []
    in_fence = False
    fence_char = ""
    fence_len = 0
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i]
        if in_fence:
            stripped = line.strip()
            if stripped.startswith(fence_char * fence_len) and set(stripped) == {fence_char}:
                in_fence = False
            i += 1
            continue
        fence_match = FENCE_OPEN_RE.match(line)
        if fence_match:
            marker = fence_match.group(1)
            in_fence = True
            fence_char = marker[0]
            fence_len = len(marker)
            i += 1
            continue
        if (
            "|" in line
            and i + 1 < n
            and is_delimiter_row(lines[i + 1])
        ):
            header = split_row(line)
            delim_cells = split_row(lines[i + 1])
            if len(header) == len(delim_cells) and len(header) > 0:
                ncols = len(header)
                alignments = [alignment_from_cell(c) for c in delim_cells]
                rows: list[list[str]] = []
                j = i + 2
                while j < n:
                    body = lines[j]
                    stripped = body.strip()
                    if not stripped or "|" not in body or FENCE_OPEN_RE.match(body):
                        break
                    rows.append(_normalize_row(split_row(body), ncols))
                    j += 1
                tables.append(Table(i, j, header, alignments, rows))
                i = j
                continue
        i += 1
    return tables


def column_is_numeric(rows: list[list[str]], col: int) -> bool:
    values = [row[col].strip() for row in rows if col < len(row) and row[col].strip()]
    if not values:
        return False
    return all(NUMERIC_RE.match(v) for v in values)


def effective_alignments(table: Table, align_numbers: bool = False) -> list[str]:
    aligns = list(table.alignments)
    if align_numbers:
        for col in range(table.ncols):
            if aligns[col] == "none" and column_is_numeric(table.rows, col):
                aligns[col] = "right"
    return aligns


def _delimiter_segment(alignment: str, width: int) -> str:
    if alignment == "left":
        return ":" + "-" * (width - 1)
    if alignment == "right":
        return "-" * (width - 1) + ":"
    if alignment == "center":
        return ":" + "-" * (width - 2) + ":"
    return "-" * width


def pad_cell(cell: str, width: int, alignment: str) -> str:
    gap = width - cell_width(cell)
    if gap <= 0:
        return cell
    if alignment == "right":
        return " " * gap + cell
    if alignment == "center":
        left = gap // 2
        return " " * left + cell + " " * (gap - left)
    return cell + " " * gap


def format_table(
    table: Table, align_numbers: bool = False
) -> tuple[list[str], list[int], list[str]]:
    """Return (formatted lines, column widths, effective alignments)."""
    aligns = effective_alignments(table, align_numbers)
    widths: list[int] = []
    for col in range(table.ncols):
        width = cell_width(table.header[col])
        for row in table.rows:
            width = max(width, cell_width(row[col]))
        widths.append(max(MIN_COL_WIDTH, width))

    def render(cells: list[str]) -> str:
        return (
            "| "
            + " | ".join(pad_cell(cells[col], widths[col], aligns[col]) for col in range(table.ncols))
            + " |"
        )

    lines = [render(table.header)]
    lines.append("| " + " | ".join(_delimiter_segment(aligns[c], widths[c]) for c in range(table.ncols)) + " |")
    for row in table.rows:
        lines.append(render(row))
    return lines, widths, aligns


@dataclass
class TableFormatInfo:
    number: int  # 1-based
    start_line: int  # 0-based index of the header line in the source
    end_line: int  # exclusive
    header: list[str]
    lines: list[str]
    widths: list[int]
    aligns: list[str]
    changed: bool


@dataclass
class FormattedDocument:
    text: str
    tables: int
    table_infos: list[TableFormatInfo] = field(default_factory=list)

    @property
    def changed_tables(self) -> int:
        return sum(1 for info in self.table_infos if info.changed)


def format_document(text: str, align_numbers: bool = False) -> FormattedDocument:
    """Format every table in a Markdown document; everything else is copied verbatim."""
    crlf = "\r\n" in text
    if crlf:
        text = text.replace("\r\n", "\n")
    trailing_newline = text.endswith("\n")
    lines = text.split("\n")
    if trailing_newline:
        lines = lines[:-1]
    tables = parse_tables("\n".join(lines))
    out_lines: list[str] = []
    infos: list[TableFormatInfo] = []
    pos = 0
    for number, table in enumerate(tables, start=1):
        out_lines.extend(lines[pos : table.start_line])
        formatted, widths, aligns = format_table(table, align_numbers=align_numbers)
        original = lines[table.start_line : table.end_line]
        infos.append(
            TableFormatInfo(
                number=number,
                start_line=table.start_line,
                end_line=table.end_line,
                header=list(table.header),
                lines=formatted,
                widths=widths,
                aligns=aligns,
                changed=formatted != original,
            )
        )
        out_lines.extend(formatted)
        pos = table.end_line
    out_lines.extend(lines[pos:])
    new_text = "\n".join(out_lines)
    if trailing_newline:
        new_text += "\n"
    if crlf:
        new_text = new_text.replace("\n", "\r\n")
    return FormattedDocument(text=new_text, tables=len(tables), table_infos=infos)


@dataclass
class WidthViolation:
    table: int  # 1-based table number
    column: int  # 1-based column number
    header: str
    width: int
    max_width: int


def find_width_violations(
    document: FormattedDocument, max_width: int | None
) -> list[WidthViolation]:
    if max_width is None:
        return []
    violations: list[WidthViolation] = []
    for info in document.table_infos:
        for col, width in enumerate(info.widths):
            if width > max_width:
                violations.append(
                    WidthViolation(
                        table=info.number,
                        column=col + 1,
                        header=info.header[col] if col < len(info.header) else "",
                        width=width,
                        max_width=max_width,
                    )
                )
    return violations


@dataclass
class CheckReport:
    file: str
    tables: int
    table_infos: list[TableFormatInfo]
    width_violations: list[WidthViolation]
    max_width: int | None

    @property
    def failed_tables(self) -> list[TableFormatInfo]:
        return [info for info in self.table_infos if info.changed]

    @property
    def passed(self) -> bool:
        return not self.failed_tables and not self.width_violations


def check_document(
    text: str, file_label: str, align_numbers: bool = False, max_width: int | None = None
) -> CheckReport:
    document = format_document(text, align_numbers=align_numbers)
    violations = find_width_violations(document, max_width)
    return CheckReport(
        file=file_label,
        tables=document.tables,
        table_infos=document.table_infos,
        width_violations=violations,
        max_width=max_width,
    )


def render_check_report(report: CheckReport) -> str:
    lines = [
        "md-table-fmt fmt --check",
        f"  file   : {report.file}",
        f"  tables : {report.tables}",
        "",
    ]
    violations_by_table: dict[int, list[WidthViolation]] = {}
    for violation in report.width_violations:
        violations_by_table.setdefault(violation.table, []).append(violation)
    if not report.table_infos:
        lines.append("  (no pipe tables found)")
    for info in report.table_infos:
        notes: list[str] = []
        if info.changed:
            notes.append("needs formatting")
        for violation in violations_by_table.get(info.number, []):
            notes.append(
                f'column {violation.column} "{violation.header}" is {violation.width} wide '
                f"(max-width {violation.max_width})"
            )
        status = "FAIL" if notes else "OK"
        detail = "; ".join(notes)
        line = f"  [{info.number}] line {info.start_line + 1:<4} {status}"
        if detail:
            line += f"  {detail}"
        lines.append(line)
    lines.append("")
    if report.passed:
        suffix = ""
        if report.max_width is not None:
            suffix = f", --max-width {report.max_width} satisfied"
        lines.append(f"Result: OK — {report.tables} table(s) formatted{suffix}")
    else:
        parts: list[str] = []
        if report.failed_tables:
            parts.append(
                f"{len(report.failed_tables)} of {report.tables} table(s) need formatting"
            )
        else:
            parts.append(f"0 of {report.tables} table(s) need formatting")
        if report.width_violations:
            parts.append(
                f"{len(report.width_violations)} column(s) exceed --max-width {report.max_width}"
            )
        lines.append("Result: FAIL — " + ", ".join(parts))
    return "\n".join(lines) + "\n"
