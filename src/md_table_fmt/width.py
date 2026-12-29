"""Display width for terminal/Markdown columns with East Asian wide characters."""

from __future__ import annotations

import unicodedata

# Combining marks, format characters (zero-width joiner, variation selectors, ...) take no column.
_ZERO_WIDTH_CATEGORIES = {"Mn", "Me", "Cf"}


def char_width(ch: str) -> int:
    if unicodedata.category(ch) in _ZERO_WIDTH_CATEGORIES:
        return 0
    if unicodedata.east_asian_width(ch) in ("W", "F"):
        return 2
    return 1


def display_width(text: str) -> int:
    """Number of terminal columns ``text`` occupies (Hangul/CJK full-width = 2)."""
    return sum(char_width(ch) for ch in text)


def cell_width(cell: str) -> int:
    """Display width of a table cell's rendered content.

    An escaped pipe ``\\|`` renders as a single ``|`` in GitHub Markdown, so it counts as 1 column.
    """
    return display_width(cell.replace("\\|", "|"))
