from md_table_fmt.width import cell_width, char_width, display_width


def test_ascii_width_is_one_per_char():
    assert display_width("hello") == 5
    assert display_width("") == 0
    assert display_width("a-b_c") == 5


def test_hangul_and_cjk_width_two():
    assert display_width("안녕") == 4
    assert display_width("東京") == 4
    assert display_width("日本語") == 6
    assert display_width("매출(₩)") == 7
    assert display_width("강남旗舰店") == 10


def test_mixed_hangul_and_ascii():
    assert display_width("Seoul Forest") == 12
    assert display_width("김태윤 Kim") == 10
    assert display_width("응답시간(ms)") == 12
    assert display_width("한/영 | 블루투스") == 16


def test_fullwidth_forms_and_punctuation():
    assert char_width("Ａ") == 2
    assert char_width("，") == 2
    assert char_width("1") == 1


def test_combining_and_zero_width_characters_are_free():
    # "e" + combining acute accent (U+0301)
    assert display_width("e\u0301") == 1
    # zero-width joiner and variation selector
    assert display_width("a\u200db\ufe0f") == 2


def test_escaped_pipe_in_cell_counts_as_one_column():
    # "\|" renders as a single "|" in GitHub Markdown
    assert cell_width(r"海外 \| 이스케이프") == display_width("海外 | 이스케이프")
    assert cell_width("a | b") == 5
    assert cell_width(r"a\|b") == 3


def test_plain_cell_width_matches_display_width():
    assert cell_width("리뉴얼 오픈") == display_width("리뉴얼 오픈")
    assert cell_width("`a|b` 코드") == 10
