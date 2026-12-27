# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-12-27

### Added

- Add the declarative module toolchain: engine, host, editor, CLI, schema and fixtures
- Add the China Mobile module with home metrics and fixed recharge amount selection
- Add `notTextContains` to selectors and screen matching
- Show automation progress, the current step and explicit action phases while an action runs
- Add link install through the system browser, with a review screen, overlap checks and preserved disabled state
- Add pager layouts, hue-only action colors and target-app navigation
- Add the `slop-ovl` project CLI for setup, fixture runs, tests, builds and ADB installation
- Add visual interface editing to the desktop editor, with fixture previews, visual mode by default and canonical `ui.xml` writes that drop comments
- Add fixture-based fake runs with action traces to the desktop editor
- Add YAML and XML syntax highlighting, keyboard shortcuts and an icon command bar to the desktop editor
- Add a persistent project list to the desktop editor

### Changed

- Style host action controls with Material Icons, color gradients, ripples, stronger press feedback, complete bottom borders and a bundled sans-serif font
- Move module interfaces into `ui.xml` and keep behavior in `module.yaml`; inline YAML views no longer load
- Raise host text and touch targets, keep system bars visible, require an explicit help tap, place recognition and opening hints beside the help control, use a compact floating panel with inline icons, KPI strips and label-only grids that keep module boards within the viewport, add icon-only navigation, and streamline the settings screen
- Trim the demo and China Mobile module screens to direct titles and necessary subtitles
- Replace the bottom original-page control with 联系家人
- Add China Mobile's data recharge function and green payment handoff buttons to China Mobile and the sample
- Note that the China Mobile module targets the 2026-12-26 app state and is not adapted to later updates

### Fixed

- Keep accessibility automation reliable across window transitions, selector taps, deeper trees and module imports
- Serialize selector class fields as `cls` in fixture output
- Keep module state synchronized with target-app navigation and start China Mobile amount selection unselected on entry from home
