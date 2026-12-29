import io
import json

import pytest

from md_table_fmt import __version__
from md_table_fmt.cli import main

MESSY = """\
# 제목

| 이름 | 점수 |
|---|--:|
| 김 | 90 |
| 홍길동 | 100 |
"""

FORMATTED = """\
# 제목

| 이름   | 점수 |
| ------ | ---: |
| 김     |   90 |
| 홍길동 |  100 |
"""


@pytest.fixture
def site(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "doc.md").write_text(MESSY, encoding="utf-8")
    (tmp_path / "formatted.md").write_text(FORMATTED, encoding="utf-8")
    return tmp_path


def _stdin(monkeypatch, text):
    monkeypatch.setattr("sys.stdin", io.StringIO(text))


def test_version_command(capsys):
    assert main(["version"]) == 0
    assert capsys.readouterr().out.strip() == f"md-table-fmt {__version__}"


def test_version_flag(capsys):
    with pytest.raises(SystemExit) as excinfo:
        main(["--version"])
    assert excinfo.value.code == 0
    assert f"md-table-fmt {__version__}" in capsys.readouterr().out


def test_help_lists_all_commands(capsys):
    with pytest.raises(SystemExit) as excinfo:
        main(["--help"])
    assert excinfo.value.code == 0
    out = capsys.readouterr().out
    for word in ("fmt", "from-csv", "from-json", "to-csv", "to-json", "version"):
        assert word in out


def test_no_command_is_error(capsys):
    assert main([]) == 2
    assert "usage" in capsys.readouterr().err


def test_fmt_prints_formatted_document_to_stdout(site, capsys):
    assert main(["fmt", "doc.md"]) == 0
    assert capsys.readouterr().out == FORMATTED


def test_fmt_reads_stdin_when_dash_or_omitted(site, monkeypatch, capsys):
    _stdin(monkeypatch, MESSY)
    assert main(["fmt", "-"]) == 0
    assert capsys.readouterr().out == FORMATTED
    _stdin(monkeypatch, MESSY)
    assert main(["fmt"]) == 0
    assert capsys.readouterr().out == FORMATTED


def test_fmt_align_numbers(site, capsys):
    text = "| a | b | c |\n|---|---|---|\n| x | 1,200 | +3.5% |\n| yy | 42 | 0% |\n"
    _ = site
    (site / "n.md").write_text(text, encoding="utf-8")
    assert main(["fmt", "n.md", "--align-numbers"]) == 0
    out = capsys.readouterr().out
    assert "| --- | ----: | ----: |" in out
    # without --align-numbers the numeric columns stay left/default
    assert main(["fmt", "n.md"]) == 0
    plain = capsys.readouterr().out
    assert "| --- | ----- | ----- |" in plain


def test_fmt_write_updates_file_in_place(site, capsys):
    assert main(["fmt", "doc.md", "--write"]) == 0
    captured = capsys.readouterr()
    assert captured.out == ""
    assert "wrote doc.md" in captured.err
    assert (site / "doc.md").read_text(encoding="utf-8") == FORMATTED

    # second run: already formatted, file unchanged
    assert main(["fmt", "doc.md", "--write"]) == 0
    captured = capsys.readouterr()
    assert "already formatted" in captured.err
    assert (site / "doc.md").read_text(encoding="utf-8") == FORMATTED


def test_fmt_write_with_stdin_is_error(monkeypatch, capsys):
    _stdin(monkeypatch, MESSY)
    assert main(["fmt", "-", "--write"]) == 2
    assert "--write needs a file path" in capsys.readouterr().err


def test_fmt_output_file(site, capsys):
    target = site / "out" / "fixed.md"
    assert main(["fmt", "doc.md", "--output", str(target)]) == 0
    captured = capsys.readouterr()
    assert captured.out == ""
    assert "wrote" in captured.err
    assert target.read_text(encoding="utf-8") == FORMATTED
    assert (site / "doc.md").read_text(encoding="utf-8") == MESSY


def test_fmt_check_fails_on_messy_and_passes_on_formatted(site, capsys):
    assert main(["fmt", "doc.md", "--check"]) == 1
    out = capsys.readouterr().out
    assert "FAIL" in out
    assert "needs formatting" in out
    assert (site / "doc.md").read_text(encoding="utf-8") == MESSY

    assert main(["fmt", "formatted.md", "--check"]) == 0
    out = capsys.readouterr().out
    assert "Result: OK" in out


def test_fmt_check_max_width(site, capsys):
    assert main(["fmt", "formatted.md", "--check", "--max-width", "5"]) == 1
    out = capsys.readouterr().out
    assert "max-width 5" in out
    assert "column 1" in out
    assert '"이름"' in out

    assert main(["fmt", "formatted.md", "--check", "--max-width", "6"]) == 0
    capsys.readouterr()


def test_fmt_max_width_in_format_mode_writes_nothing(site, tmp_path, capsys):
    target = tmp_path / "should_not_exist.md"
    assert main(["fmt", "doc.md", "--output", str(target), "--max-width", "4"]) == 1
    captured = capsys.readouterr()
    assert "max-width 4 exceeded" in captured.err
    assert "nothing was written" in captured.err
    assert not target.exists()
    assert (site / "doc.md").read_text(encoding="utf-8") == MESSY


def test_fmt_modes_are_mutually_exclusive(site):
    with pytest.raises(SystemExit) as excinfo:
        main(["fmt", "doc.md", "--write", "--check"])
    assert excinfo.value.code == 2
    with pytest.raises(SystemExit) as excinfo2:
        main(["fmt", "doc.md", "--check", "--output", "x.md"])
    assert excinfo2.value.code == 2


def test_fmt_missing_file_and_bad_max_width(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    assert main(["fmt", "nope.md"]) == 2
    assert "file not found" in capsys.readouterr().err
    (tmp_path / "a.md").write_text("| a |\n|---|\n| 1 |\n", encoding="utf-8")
    assert main(["fmt", "a.md", "--check", "--max-width", "0"]) == 2
    assert "positive integer" in capsys.readouterr().err


def test_from_csv_file_and_output(site, capsys):
    (site / "data.csv").write_text("이름,점수\n김,90\n홍길동,100\n", encoding="utf-8")
    assert main(["from-csv", "data.csv", "--headers"]) == 0
    out = capsys.readouterr().out
    assert out.startswith("| 이름")
    assert "홍길동" in out

    target = site / "table.md"
    assert main(["from-csv", "data.csv", "--headers", "--output", str(target)]) == 0
    assert capsys.readouterr().out == ""
    assert target.read_text(encoding="utf-8") == out


def test_from_csv_stdin_delimiter_and_default_headers(site, monkeypatch, capsys):
    _stdin(monkeypatch, "a;b\n1;2\n")
    assert main(["from-csv", "-", "--delimiter", ";"]) == 0
    out = capsys.readouterr().out
    assert "Column 1" in out
    assert "| 1" in out


def test_from_csv_errors(site, capsys):
    (site / "empty.csv").write_text("\n", encoding="utf-8")
    assert main(["from-csv", "empty.csv"]) == 2
    assert "no CSV rows" in capsys.readouterr().err
    assert main(["from-csv", "missing.csv"]) == 2
    capsys.readouterr()
    (site / "ok.csv").write_text("a,b\n1,2\n", encoding="utf-8")
    assert main(["from-csv", "ok.csv", "--delimiter", ";;"]) == 2
    assert "single character" in capsys.readouterr().err


def test_from_json_file_columns_and_stdin(site, monkeypatch, capsys):
    data = [{"name": "김", "score": 90, "extra": 1}, {"name": "이", "score": 100, "extra": 2}]
    (site / "data.json").write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    assert main(["from-json", "data.json", "--columns", "score,name"]) == 0
    out = capsys.readouterr().out
    assert out.splitlines()[0].startswith("| score")
    assert "score" in out and "name" in out
    assert "extra" not in out

    _stdin(monkeypatch, json.dumps(data))
    assert main(["from-json", "-", "--output", "t.md"]) == 0
    capsys.readouterr()
    assert (site / "t.md").read_text(encoding="utf-8").startswith("| name")


def test_from_json_errors(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "bad.json").write_text("{oops", encoding="utf-8")
    assert main(["from-json", "bad.json"]) == 2
    assert "invalid JSON" in capsys.readouterr().err
    (tmp_path / "empty.json").write_text("[]", encoding="utf-8")
    assert main(["from-json", "empty.json"]) == 2
    assert "no rows" in capsys.readouterr().err


def test_to_csv_and_to_json(site, capsys):
    (site / "doc.md").write_text(
        "| 이름 | 메모 |\n| --- | --- |\n| 김 | a \\| b |\n| 홍 | plain |\n\n"
        "| x | y |\n| --- | --- |\n| 1 | 2 |\n",
        encoding="utf-8",
    )
    assert main(["to-csv", "doc.md"]) == 0
    csv_out = capsys.readouterr().out
    assert csv_out == "이름,메모\n김,a | b\n홍,plain\n"

    assert main(["to-csv", "doc.md", "--table", "1"]) == 0
    assert capsys.readouterr().out == "x,y\n1,2\n"

    assert main(["to-json", "doc.md", "--table", "1"]) == 0
    data = json.loads(capsys.readouterr().out)
    assert data == [{"x": "1", "y": "2"}]

    target = site / "out.json"
    assert main(["to-json", "doc.md", "--output", str(target)]) == 0
    assert capsys.readouterr().out == ""
    data0 = json.loads(target.read_text(encoding="utf-8"))
    assert data0[0] == {"이름": "김", "메모": "a | b"}


def test_to_csv_to_json_table_errors(site, capsys):
    (site / "plain.md").write_text("no tables here\n", encoding="utf-8")
    assert main(["to-csv", "plain.md"]) == 2
    assert "no pipe table found" in capsys.readouterr().err
    assert main(["to-json", "plain.md"]) == 2
    assert "no pipe table found" in capsys.readouterr().err
    assert main(["to-csv", "formatted.md", "--table", "5"]) == 2
    assert "out of range" in capsys.readouterr().err


def test_to_csv_stdin(site, monkeypatch, capsys):
    _stdin(monkeypatch, FORMATTED)
    assert main(["to-csv", "-"]) == 0
    assert capsys.readouterr().out == "이름,점수\n김,90\n홍길동,100\n"


def test_fmt_output_to_unwritable_path(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "a.md").write_text(MESSY, encoding="utf-8")
    # a directory where the output file should go triggers an error
    (tmp_path / "outdir").mkdir()
    assert main(["fmt", "a.md", "--output", "outdir"]) == 2
    assert "cannot write" in capsys.readouterr().err
