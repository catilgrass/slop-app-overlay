use std::fs;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_slop-ovl");
const MODULE: &str = "com.example.hello";

fn cli(cwd: &Path) -> Command {
    let mut command = Command::new(BIN);
    command.current_dir(cwd);
    command
}

fn output(command: &mut Command) -> Output {
    let output = command.output().expect("run slop-ovl");
    assert!(
        output.status.code().is_some(),
        "slop-ovl did not exit: {output:?}"
    );
    output
}

fn json(output: Output) -> Value {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("structured result")
}

fn initialized_project() -> tempfile::TempDir {
    let directory = tempdir().expect("temp dir");
    let init = output(cli(directory.path()).arg("init"));
    assert!(init.status.success());
    directory
}

// Device selection tests need a shell script that stands in for adb.
#[cfg(unix)]
fn fake_adb(directory: &Path, devices: Option<&str>) -> PathBuf {
    let bin = directory.join("fake-bin");
    fs::create_dir_all(&bin).expect("fake bin directory");
    let adb = bin.join("adb");
    let devices = devices.unwrap_or("List of devices attached\n");
    let script = format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$*\" >> \"$SLOP_TEST_ADB_LOG\"\n\
         case \"$*\" in\n\
           *\"devices -l\"*) printf '{devices}' ;;\n\
           *\"get-state\"*) printf 'device\\n' ;;\n\
         esac\n\
         exit 0\n"
    );
    fs::write(&adb, script).expect("write fake adb");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mut permissions = fs::metadata(&adb).expect("adb metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&adb, permissions).expect("adb permissions");
    }
    bin
}

#[cfg(unix)]
fn with_fake_adb<'a>(command: &'a mut Command, bin: &Path, log: &Path) -> &'a mut Command {
    let path = std::env::var("PATH").unwrap_or_default();
    command
        .env("PATH", format!("{}:{path}", bin.display()))
        .env("SLOP_TEST_ADB_LOG", log)
        .env_remove("ANDROID_SERIAL")
        .env_remove("ADB_SERIAL")
}

#[test]
fn init_creates_a_project_with_a_working_scaffold() {
    let directory = initialized_project();
    assert!(!directory.path().join(MODULE).exists());
    assert!(directory.path().join("modules").join(MODULE).is_dir());
    assert!(directory.path().join("fixtures").join(MODULE).is_dir());

    let test = json(output(cli(directory.path()).args(["test", "--json"])));
    assert_eq!(test["ok"], Value::Bool(true));
    assert_eq!(test["modules"][0]["valid"], Value::Bool(true));

    let build = json(output(cli(directory.path()).args(["build", "--json"])));
    assert_eq!(build["ok"], Value::Bool(true));
    let archive = build["archives"][0]["path"].as_str().expect("archive path");
    assert!(Path::new(archive).is_file());

    let run = json(output(cli(directory.path()).args([
        "run",
        "--fixture",
        "home",
        "--act",
        "continue",
        "--json",
    ])));
    assert_eq!(run["ok"], Value::Bool(true));
    assert_eq!(run["runs"][0]["matched"], Value::String("home".to_string()));
    assert_eq!(
        run["runs"][0]["act"]["action"],
        Value::String("continue".to_string())
    );
}

#[test]
fn test_reports_fixture_failure_and_exits_nonzero() {
    let directory = initialized_project();
    let expected = directory
        .path()
        .join("fixtures")
        .join(MODULE)
        .join("home.expected.json");
    let text = fs::read_to_string(&expected).expect("expected file");
    fs::write(&expected, text.replace("示例页面", "别的页面")).expect("write expected");

    let result = output(cli(directory.path()).args(["test", "--json"]));
    assert_eq!(result.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&result.stdout).expect("structured result");
    assert_eq!(value["ok"], Value::Bool(false));
    assert!(
        !value["fixtures"][0]["errors"]
            .as_array()
            .expect("fixture errors")
            .is_empty()
    );
}

#[test]
fn create_creates_a_named_project_and_refuses_a_non_empty_directory() {
    let parent = tempdir().expect("temp dir");
    let target = parent.path().join("hello-project");
    let created = json(output(
        cli(parent.path()).arg("create").arg(&target).arg("--json"),
    ));
    assert_eq!(created["ok"], Value::Bool(true));
    assert!(target.join("modules").is_dir());

    let refused = output(cli(parent.path()).arg("create").arg(&target));
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("not empty"));
}

#[test]
fn quiet_hides_success_keeps_failures_and_preserves_json() {
    let directory = initialized_project();
    let success = output(cli(directory.path()).args(["test", "--quiet"]));
    assert!(success.status.success());
    assert!(success.stdout.is_empty());
    assert!(success.stderr.is_empty());

    let failure = output(cli(directory.path()).args(["test", "missing", "--quiet"]));
    assert_eq!(failure.status.code(), Some(2));
    assert!(failure.stdout.is_empty());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("unknown module"));

    let structured =
        output(cli(directory.path()).args(["test", "--quiet", "--json", "--no-pager", "--no-log"]));
    assert!(structured.status.success());
    let value: Value = serde_json::from_slice(&structured.stdout).expect("structured result");
    assert_eq!(value["ok"], Value::Bool(true));
}

#[test]
fn run_reports_action_errors_without_touching_a_device() {
    let directory = initialized_project();
    let result = output(cli(directory.path()).args([
        "run",
        "--fixture",
        "home",
        "--act",
        "missing",
        "--json",
    ]));
    assert_eq!(result.status.code(), Some(1));
    let value: Value = serde_json::from_slice(&result.stdout).expect("structured result");
    assert_eq!(value["ok"], Value::Bool(false));
    assert_eq!(value["code"], Value::from(1));
}

#[cfg(unix)]
#[test]
fn install_reports_a_missing_phone_without_touching_adb_devices() {
    let directory = initialized_project();
    let bin = fake_adb(directory.path(), None);
    let log = directory.path().join("adb.log");
    let result = output(with_fake_adb(
        cli(directory.path()).arg("install"),
        &bin,
        &log,
    ));
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("no usable phone"));
    assert!(
        fs::read_to_string(&log)
            .expect("adb log")
            .contains("devices -l")
    );
}

#[cfg(unix)]
#[test]
fn install_deploys_to_a_fake_debug_host() {
    let directory = initialized_project();
    let bin = fake_adb(
        directory.path(),
        Some("List of devices attached\nFAKE123\tdevice\n"),
    );
    let log = directory.path().join("adb.log");
    let result = output(with_fake_adb(
        cli(directory.path()).args(["install", "--json"]),
        &bin,
        &log,
    ));
    let value: Value = serde_json::from_slice(&result.stdout).expect("structured result");
    assert_eq!(value["ok"], Value::Bool(true));
    assert_eq!(value["modules"][0], Value::String(MODULE.to_string()));
    let log = fs::read_to_string(&log).expect("adb log");
    assert!(log.contains("run-as com.catilgrass.slopovl"));
    assert!(log.contains("am start -n com.catilgrass.slopovl/.MainActivity"));
}
