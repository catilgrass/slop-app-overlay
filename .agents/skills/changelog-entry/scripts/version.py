"""Version interface for the changelog skill.

`scripts/changelog.py` reads and writes the project version only through this
module. The release version lives in `version.txt` at the repository root.
"""

from __future__ import annotations

from pathlib import Path

VERSION_FILE = "version.txt"

# Files `set_version` rewrites, relative to the repository root. The dirty
# check refuses a rewrite when one of these has uncommitted changes unless
# `--allow-dirty` is passed.
VERSION_FILES: tuple[str, ...] = (VERSION_FILE,)


def get_version(root: Path) -> str | None:
    """Return the project version as a string, or None when there is none."""
    try:
        version = (root / VERSION_FILE).read_text(encoding="utf-8").strip()
    except FileNotFoundError:
        return None
    return version or None


def set_version(root: Path, version: str) -> None:
    """Write `version` into the project's version source."""
    (root / VERSION_FILE).write_text(version + "\n", encoding="utf-8")
