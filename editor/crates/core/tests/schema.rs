use std::fs;
use std::path::Path;

use serde_json::Value;

#[test]
fn schema_accepts_shipped_modules() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let schema_text = fs::read_to_string(root.join("schema/module.schema.json"))?;
    let schema: Value = serde_json::from_str(&schema_text)?;
    let validator = jsonschema::validator_for(&schema)?;

    let mut checked = 0;
    for entry in fs::read_dir(root.join("modules"))? {
        let directory = entry?.path();
        let module_file = directory.join("module.yaml");
        if !module_file.is_file() {
            continue;
        }
        let yaml = fs::read_to_string(&module_file)?;
        let instance: Value = serde_yaml::from_str(&yaml)?;
        if !validator.is_valid(&instance) {
            let errors = validator
                .iter_errors(&instance)
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!(
                "{} does not match the module schema: {errors}",
                module_file.display()
            )
            .into());
        }
        checked += 1;
    }
    assert!(checked > 0, "no modules were found");
    Ok(())
}
