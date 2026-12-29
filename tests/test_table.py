from md_table_fmt.table import (
    alignment_from_cell,
    check_document,
    column_is_numeric,
    format_document,
    format_table,
    is_delimiter_row,
    parse_tables,
    render_check_report,
    split_row,
)
from md_table_fmt.width import cell_width


def test_split_row_basic_and_optional_pipes():
    assert split_row("| a | b |") == ["a", "b"]
    assert split_row("a | b") == ["a", "b"]
    assert split_row("| a | b") == ["a", "b"]
    assert split_row("a | b |") == ["a", "b"]
    assert split_row("|  a  |   b |  ") == ["a", "b"]
    assert split_row("| | x |") == ["", "x"]
    assert split_row("|") == [""]


def test_split_row_escaped_pipe_and_backslash():
    assert split_row(r"| a \| b | c |") == [r"a \| b", "c"]
    # an escaped backslash right before a pipe: the pipe still splits
    assert split_row(r"| a \\| b |") == [r"a \\", "b"]
    assert split_row(r"| 海外 \| 이스케이프 |") == [r"海外 \| 이스케이프"]


def test_split_row_keeps_pipes_inside_code_spans():
    assert split_row("| `a|b` | c |") == ["`a|b`", "c"]
    assert split_row("| ``x|y`` | z |") == ["``x|y``", "z"]
    assert split_row("| `|` | `a` | b |") == ["`|`", "`a`", "b"]
    # unmatched backtick does not swallow the rest of the row
    assert split_row("| `oops | b |") == ["`oops", "b"]


def test_is_delimiter_row():
    assert is_delimiter_row("|---|:---:|---:|") is True
    assert is_delimiter_row("--- | ---") is True
    assert is_delimiter_row("| :- | -: |") is True
    assert is_delimiter_row("| a | b |") is False
    assert is_delimiter_row("---") is False
    assert is_delimiter_row("") is False


def test_alignment_from_cell():
    assert alignment_from_cell("---") == "none"
    assert alignment_from_cell(":---") == "left"
    assert alignment_from_cell("---:") == "right"
    assert alignment_from_cell(":---:") == "center"
    assert alignment_from_cell(":-:") == "center"


SIMPLE = """\
intro
| 이름 | 점수 |
|---|:---:|
| 김 | 90 |
| 홍길동 | 100 |
outro
"""


def test_parse_tables_basic():
    tables = parse_tables(SIMPLE)
    assert len(tables) == 1
    table = tables[0]
    assert table.start_line == 1
    assert table.end_line == 5
    assert table.header == ["이름", "점수"]
    assert table.alignments == ["none", "center"]
    assert table.rows == [["김", "90"], ["홍길동", "100"]]


def test_parse_tables_skips_fenced_code():
    text = """\
```md
| not | a | table |
|---|---|---|
| x | y | z |
```

~~~text
| also | not |
|---|---|
~~~

| real | one |
| --- | --- |
| 1 | 2 |
"""
    tables = parse_tables(text)
    assert len(tables) == 1
    assert tables[0].header == ["real", "one"]
    assert tables[0].start_line == 11


def test_parse_tables_handles_longer_fence_containing_triple_backticks():
    text = """\
````md
```
| fake | table |
|---|---|
```
````

| ok | yes |
|---|---|
| 1 | 2 |
"""
    tables = parse_tables(text)
    assert len(tables) == 1
    assert tables[0].header == ["ok", "yes"]


def test_parse_tables_requires_matching_delimiter_column_count():
    text = "| a | b |\n|---|\n| 1 | 2 |\n"
    assert parse_tables(text) == []


def test_parse_tables_ragged_rows_are_padded_and_truncated():
    text = "| a | b |\n|---|---|\n| 1 |\n| 1 | 2 | 3 |\n"
    tables = parse_tables(text)
    assert tables[0].rows == [["1", ""], ["1", "2"]]


def test_parse_tables_multiple_and_outside_pipes():
    text = """\
a | b
--- | ---
1 | 2

text between

항목 | 값
:--- | ---:
응답 | 12
"""
    tables = parse_tables(text)
    assert len(tables) == 2
    assert tables[0].header == ["a", "b"]
    assert tables[1].header == ["항목", "값"]
    assert tables[1].alignments == ["left", "right"]
    assert tables[1].rows == [["응답", "12"]]


def test_parse_tables_table_ends_at_blank_line_or_non_pipe_line():
    text = "| a | b |\n|---|---|\n| 1 | 2 |\nnot a row\n| 3 | 4 |\n"
    tables = parse_tables(text)
    assert tables[0].rows == [["1", "2"]]
    assert tables[0].end_line == 3


def test_parse_tables_single_column():
    text = "| only |\n| --- |\n| value |\n"
    tables = parse_tables(text)
    assert len(tables) == 1
    assert tables[0].rows == [["value"]]


def test_column_is_numeric():
    rows = [["1", "x"], ["3,420", "y"], ["+12.5%", "z"], ["", "w"]]
    assert column_is_numeric(rows, 0) is True
    assert column_is_numeric(rows, 1) is False
    assert column_is_numeric([["", ""]], 0) is False
    rows2 = [["₩1,000"], ["-3.2%"], ["0%"], ["5700"]]
    assert column_is_numeric(rows2, 0) is True
    rows3 = [["2026-12-29"], ["1.2.3"]]
    assert column_is_numeric(rows3, 0) is False


def test_format_table_aligns_korean_and_numbers():
    table = parse_tables("| 이름 | 점수 |\n|---|---|\n| 김 | 90 |\n| 홍길동 | 100 |\n")[0]
    lines, widths, aligns = format_table(table, align_numbers=True)
    assert widths == [6, 4]
    assert aligns == ["none", "right"]
    assert lines == [
        "| 이름   | 점수 |",
        "| ------ | ---: |",
        "| 김     |   90 |",
        "| 홍길동 |  100 |",
    ]
    for line in lines:
        assert cell_width(line) == 17


def test_format_table_without_align_numbers_keeps_default_left():
    table = parse_tables("| 이름 | 점수 |\n|---|---|\n| 김 | 90 |\n| 홍길동 | 100 |\n")[0]
    lines, _, aligns = format_table(table, align_numbers=False)
    assert aligns == ["none", "none"]
    assert lines == [
        "| 이름   | 점수 |",
        "| ------ | ---- |",
        "| 김     | 90   |",
        "| 홍길동 | 100  |",
    ]


def test_align_numbers_respects_explicit_alignment():
    table = parse_tables("| a | b | c |\n|:---|---:|---:|\n| 1 | 2 | 3 |\n")[0]
    _, _, aligns = format_table(table, align_numbers=True)
    assert aligns == ["left", "right", "right"]

    table2 = parse_tables("| a |\n|:---|\n| 1 |\n")[0]
    _, _, aligns2 = format_table(table2, align_numbers=True)
    assert aligns2 == ["left"]


def test_center_and_right_padding():
    table = parse_tables("| h |\n|:---:|\n| 가 |\n| 가나다 |\n")[0]
    lines, widths, _ = format_table(table)
    assert widths == [6]
    assert lines[0] == "|   h    |"
    assert lines[1] == "| :----: |"
    assert lines[2] == "|   가   |"  # gap 4 -> 2 left, 2 right
    assert lines[3] == "| 가나다 |"

    table_r = parse_tables("| h |\n|---:|\n| a |\n| bbb |\n")[0]
    lines_r, _, _ = format_table(table_r)
    assert lines_r[0] == "|   h |"
    assert lines_r[2] == "|   a |"
    assert lines_r[3] == "| bbb |"


def test_minimum_column_width_three():
    table = parse_tables("| a |\n|---|\n| b |\n")[0]
    lines, widths, _ = format_table(table)
    assert widths == [3]
    assert lines == ["| a   |", "| --- |", "| b   |"]


def test_escaped_pipe_padding_uses_rendered_width():
    table = parse_tables("| k |\n|---|\n| a \\| b |\n| longcell |\n")[0]
    lines, widths, _ = format_table(table)
    # "longcell" = 8; "a \| b" renders as "a | b" = 5 -> 3 spaces of padding
    assert widths == [8]
    assert lines[2] == "| a \\| b    |"
    assert lines[3] == "| longcell |"


def test_format_document_preserves_text_and_fences():
    doc = format_document(SIMPLE, align_numbers=True)
    assert doc.tables == 1
    assert doc.changed_tables == 1
    assert "intro\n" in doc.text
    assert "outro\n" in doc.text
    assert "```" not in doc.text
    assert doc.text.startswith("intro\n| 이름   | 점수 |\n")


def test_format_document_does_not_touch_code_fence_tables():
    text = "before\n\n```text\n| not | a | table |\n|---|---|---|\n| inside | code | fence |\n```\n\nafter\n"
    doc = format_document(text)
    assert doc.tables == 0
    assert doc.text == text


def test_format_document_no_trailing_newline_is_preserved():
    text = "| a |\n|---|\n| b |"
    doc = format_document(text)
    assert doc.text == "| a   |\n| --- |\n| b   |"
    text_nl = "| a |\n|---|\n| b |\n"
    assert format_document(text_nl).text == "| a   |\n| --- |\n| b   |\n"


def test_format_document_crlf_is_preserved():
    text = "intro\r\n| a |\r\n|---|\r\n| b |\r\n"
    doc = format_document(text)
    assert doc.text == "intro\r\n| a   |\r\n| --- |\r\n| b   |\r\n"


def test_format_document_is_idempotent():
    messy = (
        "| 지점 | 매출 | 비고 |\n|---|--:|---|\n| 강남 | 1250000 | 리뉴얼 |\n"
        "| Seoul Forest | 42 | `a|b` 코드 |\n| 東京 | 300000 | 海外 \\| 이스케이프 |\n"
    )
    once = format_document(messy, align_numbers=True).text
    twice = format_document(once, align_numbers=True).text
    assert once == twice
    third = format_document(once, align_numbers=False).text
    assert third == once


def test_check_document_reports_changes_and_widths():
    messy = "| 이름 | 점수 |\n|---|--:|\n| 김 | 90 |\n| 홍길동 | 100 |\n"
    report = check_document(messy, "doc.md")
    assert report.tables == 1
    assert report.passed is False
    assert len(report.failed_tables) == 1

    formatted = format_document(messy).text
    ok_report = check_document(formatted, "doc.md")
    assert ok_report.passed is True
    rendered = render_check_report(ok_report)
    assert "Result: OK" in rendered
    assert "doc.md" in rendered

    wide = check_document(formatted, "doc.md", max_width=4)
    assert wide.passed is False
    assert len(wide.width_violations) == 1
    assert wide.width_violations[0].column == 1
    assert wide.width_violations[0].width == 6
    rendered_wide = render_check_report(wide)
    assert "max-width 4" in rendered_wide
    assert "column 1" in rendered_wide


def test_check_document_with_no_tables_passes():
    report = check_document("just text\n", "doc.md")
    assert report.tables == 0
    assert report.passed is True
    assert "no pipe tables found" in render_check_report(report)
