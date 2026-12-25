# Slop App Overlay

Slop App Overlay puts a calm, large-button layer over cluttered Android apps. It
never changes the apps underneath; declarative modules describe screens, values
and the steps that carry a person through a flow.

## Layout

- `app/engine`: protocol, selector resolution, module interpretation and validation, pure JVM Kotlin.
- `app/host`: the Android host with its accessibility service, overlays, settings, module import and inspector.
- `app/sample`: the deterministic demo app with package `com.example.slop`.
- `editor/crates/core`: module parsing, validation and preview, shared by the editor and the CLI.
- `editor/crates/app`: the GPUI desktop editor.
- `editor/crates/cli`: module validation and packing.
- `modules/`, `fixtures/`, `schema/`: shipped modules, screen fixtures and the module schema.
- `docs/`: documentation and the changelog.

## Build

Android builds need JDK 17 and an Android SDK with platform 35 and build tools
35.0.0. Set `ANDROID_HOME` or write `local.properties`.

```sh
cd app
./gradlew test
./gradlew :host:assembleDebug :sample:assembleDebug
```

The editor builds need the Linux GUI development libraries for GPUI.

```sh
cd editor
cargo test --workspace
cargo run -p slop-editor
```

## Modules

Modules are YAML files under `modules/<id>/module.yaml`. The host imports them
as `.slop` archives, validates them before enabling, and renders every screen
with its own large-button UI. See the module schema and fixtures for the
shipped contract.
