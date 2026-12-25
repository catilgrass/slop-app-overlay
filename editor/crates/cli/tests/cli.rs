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
    assert!(stdout.contains("actions: 10"));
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

fn module_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("modules/com.example.slop")
}
