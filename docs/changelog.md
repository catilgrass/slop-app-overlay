# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added

- Add the declarative module toolchain: engine, host, editor, CLI, schema and fixtures
- Add the China Mobile module with home metrics and fixed recharge amount selection
- Add `notTextContains` to selectors and screen matching
- Show automation progress and the current step while an action runs

### Changed

- Use Material Icons for Android host action controls
- Move module interfaces into `ui.xml` and keep behavior in `module.yaml`; inline YAML views no longer load
- Raise host text and touch targets, keep system bars visible and center short overlay pages

### Fixed

- Keep accessibility automation reliable across window transitions, selector taps, deeper trees and module imports
- Serialize selector class fields as `cls` in fixture output
