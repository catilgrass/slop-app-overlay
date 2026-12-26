use std::fs;
use std::path::Path;
use std::process::Command;

use slop_core::release_version;
use tempfile::tempdir;
use zip::ZipArchive;

#[test]
fn validates_a_shipped_module() {
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("validate")
        .arg(module_dir())
        .output()
        .expect("run validate");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("module: com.example.slop"));
    assert!(stdout.contains("name: 示例垃圾应用"));
    assert!(stdout.contains("actions: 12"));
}

#[test]
fn reports_invalid_module_with_failure_code() {
    let root = tempdir().expect("temp dir");
    let file = root.path().join("module.yaml");
    fs::write(
        &file,
        "id: com.example.bad\nname: Broken\nversion: 1.0.0\napi: 1\n",
    )
    .expect("write broken module");
    fs::write(root.path().join("ui.xml"), "<ui/>").expect("write empty interface");
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("validate")
        .arg(&file)
        .output()
        .expect("run validate");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("error:"));
}

#[test]
fn packs_a_module_archive() {
    let root = tempdir().expect("temp dir");
    let archive = root.path().join("module.slop");
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("pack")
        .arg(module_dir())
        .arg("--output")
        .arg(&archive)
        .output()
        .expect("run pack");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        archive.display().to_string()
    );
    let file = fs::File::open(&archive).expect("open archive");
    let mut zip = ZipArchive::new(file).expect("read archive");
    assert!(zip.by_name("module.yaml").is_ok());
    assert!(zip.by_name("ui.xml").is_ok());
}

#[test]
fn prints_the_release_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("--version")
        .output()
        .expect("run version");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("slop {}", release_version())
    );
}

#[test]
fn reports_unreachable_screens() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let module_dir = root.path().join("modules/com.example.audit");
    fs::create_dir_all(&module_dir)?;
    fs::write(
        module_dir.join("module.yaml"),
        r"
id: com.example.audit
name: Audit
version: 1.0.0
api: 1
packages: [com.example.audit]
author: test
license: MIT
description: Audit test
screens:
  - id: first
    ui: first
    match: { text: 继续 }
  - id: second
    ui: second
    match: { text: 继续 }
",
    )?;
    fs::write(
        module_dir.join("ui.xml"),
        r#"
<ui>
  <screen id="first"><header title="First"/></screen>
  <screen id="second"><header title="Second"/></screen>
</ui>
"#,
    )?;
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("validate")
        .arg(&module_dir)
        .output()?;
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("warning: screens[1]:"));
    assert!(stdout.contains("`second` is unreachable"));
    Ok(())
}

#[test]
fn reports_selector_ambiguity_from_fixtures() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let module_dir = root.path().join("modules/com.example.audit");
    let fixture_dir = root.path().join("fixtures/com.example.audit");
    fs::create_dir_all(&module_dir)?;
    fs::create_dir_all(&fixture_dir)?;
    fs::write(
        module_dir.join("module.yaml"),
        r"
id: com.example.audit
name: Audit
version: 1.0.0
api: 1
packages: [com.example.audit]
author: test
license: MIT
description: Audit test
screens:
  - id: home
    ui: home
    match: { text: 继续 }
    data:
      - id: subtitle
        value:
          extract:
            select: { text: 继续 }
            parse: text
",
    )?;
    fs::write(
        module_dir.join("ui.xml"),
        r#"
<ui>
  <screen id="home">
    <header title="Home" subtitleRef="subtitle"/>
  </screen>
</ui>
"#,
    )?;
    fs::write(
        fixture_dir.join("home.screen.json"),
        r#"{
    "api": 1,
    "package": "com.example.audit",
    "activity": "com.example.audit.MainActivity",
    "windowTitle": "Home",
    "secure": false,
    "width": 720,
    "height": 1280,
    "nodes": [
        {
            "id": "n0",
            "parentId": null,
            "text": "继续",
            "desc": null,
            "hint": null,
            "cls": "Button",
            "viewId": "com.example.audit:id/one",
            "bounds": [0, 0, 100, 100],
            "clickable": true,
            "enabled": true,
            "editable": false,
            "password": false
        },
        {
            "id": "n1",
            "parentId": null,
            "text": "继续",
            "desc": null,
            "hint": null,
            "cls": "Button",
            "viewId": "com.example.audit:id/two",
            "bounds": [0, 100, 100, 200],
            "clickable": true,
            "enabled": true,
            "editable": false,
            "password": false
        }
    ]
}"#,
    )?;
    fs::write(
        fixture_dir.join("home.expected.json"),
        r#"{"module":"com.example.audit","state":{},"render":null,"acts":[]}"#,
    )?;
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("validate")
        .arg(&module_dir)
        .output()?;
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("warning: screens[0].data[0].value.extract.select:"));
    assert!(stdout.contains("matches 2 nodes in fixture `com.example.audit/home`"));
    Ok(())
}

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("modules/com.example.slop")
}
