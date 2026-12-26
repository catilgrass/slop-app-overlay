use std::fs;
use std::path::Path;

use slop_core::{ModuleRunner, parse_module};

fn runner(root: &Path, id: &str) -> Result<ModuleRunner, String> {
    let directory = root.join("modules").join(id);
    let yaml = fs::read_to_string(directory.join("module.yaml"))
        .map_err(|error| format!("cannot read {id} module: {error}"))?;
    let ui = fs::read_to_string(directory.join("ui.xml"))
        .map_err(|error| format!("cannot read {id} interface: {error}"))?;
    let parsed = parse_module(&yaml, &ui);
    if !parsed.errors.is_empty() {
        return Err(format!(
            "{id} has {} validation errors",
            parsed.errors.len()
        ));
    }
    let module = parsed
        .module
        .ok_or_else(|| format!("{id} parsed without a module"))?;
    Ok(ModuleRunner::new(module))
}

#[test]
fn module_screens_expose_their_interface_ids() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let sample = runner(&root, "com.example.slop")?;
    assert_eq!(sample.ui_screen_for("home"), Some("home"));
    assert_eq!(sample.ui_screen_for("pay_page"), None);

    let cmcc = runner(&root, "com.greenpoint.android.mc10086.activity")?;
    assert_eq!(
        cmcc.ui_screen_for("cmcc_recharge_editing"),
        Some("cmcc_recharge")
    );
    assert_eq!(cmcc.ui_screen_for("cmcc_data_zone"), None);
    Ok(())
}
