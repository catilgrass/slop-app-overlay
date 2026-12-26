# slop-editor

## Introduction

The GPUI desktop editor for Slop App Overlay modules. It starts with a project list stored in `~/.config/sovl/editor.projects.yaml`, and uses the system folder picker to create projects through `slop-ovl` and to import existing projects. It opens a selected project in visual mode to edit interface screens in `ui.xml`, keeps a source mode for YAML and XML with syntax highlighting, lists project modules, shows validation diagnostics and previews fixture renders. Project commands for fixture runs, tests, builds and ADB installation are invoked through `slop-ovl`.

## Boundary

It does not run Android apps, execute module steps, import `.slop` archives, communicate with ADB or capture device screens. The shared core owns parsing, rendering and interface document write-back, `slop-ovl` owns project commands and deployment, and the Android host owns target-app interaction.
