//! ADB device selection and debug-host deployment.

use std::process::{Command, Output};

use crate::project::LoadedModule;

/// Package name of the installed host app.
pub const HOST_PACKAGE: &str = "com.catilgrass.slopovl";

/// A selected Android device.
pub struct Device {
    pub serial: String,
}

/// Selects an explicit serial, then the environment serial, then the only usable phone.
pub fn select(explicit: Option<&str>) -> Result<Device, String> {
    let serial = if let Some(serial) = explicit.filter(|serial| !serial.is_empty()) {
        serial.to_string()
    } else if let Some(serial) = std::env::var("ANDROID_SERIAL")
        .or_else(|_| std::env::var("ADB_SERIAL"))
        .ok()
        .filter(|serial| !serial.is_empty())
    {
        serial
    } else {
        only_phone()?
    };

    let output = adb(&serial, &["get-state"])?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != "device" {
        return Err(format!("phone {serial} is not ready"));
    }
    Ok(Device { serial })
}

fn only_phone() -> Result<String, String> {
    let output = Command::new("adb")
        .args(["devices", "-l"])
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    if !output.status.success() {
        return Err(adb_error(&output, "cannot list devices"));
    }
    let mut phones = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut words = line.split_whitespace();
        let Some(serial) = words.next() else {
            continue;
        };
        if words.next() != Some("device") {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.contains("waydroid") || lower.contains("emulator-") {
            continue;
        }
        phones.push(serial.to_string());
    }
    match phones.as_slice() {
        [] => Err("no usable phone found. Connect a phone with USB debugging enabled".to_string()),
        [phone] => Ok(phone.clone()),
        _ => Err(format!(
            "multiple phones found. Pass --serial with one of: {}",
            phones.join(", ")
        )),
    }
}

/// Installs raw module files into the debug host and opens the host to reload them.
pub fn install(device: &Device, modules: &[&LoadedModule]) -> Result<(), String> {
    let host_check = adb(&device.serial, &["shell", "run-as", HOST_PACKAGE, "true"])?;
    if !host_check.status.success() {
        return Err(format!(
            "the debug host {HOST_PACKAGE} is not installed on {}",
            device.serial
        ));
    }

    let stage = format!("/data/local/tmp/slop-ovl-{}", std::process::id());
    let _ = adb(&device.serial, &["shell", "rm", "-rf", &stage]);

    let result = (|| {
        for module in modules {
            let module_stage = format!("{stage}/{}", module.id);
            checked_adb(
                &device.serial,
                &["shell", "mkdir", "-p", &module_stage],
                "cannot create the device staging directory",
            )?;
            for file in ["module.yaml", "ui.xml", "icon.png"] {
                let local = module.directory.join(file);
                if !local.is_file() {
                    if file == "icon.png" {
                        continue;
                    }
                    return Err(format!("{} is missing", local.display()));
                }
                let remote = format!("{module_stage}/{file}");
                checked_adb(
                    &device.serial,
                    &["push", &local.display().to_string(), &remote],
                    "cannot push a module file",
                )?;
            }
        }
        for module in modules {
            let remote = format!(
                "run-as {HOST_PACKAGE} sh -c 'rm -rf files/modules/{id} && mkdir -p files/modules/{id} && cp {stage}/{id}/* files/modules/{id}/ && echo enabled > files/modules/{id}/enabled'",
                id = module.id
            );
            checked_adb(
                &device.serial,
                &["shell", &remote],
                "cannot install a module on the host",
            )?;
        }
        checked_adb(
            &device.serial,
            &[
                "shell",
                "am",
                "start",
                "-n",
                "com.catilgrass.slopovl/.MainActivity",
            ],
            "cannot open the host app",
        )?;
        Ok(())
    })();

    let _ = adb(&device.serial, &["shell", "rm", "-rf", &stage]);
    result
}

fn adb(serial: &str, arguments: &[&str]) -> Result<Output, String> {
    Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))
}

fn checked_adb(serial: &str, arguments: &[&str], message: &str) -> Result<(), String> {
    let output = adb(serial, arguments)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(adb_error(&output, message))
    }
}

fn adb_error(output: &Output, message: &str) -> String {
    let detail = String::from_utf8_lossy(&output.stderr);
    let detail = detail.trim();
    if detail.is_empty() {
        message.to_string()
    } else {
        format!("{message}: {detail}")
    }
}
