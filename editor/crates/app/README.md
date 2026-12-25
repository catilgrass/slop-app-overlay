# slop-editor

## Introduction

The GPUI desktop editor for Slop App Overlay modules. It lists the modules in a project, edits their YAML, shows validation diagnostics and previews fixture renders.

## Boundary

It does not run Android apps, execute module steps, import .slop archives or capture device screens. The shared core owns parsing and rendering, and the CLI owns archive packing.
