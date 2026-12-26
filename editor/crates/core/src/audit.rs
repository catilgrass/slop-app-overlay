//! Static reachability and selector ambiguity checks.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::diagnostic::Diagnostic;
use crate::parse_screen::ScreenModel;
use crate::protocol::{
    ModuleDefinition, ScreenDefinition, ScreenMatch, Selector, State, Step, ValueSource,
};

/// One named screen snapshot used while auditing selectors.
#[derive(Debug, Clone)]
pub struct AuditScreen {
    /// Fixture name included in diagnostics.
    pub name: String,
    /// Parsed screen snapshot.
    pub screen: ScreenModel,
}

/// Audits a valid module for unreachable screens and selectors with multiple matches.
#[must_use]
pub fn audit_module(module: &ModuleDefinition, screens: &[AuditScreen]) -> Vec<Diagnostic> {
    let mut warnings = Vec::new();
    audit_reachability(module, &mut warnings);
    audit_selectors(module, screens, &mut warnings);
    warnings
}

fn audit_reachability(module: &ModuleDefinition, warnings: &mut Vec<Diagnostic>) {
    let state_values = action_state_values(module);
    let mut reachable = vec![true; module.screens.len()];
    for (index, screen) in module.screens.iter().enumerate() {
        for (key, expected) in &screen.when_state {
            let Some(values) = state_values.get(key.as_str()) else {
                continue;
            };
            if !values.iter().any(|value| state_value_eq(value, expected)) {
                reachable[index] = false;
                warnings.push(Diagnostic {
                    path: format!("screens[{index}].whenState.{key}"),
                    message: format!(
                        "no action sets `{key}` to {expected}; screen `{}` can never match",
                        screen.id
                    ),
                });
            }
        }
    }
    for (index, screen) in module.screens.iter().enumerate() {
        if !reachable[index] {
            continue;
        }
        let mut shadowing = None;
        for (earlier_index, earlier) in module.screens.iter().enumerate().take(index) {
            if reachable[earlier_index] && screen_shadows(earlier, screen) {
                shadowing = Some(earlier_index);
                break;
            }
        }
        let Some(earlier_index) = shadowing else {
            continue;
        };
        reachable[index] = false;
        warnings.push(Diagnostic {
            path: format!("screens[{index}]"),
            message: format!(
                "screen `{}` is unreachable because earlier screen `{}` always matches first",
                screen.id, module.screens[earlier_index].id
            ),
        });
    }
}

fn action_state_values(module: &ModuleDefinition) -> BTreeMap<&str, Vec<&Value>> {
    let mut values: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for screen in &module.screens {
        let Some(view) = &screen.view else {
            continue;
        };
        for action in &view.actions {
            for (key, value) in &action.state {
                values.entry(key.as_str()).or_default().push(value);
            }
        }
    }
    values
}

fn screen_shadows(earlier: &ScreenDefinition, later: &ScreenDefinition) -> bool {
    state_implies(&earlier.when_state, &later.when_state)
        && match_implies(&earlier.matcher, &later.matcher)
}

fn state_implies(earlier: &State, later: &State) -> bool {
    earlier.iter().all(|(key, expected)| {
        later
            .get(key)
            .is_some_and(|actual| state_value_eq(actual, expected))
    })
}

fn match_implies(earlier: &ScreenMatch, later: &ScreenMatch) -> bool {
    if let Some(text) = &earlier.text
        && later.text.as_ref() != Some(text)
    {
        return false;
    }
    if let Some(needle) = &earlier.text_contains
        && !match_guarantees_text_contains(later, needle)
    {
        return false;
    }
    if let Some(desc) = &earlier.desc
        && later.desc.as_ref() != Some(desc)
    {
        return false;
    }
    if let Some(needle) = &earlier.desc_contains
        && !match_guarantees_desc_contains(later, needle)
    {
        return false;
    }
    if let Some(view_id) = &earlier.view_id
        && later.view_id.as_ref() != Some(view_id)
    {
        return false;
    }
    if let Some(class_name) = &earlier.class_name
        && later
            .class_name
            .as_deref()
            .is_none_or(|candidate| simple_class(candidate) != simple_class(class_name))
    {
        return false;
    }
    if let Some(clickable) = earlier.clickable
        && later.clickable != Some(clickable)
    {
        return false;
    }
    if let Some(needle) = &earlier.not_text_contains
        && !later
            .not_text_contains
            .as_deref()
            .is_some_and(|forbidden| needle.contains(forbidden))
    {
        return false;
    }
    if let Some(needles) = &earlier.all_text_contains
        && !needles
            .iter()
            .all(|needle| match_guarantees_text_contains(later, needle))
    {
        return false;
    }
    if let Some(needles) = &earlier.any_text_contains
        && !match_guarantees_any_text_contains(later, needles)
    {
        return false;
    }
    true
}

fn match_guarantees_text_contains(later: &ScreenMatch, needle: &str) -> bool {
    later
        .text
        .as_deref()
        .is_some_and(|text| text.contains(needle))
        || later
            .text_contains
            .as_deref()
            .is_some_and(|text| text.contains(needle))
        || later
            .all_text_contains
            .as_deref()
            .is_some_and(|needles| needles.iter().any(|candidate| candidate.contains(needle)))
        || later.any_text_contains.as_deref().is_some_and(|needles| {
            !needles.is_empty() && needles.iter().all(|candidate| candidate.contains(needle))
        })
}

fn match_guarantees_desc_contains(later: &ScreenMatch, needle: &str) -> bool {
    later
        .desc
        .as_deref()
        .is_some_and(|desc| desc.contains(needle))
        || later
            .desc_contains
            .as_deref()
            .is_some_and(|desc| desc.contains(needle))
}

fn match_guarantees_any_text_contains(later: &ScreenMatch, needles: &[String]) -> bool {
    let contains_any = |candidate: &str| needles.iter().any(|needle| candidate.contains(needle));
    if later.text.as_deref().is_some_and(contains_any)
        || later.text_contains.as_deref().is_some_and(contains_any)
        || later
            .all_text_contains
            .as_deref()
            .is_some_and(|list| list.iter().any(|candidate| contains_any(candidate)))
    {
        return true;
    }
    let Some(any) = &later.any_text_contains else {
        return false;
    };
    !any.is_empty() && any.iter().all(|candidate| contains_any(candidate))
}

fn simple_class(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn state_value_eq(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        _ => left == right,
    }
}

fn audit_selectors(
    module: &ModuleDefinition,
    screens: &[AuditScreen],
    warnings: &mut Vec<Diagnostic>,
) {
    for (screen_index, screen) in module.screens.iter().enumerate() {
        let Some(view) = &screen.view else {
            continue;
        };
        if let Some(subtitle) = &view.subtitle {
            check_value_source(
                subtitle,
                &format!("screens[{screen_index}].view.subtitle"),
                screens,
                warnings,
            );
        }
        for (metric_index, metric) in view.metrics.iter().enumerate() {
            check_value_source(
                &metric.value,
                &format!("screens[{screen_index}].view.metrics[{metric_index}].value"),
                screens,
                warnings,
            );
            if let Some(progress) = &metric.progress {
                let base = format!("screens[{screen_index}].view.metrics[{metric_index}].progress");
                check_value_source(
                    &progress.current,
                    &format!("{base}.current"),
                    screens,
                    warnings,
                );
                check_value_source(&progress.total, &format!("{base}.total"), screens, warnings);
            }
        }
        for (action_index, action) in view.actions.iter().enumerate() {
            for (step_index, step) in action.steps.iter().enumerate() {
                check_step(
                    step,
                    &format!(
                        "screens[{screen_index}].view.actions[{action_index}].steps[{step_index}]"
                    ),
                    screens,
                    warnings,
                );
            }
        }
    }
}

fn check_value_source(
    source: &ValueSource,
    path: &str,
    screens: &[AuditScreen],
    warnings: &mut Vec<Diagnostic>,
) {
    if let ValueSource::Extract { selector, .. } = source {
        check_selector(
            selector,
            &format!("{path}.extract.select"),
            screens,
            warnings,
        );
    }
}

fn check_step(step: &Step, path: &str, screens: &[AuditScreen], warnings: &mut Vec<Diagnostic>) {
    match step {
        Step::Click { select } => {
            check_selector(select, &format!("{path}.click"), screens, warnings);
        }
        Step::Tap {
            select: Some(select),
            ..
        } => {
            check_selector(select, &format!("{path}.tap"), screens, warnings);
        }
        Step::WaitFor { select, .. } => {
            check_selector(select, &format!("{path}.waitFor"), screens, warnings);
        }
        Step::Scroll { select, .. } => {
            check_selector(select, &format!("{path}.scroll"), screens, warnings);
        }
        Step::Tap { select: None, .. }
        | Step::Back
        | Step::Wait { .. }
        | Step::Call { .. }
        | Step::OpenUri { .. } => {}
    }
}

fn check_selector(
    selector: &Selector,
    path: &str,
    screens: &[AuditScreen],
    warnings: &mut Vec<Diagnostic>,
) {
    for audit_screen in screens {
        let screen = &audit_screen.screen;
        if screen.secure || screen.nodes.iter().any(|node| node.password.0) {
            continue;
        }
        let count = selector.match_count(screen);
        if count > 1 {
            warnings.push(Diagnostic {
                path: path.to_owned(),
                message: format!(
                    "selector matches {count} nodes in fixture `{}`; make it more specific",
                    audit_screen.name
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AuditScreen, audit_module};
    use crate::parse_module::parse_module;
    use crate::parse_screen::parse_screen_model;
    use crate::protocol::ModuleDefinition;

    const SCREEN_WITH_TWO_MATCHES: &str = r#"{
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
    }"#;

    fn parse_valid_module(yaml: &str) -> ModuleDefinition {
        let result = parse_module(yaml);
        // PANIC: test modules must be valid; the errors identify the broken test input.
        let Some(module) = result.module else {
            panic!("test module has errors: {:?}", result.errors);
        };
        module
    }

    #[test]
    fn warns_about_shadowed_screens() {
        let module = parse_valid_module(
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
    match: { text: 继续 }
    view: { title: 第一页 }
  - id: second
    match: { text: 继续 }
    view: { title: 第二页 }
",
        );
        let warnings = audit_module(&module, &[]);
        assert!(warnings.iter().any(|warning| {
            warning.message.contains("earlier screen")
                && warning.message.contains("`second` is unreachable")
        }));
    }

    #[test]
    fn warns_about_state_values_no_action_writes() {
        let module = parse_valid_module(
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
    match: { text: 首页 }
    view:
      title: 首页
      actions:
        - id: start
          label: 开始
          icon: phone
          state: { flow: start }
  - id: done
    whenState: { flow: done }
    match: { text: 完成 }
    view: { title: 完成 }
",
        );
        let warnings = audit_module(&module, &[]);
        assert!(warnings.iter().any(|warning| {
            warning.path == "screens[1].whenState.flow"
                && warning.message.contains("no action sets `flow`")
        }));
    }

    #[test]
    fn warns_about_selectors_with_multiple_matches() {
        let module = parse_valid_module(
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
    match: { text: 继续 }
    view:
      title: Home
      subtitle:
        extract:
          select: { text: 继续 }
          parse: text
",
        );
        // UNWRAP: the embedded screen is a valid snapshot for this test.
        let screen = parse_screen_model(SCREEN_WITH_TWO_MATCHES).expect("valid screen");
        let screens = [AuditScreen {
            name: "com.example.audit/home".to_string(),
            screen,
        }];
        let warnings = audit_module(&module, &screens);
        assert!(warnings.iter().any(|warning| {
            warning.path == "screens[0].view.subtitle.extract.select"
                && warning.message.contains("matches 2 nodes")
        }));
    }
}
