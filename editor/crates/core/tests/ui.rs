use slop_core::parse_module;

const YAML: &str = r"
id: com.example.test
name: Test
version: 1.0.0
api: 1
packages: [com.example.test]
author: tester
license: MIT
description: test module
screens:
  - id: home
    ui: home
    match: { text: Home }
";

const UI: &str = r#"
<ui>
  <screen id="home">
    <header title="Home"/>
  </screen>
</ui>
"#;

#[test]
fn rejects_invalid_xml_and_doctype() {
    let invalid = parse_module(YAML, "<ui>");
    assert!(invalid.module.is_none());
    assert!(
        invalid
            .errors
            .iter()
            .any(|error| error.message.contains("invalid XML"))
    );
    let doctype = parse_module(YAML, "<!DOCTYPE ui><ui/>");
    assert!(doctype.module.is_none());
    assert!(
        doctype
            .errors
            .iter()
            .any(|error| error.message.contains("DOCTYPE"))
    );
}

#[test]
fn rejects_unknown_ui_screen() {
    let yaml = YAML.replace("ui: home", "ui: missing");
    let result = parse_module(&yaml, UI);
    assert!(result.module.is_none());
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("unknown UI screen"))
    );
}

#[test]
fn rejects_namespaces() {
    let ui = r#"<ui xmlns="urn:test"><screen id="home"><header title="Home"/></screen></ui>"#;
    let result = parse_module(YAML, ui);
    assert!(result.module.is_none());
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("namespaces"))
    );
}

#[test]
fn rejects_unknown_data_and_action_references() {
    let ui = r#"
<ui>
  <screen id="home">
    <header title="Home"/>
    <metrics>
      <metric id="balance" label="Balance" valueRef="balance" unit="元" precision="2"/>
    </metrics>
    <actions layout="list">
      <action id="go" label="Go" icon="home"/>
    </actions>
  </screen>
</ui>
"#;
    let result = parse_module(YAML, ui);
    assert!(result.module.is_none());
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("unknown data id"))
    );
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.message.contains("unknown action id"))
    );
}

#[test]
fn warns_about_unused_data_and_actions() {
    let yaml = format!(
        "{YAML}    data:
      - id: unused
        value: unused
    actions:
      - id: unused
"
    );
    let result = parse_module(&yaml, UI);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.message.contains("is not used"))
    );
}
