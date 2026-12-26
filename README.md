# Slop App Overlay

Slop App Overlay puts a calm, large-button layer over cluttered Android apps. It
never changes the apps underneath; declarative modules describe screens, values
and the steps that carry a person through a flow.

A module has two files: `module.yaml` holds behavior, and `ui.xml` describes the
overlay interface. The host renders the widgets, owns typography and colors,
and executes the steps through accessibility.

## Layout

- `app/engine`: protocol, selector resolution, module interpretation and validation, pure JVM Kotlin.
- `app/host`: the Android host with its accessibility service, overlays, settings, module import and inspector.
- `app/sample`: the deterministic demo app with package `com.example.slop`.
- `editor/crates/core`: module parsing, validation and preview, shared by the editor and the CLI.
- `editor/crates/app`: the GPUI desktop editor.
- `editor/crates/cli`: module validation and packing.
- `modules/`: shipped modules. The China Mobile module is the real-device reference.
- `fixtures/`, `schema/`: screen fixtures, `module.schema.json` and `ui.xsd`.
- `docs/`: the module authoring guide and the changelog.

## Build

Android builds need JDK 17 and an Android SDK with platform 35 and build tools
35.0.0. Set `ANDROID_HOME` or write `local.properties`.

```sh
cd app
./gradlew test
./gradlew :host:assembleDebug :sample:assembleDebug
./gradlew :host:assembleRelease :sample:assembleRelease
```

The host release build is minified. Release builds write
`*-release-unsigned.apk` unless a signing configuration is supplied.

The editor and CLI need the Linux GUI development libraries for GPUI. They live
in a Cargo workspace under `editor/`.

```sh
cd editor
cargo test --workspace
cargo run -p slop-editor
```

## Script runner

The repository includes its script runner. Run `./run.sh` or `.\run.ps1` to
list the tasks, or pass a task name. The tasks live in `.run/src/bin/`.

```sh
./run.sh run       # start the desktop editor
./run.sh install   # build and install the Android debug apps on the phone
./run.sh hot       # sync the current module files to the phone
```

`install` builds the host and sample debug APKs, installs both on the connected
phone, and opens the host. It ignores Waydroid and emulators. If the overlay
accessibility service was already the only enabled accessibility service, it
refreshes that binding after installing. Other accessibility services are left
alone. Pass a serial as the task argument or set `ANDROID_SERIAL` when more
than one phone is connected.

`hot` copies every module under `modules/` into the debug host's private module
store, marks it enabled, and opens the host. It requires the debug host from
`install`, leaves other installed modules untouched, and does not rebuild the
APK. Module changes appear after the host reloads its modules.

`run` starts `slop-editor` from the Rust workspace. The PowerShell tasks are the
Windows equivalents of the Shell tasks.

## Modules

A module directory contains:

```text
modules/<id>/module.yaml
modules/<id>/ui.xml
modules/<id>/icon.png          optional
```

The host imports `.slop` archives, which are ZIP files containing `module.yaml`,
`ui.xml` and an optional icon. It validates both source files before showing the
import summary and enabling the module.

The shipped [authoring guide](docs/module-authoring.md) covers the full format,
selectors, steps, state, fixtures and validation. The structural rules are in
[schema/module.schema.json](schema/module.schema.json) and
[schema/ui.xsd](schema/ui.xsd).

The [sample module](modules/com.example.slop) and
[China Mobile module](modules/com.greenpoint.android.mc10086.activity) are the
working references. The China Mobile module reads the home balance, data and
voice values, and lets the person pick a recharge amount while leaving payment
in the original app. It targets the latest China Mobile app state as of
2026-12-26; later app updates are not adapted yet.

## CLI and editor

The CLI validates a module directory or one of its files and packs a `.slop`
archive:

```sh
cd editor
cargo run -p slop-cli -- validate ../modules/com.example.slop
cargo run -p slop-cli -- pack ../modules/com.greenpoint.android.mc10086.activity --output /tmp/cmcc.slop
```

`slop validate` reports parser diagnostics, fixture audit warnings and a module
summary. `slop pack` includes `module.yaml`, `ui.xml` and the optional icon.

The desktop editor loads the same modules and fixtures. Its two file tabs edit
`module.yaml` and `ui.xml` together; the previews come from the fixture harness
shared with both the Rust core and the Android JVM engine.
