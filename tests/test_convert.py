import json

import pytest

from md_table_fmt.convert import (
    csv_to_markdown,
    escape_cell,
    json_to_markdown,
    parse_columns_arg,
    parse_delimiter,
    select_table,
    table_to_csv,
    table_to_json,
    unescape_cell,
)
from md_table_fmt.errors import TableFmtError
from md_table_fmt.table import parse_tables


def test_escape_and_unescape_cell():
    assert escape_cell("  plain  ") == "plain"
    assert escape_cell("a | b") == r"a \| b"
    assert escape_cell("line1\nline2") == "line1<br>line2"
    assert escape_cell("crlf\r\nline") == "crlf<br>line"
    assert unescape_cell(r"a \| b") == "a | b"
    assert unescape_cell("plain") == "plain"


def test_csv_to_markdown_with_headers():
    md = csv_to_markdown("상품,가격\n노트북,29000\n무선 키보드,89000\n", headers=True)
    tables = parse_tables(md)
    assert len(tables) == 1
    assert tables[0].header == ["상품", "가격"]
    assert tables[0].rows == [["노트북", "29000"], ["무선 키보드", "89000"]]
    assert md.startswith("| 상품")


def test_csv_to_markdown_without_headers_generates_column_names():
    md = csv_to_markdown("a,b,c\n1,2,3\n")
    tables = parse_tables(md)
    assert tables[0].header == ["Column 1", "Column 2", "Column 3"]
    assert tables[0].rows == [["a", "b", "c"], ["1", "2", "3"]]


def test_csv_to_markdown_quoted_fields_commas_and_pipes():
    csv_text = 'name,note\n"Kim, Taeyoon","a | b"\n"multi\nline",x\n'
    md = csv_to_markdown(csv_text, headers=True)
    tables = parse_tables(md)
    assert tables[0].rows == [["Kim, Taeyoon", r"a \| b"], ["multi<br>line", "x"]]
    assert r"\|" in md


def test_csv_to_markdown_custom_delimiters():
    assert parse_delimiter(";") == ";"
    assert parse_delimiter("tab") == "\t"
    assert parse_delimiter("\\t") == "\t"
    md = csv_to_markdown("a;b\n1;2\n", delimiter=parse_delimiter(";"), headers=True)
    assert parse_tables(md)[0].rows == [["1", "2"]]
    md_tab = csv_to_markdown("a\tb\n1\t2\n", delimiter=parse_delimiter("tab"), headers=True)
    assert parse_tables(md_tab)[0].header == ["a", "b"]


def test_parse_delimiter_rejects_multi_char():
    with pytest.raises(TableFmtError):
        parse_delimiter("::")
    with pytest.raises(TableFmtError):
        parse_delimiter("")


def test_csv_to_markdown_ragged_rows_and_bom():
    text = "\ufeffa,b\n1\n2,3,4\n"
    md = csv_to_markdown(text, headers=True)
    tables = parse_tables(md)
    assert tables[0].header == ["a", "b", "Column 3"]
    assert tables[0].rows == [["1", "", ""], ["2", "3", "4"]]


def test_csv_to_markdown_skips_blank_rows_and_errors_on_empty():
    md = csv_to_markdown("a,b\n\n1,2\n\n", headers=True)
    assert parse_tables(md)[0].rows == [["1", "2"]]
    with pytest.raises(TableFmtError):
        csv_to_markdown("")
    with pytest.raises(TableFmtError):
        csv_to_markdown("\n\n")


def test_json_list_of_objects_union_columns():
    data = [
        {"name": "김태윤", "years": 10, "active": True},
        {"name": "Ada", "years": 7, "skills": ["Python", "R"], "note": "해양 | 방어"},
    ]
    md = json_to_markdown(json.dumps(data, ensure_ascii=False))
    tables = parse_tables(md)
    assert tables[0].header == ["name", "years", "active", "skills", "note"]
    assert tables[0].rows[0] == ["김태윤", "10", "true", "", ""]
    assert tables[0].rows[1] == ["Ada", "7", "", '["Python", "R"]', r"해양 \| 방어"]


def test_json_list_of_objects_columns_option():
    data = [{"a": 1, "b": 2, "c": 3}, {"a": 4, "b": 5}]
    md = json_to_markdown(json.dumps(data), columns=["c", "a", "missing"])
    tables = parse_tables(md)
    assert tables[0].header == ["c", "a", "missing"]
    assert tables[0].rows == [["3", "1", ""], ["", "4", ""]]


def test_json_nested_values_null_and_bool():
    data = [{"obj": {"k": [1, 2]}, "n": None, "f": 1.5, "b": False}]
    md = json_to_markdown(json.dumps(data))
    tables = parse_tables(md)
    assert tables[0].rows[0] == ['{"k": [1, 2]}', "", "1.5", "false"]


def test_json_list_of_lists_with_and_without_columns():
    md = json_to_markdown("[[1, 2], [3, 4]]")
    tables = parse_tables(md)
    assert tables[0].header == ["Column 1", "Column 2"]
    assert tables[0].rows == [["1", "2"], ["3", "4"]]

    md2 = json_to_markdown("[[1, 2], [3, 4]]", columns=["x", "y"])
    tables2 = parse_tables(md2)
    assert tables2[0].header == ["x", "y"]
    with pytest.raises(TableFmtError):
        json_to_markdown("[[1, 2], [3, 4]]", columns=["x", "y", "z"])


def test_json_list_of_scalars():
    md = json_to_markdown('["a", "b", 3]')
    tables = parse_tables(md)
    assert tables[0].header == ["Value"]
    assert tables[0].rows == [["a"], ["b"], ["3"]]
    md2 = json_to_markdown('["a"]', columns=["item"])
    assert parse_tables(md2)[0].header == ["item"]
    with pytest.raises(TableFmtError):
        json_to_markdown('["a"]', columns=["x", "y"])


def test_json_dict_of_lists_and_single_object():
    md = json_to_markdown('{"name": ["김", "이"], "score": [90, 100]}')
    tables = parse_tables(md)
    assert tables[0].header == ["name", "score"]
    assert tables[0].rows == [["김", "90"], ["이", "100"]]

    md2 = json_to_markdown('{"name": "김", "score": 90}')
    tables2 = parse_tables(md2)
    assert tables2[0].header == ["name", "score"]
    assert tables2[0].rows == [["김", "90"]]


def test_json_errors():
    with pytest.raises(TableFmtError):
        json_to_markdown("[]")
    with pytest.raises(TableFmtError):
        json_to_markdown("{not json")
    with pytest.raises(TableFmtError):
        json_to_markdown("42")
    with pytest.raises(TableFmtError):
        json_to_markdown("[{}]")
    with pytest.raises(TableFmtError):
        json_to_markdown("{}")
    try:
        json_to_markdown('{\n  "a": 1,\n  oops\n}')
    except TableFmtError as exc:
        assert "line" in str(exc)


def test_parse_columns_arg():
    assert parse_columns_arg(None) is None
    assert parse_columns_arg("a, b ,c") == ["a", "b", "c"]
    with pytest.raises(TableFmtError):
        parse_columns_arg("a,,b")
    with pytest.raises(TableFmtError):
        parse_columns_arg("a, ")


def test_select_table():
    tables = parse_tables("| a |\n|---|\n| 1 |\n\n| b |\n|---|\n| 2 |\n")
    assert select_table(tables, 0).header == ["a"]
    assert select_table(tables, 1).header == ["b"]
    assert select_table(tables, -1).header == ["b"]
    with pytest.raises(TableFmtError):
        select_table(tables, 2)
    with pytest.raises(TableFmtError):
        select_table([], 0)


def test_table_to_csv_quotes_and_unescapes():
    md = "| 이름 | 메모 |\n| --- | --- |\n| 김, 태윤 | a \\| b |\n| 홍 | plain |\n"
    table = parse_tables(md)[0]
    csv_text = table_to_csv(table)
    assert csv_text == '이름,메모\n"김, 태윤",a | b\n홍,plain\n'


def test_table_to_json_headers_and_duplicates():
    md = "| 이름 | 이름 |  |\n| --- | --- | --- |\n| 김 | 이 | x |\n| a \\| b | c | d |\n"
    table = parse_tables(md)[0]
    data = json.loads(table_to_json(table))
    assert [list(row.keys()) for row in data] == [
        ["이름", "이름 (2)", "Column 3"],
        ["이름", "이름 (2)", "Column 3"],
    ]
    assert data[1]["이름"] == "a | b"


def test_roundtrip_csv_to_markdown_to_csv():
    csv_text = "이름,점수\n김,90\n홍길동,100\n"
    md = csv_to_markdown(csv_text, headers=True)
    back = table_to_csv(parse_tables(md)[0])
    assert back == csv_text
