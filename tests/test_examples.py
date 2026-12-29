import json
import os
import subprocess
import sys
from pathlib import Path

from md_table_fmt.cli import main
from md_table_fmt.table import format_table, parse_tables
from md_table_fmt.width import display_width

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"


def run_in_root(monkeypatch, argv, capsys):
    monkeypatch.chdir(ROOT)
    code = main(argv)
    return code, capsys.readouterr()


def test_committed_outputs_match_fresh_runs(monkeypatch, capsys):
    code, captured = run_in_root(monkeypatch, ["fmt", "examples/messy.md", "--align-numbers"], capsys)
    assert code == 0
    assert captured.out == (EXAMPLES / "formatted.md").read_text(encoding="utf-8")

    code, captured = run_in_root(
        monkeypatch, ["from-csv", "examples/data.csv", "--headers"], capsys
    )
    assert code == 0
    assert captured.out == (EXAMPLES / "from_csv.md").read_text(encoding="utf-8")

    code, captured = run_in_root(monkeypatch, ["from-json", "examples/data.json"], capsys)
    assert code == 0
    assert captured.out == (EXAMPLES / "from_json.md").read_text(encoding="utf-8")

    code, captured = run_in_root(
        monkeypatch, ["to-json", "examples/formatted.md", "--table", "0"], capsys
    )
    assert code == 0
    assert captured.out == (EXAMPLES / "to_json.json").read_text(encoding="utf-8")

    code, captured = run_in_root(
        monkeypatch, ["to-csv", "examples/formatted.md", "--table", "0"], capsys
    )
    assert code == 0
    assert captured.out == (EXAMPLES / "to_csv.csv").read_text(encoding="utf-8")


def test_committed_check_exit_codes(monkeypatch, capsys):
    code, captured = run_in_root(monkeypatch, ["fmt", "examples/messy.md", "--check"], capsys)
    assert code == 1
    assert "2 of 2 table(s) need formatting" in captured.out

    code, captured = run_in_root(monkeypatch, ["fmt", "examples/formatted.md", "--check"], capsys)
    assert code == 0
    assert "Result: OK" in captured.out

    code, captured = run_in_root(
        monkeypatch, ["fmt", "examples/formatted.md", "--check", "--max-width", "12"], capsys
    )
    assert code == 1
    assert "max-width 12" in captured.out
    assert '"비고"' in captured.out


def test_formatted_example_columns_are_visually_aligned():
    text = (EXAMPLES / "formatted.md").read_text(encoding="utf-8")
    tables = parse_tables(text)
    assert len(tables) == 2
    lines = text.split("\n")
    for table in tables:
        formatted, widths, _ = format_table(table, align_numbers=False)
        assert formatted == lines[table.start_line : table.end_line]
        # every physical line of a formatted table has the same display width (a line with an
        # escaped pipe carries one extra source character: "\\|" renders as one "|")
        table_lines = lines[table.start_line : table.end_line]
        plain_widths = {display_width(line) for line in table_lines if "\\|" not in line}
        assert len(plain_widths) == 1
        plain_width = next(iter(plain_widths))
        for line in table_lines:
            if "\\|" in line:
                assert display_width(line) == plain_width + 1


def test_formatted_example_preserves_code_fence_table():
    text = (EXAMPLES / "formatted.md").read_text(encoding="utf-8")
    assert "```text\n| not | a | table |\n|---|---|---|\n| inside | code | fence |\n```" in text


def test_formatted_example_keeps_escaped_pipe_and_code_span_cells():
    text = (EXAMPLES / "formatted.md").read_text(encoding="utf-8")
    assert r"海外 \| 이스케이프" in text
    assert "`a|b` 코드" in text


def test_from_csv_and_json_examples_escape_pipes():
    assert r"한/영 \| 블루투스" in (EXAMPLES / "from_csv.md").read_text(encoding="utf-8")
    assert r"해양 \| 방어" in (EXAMPLES / "from_json.md").read_text(encoding="utf-8")


def test_to_json_example_round_trips():
    data = json.loads((EXAMPLES / "to_json.json").read_text(encoding="utf-8"))
    assert len(data) == 4
    assert data[0]["지점"] == "강남旗舰店"
    assert data[3]["비고"] == "海外 | 이스케이프"


def test_run_demo_script_is_deterministic():
    script = EXAMPLES / "run_demo.sh"
    assert script.exists()
    result = subprocess.run(
        ["bash", str(script)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=120,
        env={**os.environ, "MD_TABLE_FMT_BIN": f"{sys.executable} -m md_table_fmt"},
    )
    assert result.returncode == 0, result.stderr
    assert "examples regenerated" in result.stdout
