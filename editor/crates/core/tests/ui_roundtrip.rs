use std::fs;
use std::path::Path;

use slop_core::{parse_ui_document, write_ui_document};

#[test]
fn shipped_interfaces_round_trip_through_the_canonical_writer() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let modules = fs::read_dir(root.join("modules"))
        .map_err(|error| format!("cannot read modules: {error}"))?;
    let mut checked = 0;
    for module in modules {
        let directory = module.map_err(|error| error.to_string())?.path();
        if !directory.is_dir() {
            continue;
        }
        let source = fs::read_to_string(directory.join("ui.xml"))
            .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;
        let first = parse_ui_document(&source)?;
        let written = write_ui_document(&first);
        let second = parse_ui_document(&written)?;
        assert_eq!(
            write_ui_document(&second),
            written,
            "{} did not survive a second write",
            directory.display()
        );
        checked += 1;
    }
    assert!(checked > 0, "no module interfaces were checked");
    Ok(())
}
