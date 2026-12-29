"""Error type used for user-facing failures (exit code 2)."""

from __future__ import annotations


class TableFmtError(Exception):
    """Invalid input, missing file, bad option, unreadable table, ..."""
