# slop-ovl

## Introduction

Project command line for creating, testing, dry running, building and installing Slop App Overlay modules. It provides `init`, `create`, `run`, `test`, `build` and `install`, uses the shared core for validation and rendering, and is called by the desktop editor for project operations.

## Boundary

It does not edit source interactively, open a window, capture screens or execute target-app actions. The editor owns visual authoring, the host owns target-app interaction and the shared core owns protocol rules.
