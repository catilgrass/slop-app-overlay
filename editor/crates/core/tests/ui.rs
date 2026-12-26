use slop_core::{
    Layout, ModuleDefinition, ModuleRunner, RenderView, State, parse_module, parse_screen_model,
};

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

const TWO_SCREEN_YAML: &str = r"
id: com.example.test
name: Test
version: 1.0.0
api: 1
packages: [com.example.test]
author: tester
license: MIT
description: test module
screens:
  - id: first
    ui: first
    match: { text: First }
  - id: second
    ui: second
    match: { text: Second }
";

const TWO_SCREEN_UI: &str = r#"
<ui>
  <screen id="first">
    <header title="First"/>
  </screen>
  <screen id="second">
    <header title="Second"/>
  </screen>
</ui>
"#;

const PAGER_UI: &str = r#"
<ui>
  <screen id="home">
    <header title="Home"/>
    <actions layout="pager">
      <action id="one" label="One" icon="home"/>
      <action id="two" label="Two" icon="phone"/>
      <action id="three" label="Three" icon="bolt"/>
    </actions>
  </screen>
</ui>
"#;

const PAGER_FOUR_UI: &str = r#"
<ui>
  <screen id="home">
    <header title="Home"/>
    <actions layout="pager">
      <action id="one" label="One" icon="home"/>
      <action id="two" label="Two" icon="phone"/>
      <action id="three" label="Three" icon="bolt"/>
      <action id="four" label="Four" icon="help"/>
    </actions>
  </screen>
</ui>
"#;

const HUE_UI: &str = r#"
<ui>
  <screen id="home">
    <header title="Home"/>
    <actions layout="list">
      <action id="zero" label="Zero" icon="home" hue="0"/>
      <action id="max" label="Max" icon="phone" hue="359"/>
      <action id="plain" label="Plain" icon="bolt"/>
    </actions>
  </screen>
</ui>
"#;

const SCREEN: &str = r#"{
  "api": 1,
  "package": "com.example.test",
  "activity": "com.example.test.MainActivity",
  "windowTitle": "Test",
  "secure": false,
  "width": 1080,
  "height": 1920,
  "nodes": [
    {
      "id": "n0",
      "parentId": null,
      "text": "Home",
      "desc": null,
      "hint": null,
      "cls": "TextView",
      "viewId": null,
      "bounds": [0, 0, 100, 100],
      "clickable": false,
      "enabled": true,
      "editable": false,
      "password": false
    }
  ]
}"#;

fn module_with_actions(ids: &[&str]) -> String {
    let mut yaml = String::from(
        r"id: com.example.test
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
    actions:
",
    );
    for id in ids {
        yaml.push_str("      - id: ");
        yaml.push_str(id);
        yaml.push('\n');
    }
    yaml
}

fn parse_valid_module(yaml: &str, ui: &str) -> Result<ModuleDefinition, String> {
    let result = parse_module(yaml, ui);
    if !result.errors.is_empty() {
        return Err(format!("module has errors: {:?}", result.errors));
    }
    if !result.warnings.is_empty() {
        return Err(format!("module has warnings: {:?}", result.warnings));
    }
    result.module.ok_or_else(|| "module is missing".to_owned())
}

fn render_view(module: ModuleDefinition) -> Result<RenderView, String> {
    let screen = parse_screen_model(SCREEN)?;
    let runner = ModuleRunner::new(module);
    let result = runner
        .render(&screen, &State::default())
        .ok_or_else(|| "screen did not match".to_owned())?;
    result
        .view
        .ok_or_else(|| "matched screen has no view".to_owned())
}

fn hue_ui(raw: &str) -> String {
    format!(
        r#"<ui>
  <screen id="home">
    <header title="Home"/>
    <actions layout="list">
      <action id="go" label="Go" icon="home" hue="{raw}"/>
    </actions>
  </screen>
</ui>"#
    )
}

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

#[test]
fn home_defaults_to_the_first_screen() -> Result<(), String> {
    let module = parse_valid_module(TWO_SCREEN_YAML, TWO_SCREEN_UI)?;
    assert_eq!(module.home(), "first");
    Ok(())
}

#[test]
fn home_accepts_a_known_screen() -> Result<(), String> {
    let yaml = TWO_SCREEN_YAML.replace("screens:", "home: second\nscreens:");
    let module = parse_valid_module(&yaml, TWO_SCREEN_UI)?;
    assert_eq!(module.home(), "second");
    Ok(())
}

#[test]
fn home_rejects_an_unknown_screen() {
    let yaml = TWO_SCREEN_YAML.replace("screens:", "home: missing\nscreens:");
    let result = parse_module(&yaml, TWO_SCREEN_UI);
    assert!(result.module.is_none());
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.path == "home"
                && error.message.contains("unknown screen id `missing`")),
        "{:?}",
        result.errors
    );
}

#[test]
fn accepts_pager_layout_with_three_actions() -> Result<(), String> {
    let yaml = module_with_actions(&["one", "two", "three"]);
    let module = parse_valid_module(&yaml, PAGER_UI)?;
    let view = render_view(module)?;
    assert_eq!(view.layout, Layout::Pager);
    assert_eq!(view.actions.len(), 3);
    let json = serde_json::to_value(&view).map_err(|error| error.to_string())?;
    assert_eq!(json["layout"].as_str(), Some("pager"));
    Ok(())
}

#[test]
fn rejects_pager_layout_with_more_than_three_actions() {
    let yaml = module_with_actions(&["one", "two", "three", "four"]);
    let result = parse_module(&yaml, PAGER_FOUR_UI);
    assert!(result.module.is_none());
    assert!(
        result.errors.iter().any(|error| {
            error.path == "ui.xml screen[home].actions"
                && error.message == "at most 3 actions in pager layout"
        }),
        "{:?}",
        result.errors
    );
}

#[test]
fn accepts_action_hue_at_both_bounds() -> Result<(), String> {
    let yaml = module_with_actions(&["zero", "max", "plain"]);
    let module = parse_valid_module(&yaml, HUE_UI)?;
    let view = render_view(module)?;
    let hues = view
        .actions
        .iter()
        .map(|action| action.hue)
        .collect::<Vec<_>>();
    assert_eq!(hues, vec![Some(0), Some(359), None]);
    let json = serde_json::to_value(&view).map_err(|error| error.to_string())?;
    assert_eq!(json["layout"].as_str(), Some("list"));
    let actions = json["actions"]
        .as_array()
        .ok_or_else(|| "actions must be an array".to_owned())?;
    let hues = actions
        .iter()
        .map(|action| action.get("hue").and_then(|value| value.as_u64()))
        .collect::<Vec<_>>();
    assert_eq!(hues, vec![Some(0), Some(359), None]);
    Ok(())
}

#[test]
fn rejects_action_hue_outside_the_range_or_non_integer() {
    let yaml = module_with_actions(&["go"]);
    for (raw, message) in [
        ("-1", "must be at least 0"),
        ("360", "must be at most 359"),
        ("1.5", "must be an integer"),
    ] {
        let result = parse_module(&yaml, &hue_ui(raw));
        assert!(result.module.is_none(), "hue {raw} was accepted");
        assert!(
            result.errors.iter().any(|error| {
                error.path == "ui.xml screen[home].actions[0].hue"
                    && error.message.contains(message)
            }),
            "hue {raw}: {:?}",
            result.errors
        );
    }
}
