//! Starter project files for `init` and `create`.

use std::fs;
use std::path::{Path, PathBuf};

pub const SAMPLE_MODULE_ID: &str = "com.example.hello";

const MODULE_YAML: &str = r"id: com.example.hello
name: 示例应用
version: 1.0.0
api: 1
packages:
  - com.example.hello
author: Slop
license: MIT
description: Starter module for a target app page.
home: home
screens:
  - id: home
    ui: home
    match:
      text: 打开示例
    actions:
      - id: continue
        steps:
          - click: { text: 继续 }
";

const UI_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ui>
  <screen id="home">
    <header title="示例页面"/>
    <actions layout="list">
      <action id="continue" label="继续" icon="confirm" style="primary"/>
    </actions>
  </screen>
</ui>
"#;

const HOME_SCREEN: &str = r#"{
  "api": 1,
  "package": "com.example.hello",
  "activity": "com.example.hello.MainActivity",
  "windowTitle": "示例应用",
  "secure": false,
  "width": 1080,
  "height": 2344,
  "nodes": [
    {
      "id": "n0",
      "parentId": null,
      "text": null,
      "desc": null,
      "hint": null,
      "cls": "FrameLayout",
      "viewId": "com.example.hello:id/root",
      "bounds": [0, 0, 1080, 2344],
      "clickable": false,
      "enabled": true,
      "editable": false,
      "password": false
    },
    {
      "id": "n1",
      "parentId": "n0",
      "text": "打开示例",
      "desc": null,
      "hint": null,
      "cls": "TextView",
      "viewId": "com.example.hello:id/title",
      "bounds": [40, 160, 1040, 260],
      "clickable": false,
      "enabled": true,
      "editable": false,
      "password": false
    },
    {
      "id": "n2",
      "parentId": "n0",
      "text": "继续",
      "desc": null,
      "hint": null,
      "cls": "Button",
      "viewId": "com.example.hello:id/continue",
      "bounds": [40, 300, 1040, 420],
      "clickable": true,
      "enabled": true,
      "editable": false,
      "password": false
    }
  ]
}
"#;

const HOME_EXPECTED: &str = r#"{
  "module": "com.example.hello",
  "state": {},
  "render": {
    "matched": "home",
    "view": {
      "title": "示例页面",
      "layout": "list",
      "metrics": [],
      "actions": [
        {
          "id": "continue",
          "label": "继续",
          "icon": "confirm",
          "style": "primary"
        }
      ]
    }
  },
  "acts": [
    {
      "action": "continue",
      "result": {
        "steps": [
          {
            "op": "click",
            "select": {
              "text": "继续"
            }
          }
        ],
        "state": {}
      }
    }
  ]
}
"#;

/// The files written by a project scaffold.
pub struct CreatedProject {
    pub root: PathBuf,
    pub module: String,
    pub files: Vec<PathBuf>,
}

/// Initializes a project in the current directory.
pub fn init_current() -> Result<CreatedProject, String> {
    let root = std::env::current_dir()
        .map_err(|error| format!("cannot read the current directory: {error}"))?;
    if root.join("modules").exists() {
        return Err(format!("{} already contains a project", root.display()));
    }
    scaffold(&root)
}

/// Creates a new project directory, or initializes an empty one.
pub fn create_at(path: &Path) -> Result<CreatedProject, String> {
    if path.exists() {
        if !path.is_dir() {
            return Err(format!("{} is not a directory", path.display()));
        }
        let mut entries = fs::read_dir(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if entries.next().is_some() {
            return Err(format!("{} is not empty", path.display()));
        }
    } else {
        fs::create_dir_all(path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    }
    scaffold(path)
}

fn scaffold(root: &Path) -> Result<CreatedProject, String> {
    let module_dir = root.join("modules").join(SAMPLE_MODULE_ID);
    let fixture_dir = root.join("fixtures").join(SAMPLE_MODULE_ID);
    let files = [
        (module_dir.join("module.yaml"), MODULE_YAML),
        (module_dir.join("ui.xml"), UI_XML),
        (fixture_dir.join("home.screen.json"), HOME_SCREEN),
        (fixture_dir.join("home.expected.json"), HOME_EXPECTED),
    ];

    for (path, _) in &files {
        if path.exists() {
            return Err(format!("{} already exists", path.display()));
        }
    }

    fs::create_dir_all(&module_dir)
        .map_err(|error| format!("cannot create {}: {error}", module_dir.display()))?;
    fs::create_dir_all(&fixture_dir)
        .map_err(|error| format!("cannot create {}: {error}", fixture_dir.display()))?;
    for (path, contents) in &files {
        fs::write(path, contents)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    ignore_build_directory(root)?;

    Ok(CreatedProject {
        root: root.to_path_buf(),
        module: SAMPLE_MODULE_ID.to_string(),
        files: files.into_iter().map(|(path, _)| path).collect(),
    })
}

fn ignore_build_directory(root: &Path) -> Result<(), String> {
    let path = root.join(".gitignore");
    let mut contents = if path.exists() {
        fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?
    } else {
        String::new()
    };
    if contents.lines().any(|line| {
        let line = line.trim();
        line == "build/" || line == "/build/"
    }) {
        return Ok(());
    }
    if !contents.is_empty() && !contents.ends_with('\n') {
        contents.push('\n');
    }
    contents.push_str("/build/\n");
    fs::write(&path, contents).map_err(|error| format!("cannot write {}: {error}", path.display()))
}
