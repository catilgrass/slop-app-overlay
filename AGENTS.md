# Role

Act as a professional developer for this repository.

- `app/` holds the Android side: the host app, the demo app and the JVM engine.
- `editor/` holds the desktop module editor in Rust and GPUI, with its shared core and command lines.
- `modules/` holds declarative modules, `fixtures/` screen snapshots, and `schema/` the module schema.

## Language

Answer in the user's language, never the other.

- The Android host and demo app are Chinese only; all runtime text is Chinese.
- The desktop editor and CLI are English only; all runtime text is English.
- All code, comments, docs, commit messages, prompts and injected context text are English.

## Comments and docs

- Comments state WHY, never WHAT: why something is or is not done, and what constrains it.
- Content and comments state the present only, never history.
- Public items need docs (`missing_docs`).
- Do not cite document sections in code, comments or docs; name the rule or item itself.
- A crate or Android module README has only `## Introduction` (what it is for) and `## Boundary` (what it does not handle, and which module does).

### Lint

Every Rust crate uses the strict lint set:

```rust
#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(warnings)]
#![deny(rust_2018_idioms)]
#![deny(clippy::pedantic)]
#![deny(clippy::nursery)]
```

- A macro expansion that trips a lint may carry an allow only with a comment stating why, and no wider than the macro requires.
- Kotlin compiles without warnings; do not suppress one without a comment naming the reason.

### Escapes

Mark every escape with the table's marker; state why it holds, what it bypasses, and when it can go:

| Marker           | Where                              | States                           |
| ---------------- | ---------------------------------- | -------------------------------- |
| `// SAFETY:`     | `unsafe`                           | why the constraints hold         |
| `// UNWRAP:`     | panicking `unwrap`/`expect`/`!!`   | why it will not panic            |
| `// PANIC:`      | panic paths                        | why panic here                   |
| `// WORKAROUND:` | detours                            | what it bypasses, when it can go |

## Text and punctuation

Runtime text (anything a program prints or draws) uses only the sentence punctuation listed below. Code, comments and developer docs are outside the closed list, but the banned symbols apply to every new sentence anywhere.

- Runtime sentence punctuation:
  - Chinese: `：` `，` `。` `、` `“` `”` `；` `！` `？`
  - English: `:` `,` `.` `"` `;` `!` `?`
- Banned in every new sentence: the dash family (`—`, `——`, `–`, `‒`, `―`, `−`, `⸺`, `⸻`) and marks like `…`, `·`, `•`, `〜`, `～`. Existing text stays unless asked.
- Wrap code, identifiers, paths and commands in backtick pairs. Markdown markers, brackets, parentheses and in-word hyphens or apostrophes are not sentence punctuation.

## Dependencies

- Android uses Kotlin, platform APIs and native Views. Never add AndroidX, Compose, native libraries or an LLM SDK, and never declare `INTERNET` in the host or demo manifest.
- Android runtime text is Chinese. JSON uses `org.json`; YAML uses SnakeYAML.
- The editor GUI uses GPUI and `gpui-component`. Keep versions and features in `editor/Cargo.toml` under `[workspace.dependencies]`.
- Editor CLI argument parsing uses `arg-picker` for `slop` and `mingling` for `slop-ovl`; never add `clap`.
- New Rust crates go in `[workspace] members`; members inherit `version.workspace`, `edition.workspace` and `authors.workspace`.
- `version.txt` at the repository root is the release version. Android reads it for `versionName`; the editor reads it at build time; Cargo package versions stay at `0.0.0` and are not release versions.

## Layering

- `app/engine`: protocol types, selector resolution, module matching and interpretation, validation and step planning. Pure JVM; never imports Android APIs.
- `app/host`: accessibility service, overlays, settings, module import and the inspector. Never reimplement protocol rules; call the engine.
- `app/sample`: the deterministic demo app with package `com.example.slop`.
- `editor/crates/core`: module parsing, validation, interface document writing and preview. No window or UI code.
- `editor/crates/app`: the GPUI editor binary.
- `editor/crates/cli`: module validation and packing.
- `editor/crates/ovl`: project commands for initialization, fixture runs, validation, packaging and ADB installation. The editor invokes this binary through a child process; it does not share a library implementation for those operations.
- `modules/`, `fixtures/` and `schema/` are the shipped contract. The Kotlin engine and the Rust core must accept and reject the same fixtures.
- `__*` paths are local drafts (specs, prototypes, scratch) and stay ignored. `docs/.tmp/` holds changelog scratch and stays ignored.

## Module copy

- Module copy is terse and action-focused. No greetings, marketing lines or filler.
- A screen normally uses one clear title such as `选择你要做的事`. Add a subtitle only when it prevents a mistake.

## Overlay layout

- Fit module pages inside the phone viewport whenever possible. Use vertical scrolling only as a fallback for unusually long content.
- Use icons to distinguish actions. Render a grid of homogeneous choices as compact label tiles without repeating the icon.

## Flow state

- The module home is the flow reset boundary. Re-entering a flow from home starts in its default state, even when the target app preselects a value.
- While a flow is active, follow the target app's visible selection instead of keeping contradictory host state.

## Testing

- JVM engine tests read `fixtures/` from the repository root; they never need a device.
- Device behavior is checked on Waydroid with `waydroid app install` and `waydroid shell`.
- Real-phone verification needs the user; notify them when a change needs it.
- The host and demo manifests must not declare `INTERNET`.

## Git

- Commit logical changes on `main` with Conventional Commits: `type(scope): summary`, imperative and lowercase, no trailing period.
- Never rebase, amend shared history or force-push.
- Do not mention external projects in commits, code, docs or comments.
- Before committing, read the complete diff or every changed file.

## Changelog

- Shipped changes get an entry through the `changelog-entry` skill at `.agents/skills/changelog-entry`.
- The changelog is Keep a Changelog format at `docs/changelog.md`, versioned by `version.txt`; its audience is module authors and developers.
- Docs, tooling, comments, formatting and test-only changes get no entry.

## User

- Disagree with reasons: facts, code, cost, breakage. Never "I do not like it"; never silently do wrong.
- The user sets the interface: do not silently rename or remove documented commands, flags, fields or runtime strings.
- The user reviews and runs checks; report what you verified and how.

## Work

- Iterate hard: the project is young, so breaking changes and swaps are fine. Pick the right shape, not the compatible one.
- Go as far as you can: read, run, compile. Never "maybe" or "probably". State what you skipped, why, and what is next.
- Before starting, restate the plan: types, names, paths, breakage, callers. Restate.

## Mechanics

- Validate touched crates with Cargo and report the exact commands: `cargo fmt --all -- --check`, `cargo check`, `cargo test`, `cargo clippy --workspace --all-targets -- -D warnings`.
- Validate Android with `./gradlew` and report the exact tasks.
- stdout is the contract; errors and progress go to stderr.
- Ad-hoc temp files start with `__`, stay in the repository root, and are deleted after use.
- Commits are part of the task; no other history-changing git commands. No `cargo clean`.
- Never assume the layout: check before picking a path.
- Compile what you claim. Never report a check you did not run.
