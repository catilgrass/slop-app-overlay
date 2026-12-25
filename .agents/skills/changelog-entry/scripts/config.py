"""Editable file-name and path configuration for the changelog skill.

The installer's update mode preserves this file while overwriting fixed files.
With the Keep a Changelog backend only CHANGELOG, DRAFT, BACKUP and REWRITE are
used; the details names stay unused.
"""

from __future__ import annotations

DETAILS = "docs/changelog-details.md"
CHANGELOG = "docs/changelog.md"
DRAFT = "docs/.tmp/__CHANGELOG_DRAFT.md"
BACKUP = "docs/.tmp/__CHANGELOG_BACKUP.md"
REWRITE = "docs/.tmp/__CHANGELOG_REWRITE.md"
DETAILS_BACKUP = "docs/.tmp/__CHANGELOG_DETAILS_BACKUP.md"
DETAILS_REWRITE = "docs/.tmp/__CHANGELOG_DETAILS_REWRITE.md"
