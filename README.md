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
- `editor/crates/core`: module parsing, validation, interface document write-back and preview, shared by the editor and the command lines.
- `editor/crates/app`: the GPUI desktop editor.
- `editor/crates/cli`: module validation and packing.
- `editor/crates/ovl`: project commands for initialization, fixture runs, validation, packaging and ADB installation.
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
./run.sh run       # build slop-ovl and start the desktop editor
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

`run` builds `slop-ovl` and starts `slop-editor` from the Rust workspace. The
PowerShell tasks are the Windows equivalents of the Shell tasks.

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

The `slop` CLI validates a module directory or one of its files and packs a `.slop`
archive:

```sh
cd editor
cargo run -p slop-cli -- validate ../modules/com.example.slop
cargo run -p slop-cli -- pack ../modules/com.greenpoint.android.mc10086.activity --output /tmp/cmcc.slop
```

`slop validate` reports parser diagnostics, fixture audit warnings and a module
summary. `slop pack` includes `module.yaml`, `ui.xml` and the optional icon.

The `slop-ovl` CLI manages a project. It finds the project root by looking for
`modules/`. `init` initializes the current directory and `create PATH` creates a
project directory. `test` validates modules and their fixtures. `build` writes
archives under `build/`. `run` renders fixtures without a device, and
`install` packages a module, deploys it to the debug host through ADB and opens
the host. `install` skips Waydroid and emulators and requires one phone or an
explicit `--serial`.

```sh
cargo run -p slop-ovl -- init
cargo run -p slop-ovl -- run com.example.slop --fixture confirm_pay
cargo run -p slop-ovl -- test
cargo run -p slop-ovl -- build
cargo run -p slop-ovl -- install com.example.slop --serial PHONE_SERIAL
```

`slop-ovl --help` lists global output flags such as `--json`, `--quiet`,
`--verbose`, `--no-pager`, `--no-log` and `--no-color`.

The desktop editor starts with a project list stored in
`~/.config/sovl/editor.projects.yaml`. `Create project` opens the system folder
picker for an empty folder and runs `slop-ovl create`; `Import project` adds an
existing project folder to the list. A project row can remove its list record
or delete the project files after confirmation. Open a row to load that project
in the editor, and use the header back button to return. The editor does not
open the current directory automatically.

After a project opens, the editor starts in visual mode. It edits the selected
screen's `ui.xml` fields, including title, subtitle, layout, metric labels, data
keys, units, tone and precision, action labels, icons, styles and hue. When a
fixture matches the screen, the preview uses its real render; otherwise it
shows a design preview. Saving or starting a project command writes `ui.xml` in
canonical form. This keeps confirmation blocks, progress bindings and
unexposed fields, but drops XML comments and the previous formatting. Add or
remove screens and actions, confirmation dialog text, progress bindings and
behavior steps in source mode. The editor runs project operations through
`slop-ovl`; it resolves the binary from `SLOP_OVL_BIN`, next to the editor, or
from `PATH`.

Source mode retains YAML and XML syntax highlighting and both file tabs. The
toolbar switches modes. The shortcuts are:

| Action | Linux and Windows | macOS |
| --- | --- | --- |
| Save | `Ctrl+S` | `Cmd+S` |
| Show `module.yaml` | `Ctrl+1` | `Cmd+1` |
| Show `ui.xml` | `Ctrl+2` | `Cmd+2` |
| Previous module | `Alt+Up` | `Option+Up` |
| Next module | `Alt+Down` | `Option+Down` |
| Toggle source and visual | `Ctrl+Shift+M` | `Cmd+Shift+M` |
| Run the selected fixture | `Ctrl+R` | `Cmd+R` |
| Test the selected module | `Ctrl+Shift+T` | `Cmd+Shift+T` |
| Build the selected module | `Ctrl+Shift+B` | `Cmd+Shift+B` |
| Install the selected module | `Ctrl+Alt+Shift+I` | `Cmd+Option+Shift+I` |
| Cycle the theme | `Ctrl+Shift+L` | `Cmd+Shift+L` |
