//! The stored ZIP format used by `.slop` module archives.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Packs one module's source files without compression.
pub fn pack(yaml: &str, ui: &str, icon: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer
        .start_file("module.yaml", options)
        .map_err(|error| format!("cannot write module.yaml: {error}"))?;
    writer
        .write_all(yaml.as_bytes())
        .map_err(|error| format!("cannot write module.yaml: {error}"))?;
    writer
        .start_file("ui.xml", options)
        .map_err(|error| format!("cannot write ui.xml: {error}"))?;
    writer
        .write_all(ui.as_bytes())
        .map_err(|error| format!("cannot write ui.xml: {error}"))?;
    if let Some(icon) = icon {
        writer
            .start_file("icon.png", options)
            .map_err(|error| format!("cannot write icon.png: {error}"))?;
        writer
            .write_all(icon)
            .map_err(|error| format!("cannot write icon.png: {error}"))?;
    }
    writer
        .finish()
        .map(Cursor::into_inner)
        .map_err(|error| format!("cannot finish archive: {error}"))
}
