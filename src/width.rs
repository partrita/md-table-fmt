//! Display width for terminal/Markdown columns with East Asian wide characters.
//!
//! Mirrors `width.py` exactly:
//! - combining marks, enclosing marks and format characters (`Mn`, `Me`, `Cf`) take 0 columns;
//! - `W` / `F` East Asian width characters (Hangul, Han, Kana, full-width punctuation) take 2;
//! - everything else takes 1 column.
//!
//! The Unicode tables in `unicode_tables.rs` were generated from Python 3.12
//! `unicodedata` (UCD 15.0.0), so widths match the v0.1.0 baseline character for character.

use crate::unicode_tables::{DECIMAL_DIGIT, EAST_ASIAN_WIDE, ZERO_WIDTH};

fn in_ranges(table: &[(u32, u32)], cp: u32) -> bool {
    table
        .binary_search_by(|&(lo, hi)| {
            if cp < lo {
                std::cmp::Ordering::Greater
            } else if cp > hi {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Terminal columns of one character (0, 1 or 2).
pub fn char_width(ch: char) -> usize {
    let cp = ch as u32;
    if in_ranges(ZERO_WIDTH, cp) {
        0
    } else if in_ranges(EAST_ASIAN_WIDE, cp) {
        2
    } else {
        1
    }
}

/// Number of terminal columns `text` occupies (Hangul/CJK full-width = 2).
pub fn display_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// Python `str.replace(old, new)` (non-overlapping, left to right).
fn replace_escaped_pipe(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let chars: Vec<char> = cell.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' {
            out.push('|');
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Display width of a table cell's rendered content.
///
/// An escaped pipe `\|` renders as a single `|` in GitHub Markdown, so it counts as 1 column.
pub fn cell_width(cell: &str) -> usize {
    if cell.contains('\\') {
        display_width(&replace_escaped_pipe(cell))
    } else {
        display_width(cell)
    }
}

/// Python regex `\d` for `str` patterns: Unicode decimal digits (category Nd).
pub fn is_decimal_digit(ch: char) -> bool {
    in_ranges(DECIMAL_DIGIT, ch as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_width_is_one_per_char() {
        assert_eq!(display_width("hello"), 5);
        assert_eq!(display_width(""), 0);
        assert_eq!(display_width("a-b_c"), 5);
    }

    #[test]
    fn hangul_and_cjk_width_two() {
        assert_eq!(display_width("안녕"), 4);
        assert_eq!(display_width("東京"), 4);
        assert_eq!(display_width("日本語"), 6);
        assert_eq!(display_width("매출(₩)"), 7);
        assert_eq!(display_width("강남旗舰店"), 10);
    }

    #[test]
    fn mixed_hangul_and_ascii() {
        assert_eq!(display_width("Seoul Forest"), 12);
        assert_eq!(display_width("김태윤 Kim"), 10);
        assert_eq!(display_width("응답시간(ms)"), 12);
        assert_eq!(display_width("한/영 | 블루투스"), 16);
    }

    #[test]
    fn fullwidth_forms_and_punctuation() {
        assert_eq!(char_width('Ａ'), 2);
        assert_eq!(char_width('，'), 2);
        assert_eq!(char_width('1'), 1);
    }

    #[test]
    fn combining_and_zero_width_characters_are_free() {
        assert_eq!(display_width("e\u{0301}"), 1);
        assert_eq!(display_width("a\u{200d}b\u{fe0f}"), 2);
    }

    #[test]
    fn escaped_pipe_in_cell_counts_as_one_column() {
        assert_eq!(
            cell_width("海外 \\| 이스케이프"),
            display_width("海外 | 이스케이프")
        );
        assert_eq!(cell_width("a | b"), 5);
        assert_eq!(cell_width("a\\|b"), 3);
        assert_eq!(cell_width("a\\\\|b"), 4);
    }

    #[test]
    fn plain_cell_width_matches_display_width() {
        assert_eq!(cell_width("리뉴얼 오픈"), display_width("리뉴얼 오픈"));
        assert_eq!(cell_width("`a|b` 코드"), 10);
    }
}
