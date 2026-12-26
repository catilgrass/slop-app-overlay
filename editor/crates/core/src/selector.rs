//! Selector resolution against a screen snapshot.

use std::collections::HashMap;

use crate::parse_screen::{ScreenModel, ScreenNode};
use crate::protocol::{ScreenMatch, Selector};

pub struct NodeIndex<'screen> {
    by_id: HashMap<&'screen str, &'screen ScreenNode>,
    eligible: Vec<&'screen ScreenNode>,
}

impl<'screen> NodeIndex<'screen> {
    pub(crate) fn new(screen: &'screen ScreenModel) -> Self {
        let by_id = screen
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let eligible = screen
            .nodes
            .iter()
            .filter(|node| node.enabled.0)
            .collect::<Vec<_>>();
        Self { by_id, eligible }
    }

    pub(crate) fn eligible(&self) -> &[&'screen ScreenNode] {
        &self.eligible
    }

    fn parent_of(&self, node: &ScreenNode) -> Option<&'screen ScreenNode> {
        node.parent_id
            .as_deref()
            .and_then(|parent_id| self.by_id.get(parent_id).copied())
    }

    fn ancestors_of(&self, node: &ScreenNode) -> Vec<&'screen ScreenNode> {
        let mut result = Vec::new();
        let mut current = self.parent_of(node);
        while let Some(ancestor) = current {
            result.push(ancestor);
            current = self.parent_of(ancestor);
        }
        result
    }

    fn is_descendant_of(&self, node: &ScreenNode, ancestor: &ScreenNode) -> bool {
        self.ancestors_of(node)
            .iter()
            .any(|candidate| candidate.id == ancestor.id)
    }
}

impl Selector {
    pub(crate) fn find_in<'screen>(
        &self,
        index: &NodeIndex<'screen>,
    ) -> Option<&'screen ScreenNode> {
        let wanted = usize::try_from(self.index.unwrap_or(0)).unwrap_or(usize::MAX);
        index
            .eligible()
            .iter()
            .copied()
            .filter(|node| self.matches_node(index, node))
            .nth(wanted)
    }

    pub(crate) fn match_count(&self, screen: &ScreenModel) -> usize {
        let index = NodeIndex::new(screen);
        index
            .eligible()
            .iter()
            .filter(|node| self.matches_node(&index, node))
            .count()
    }

    fn matches_node(&self, index: &NodeIndex<'_>, node: &ScreenNode) -> bool {
        if !node.enabled.0 {
            return false;
        }
        if self
            .text
            .as_deref()
            .is_some_and(|text| node.text.as_deref() != Some(text))
        {
            return false;
        }
        if self
            .text_contains
            .as_deref()
            .is_some_and(|text| !node.text.as_deref().unwrap_or("").contains(text))
        {
            return false;
        }
        if self
            .not_text_contains
            .as_deref()
            .is_some_and(|text| node.text.as_deref().unwrap_or("").contains(text))
        {
            return false;
        }
        if self
            .desc
            .as_deref()
            .is_some_and(|desc| node.desc.as_deref() != Some(desc))
        {
            return false;
        }
        if self
            .desc_contains
            .as_deref()
            .is_some_and(|desc| !node.desc.as_deref().unwrap_or("").contains(desc))
        {
            return false;
        }
        if self
            .view_id
            .as_deref()
            .is_some_and(|wanted| !view_id_matches(node, wanted))
        {
            return false;
        }
        if self
            .class_name
            .as_deref()
            .is_some_and(|wanted| !class_name_matches(node, wanted))
        {
            return false;
        }
        if self
            .clickable
            .is_some_and(|clickable| node.clickable.0 != clickable)
        {
            return false;
        }
        if self.enabled == Some(false) {
            return false;
        }
        if let Some(parent_selector) = &self.parent {
            let Some(parent) = index.parent_of(node) else {
                return false;
            };
            if !parent_selector.matches_node(index, parent) {
                return false;
            }
        }
        if let Some(within_selector) = &self.within
            && !index
                .ancestors_of(node)
                .iter()
                .any(|ancestor| within_selector.matches_node(index, ancestor))
        {
            return false;
        }
        if let Some(card_selector) = &self.card_with {
            let found = index.ancestors_of(node).iter().any(|ancestor| {
                index.eligible().iter().any(|candidate| {
                    candidate.id != node.id
                        && index.is_descendant_of(candidate, ancestor)
                        && card_selector.matches_node(index, candidate)
                })
            });
            if !found {
                return false;
            }
        }
        true
    }
}

impl ScreenMatch {
    pub(crate) fn matches(&self, screen: &ScreenModel) -> bool {
        let index = NodeIndex::new(screen);
        if index.eligible().is_empty() {
            return false;
        }
        let node_fields = self.text.is_some()
            || self.text_contains.is_some()
            || self.desc.is_some()
            || self.desc_contains.is_some()
            || self.view_id.is_some()
            || self.class_name.is_some()
            || self.clickable.is_some();
        if node_fields {
            let selector = Selector {
                text: self.text.clone(),
                text_contains: self.text_contains.clone(),
                desc: self.desc.clone(),
                desc_contains: self.desc_contains.clone(),
                view_id: self.view_id.clone(),
                class_name: self.class_name.clone(),
                clickable: self.clickable,
                ..Selector::default()
            };
            if !index
                .eligible()
                .iter()
                .any(|node| selector.matches_node(&index, node))
            {
                return false;
            }
        }
        if let Some(needle) = &self.not_text_contains
            && index
                .eligible()
                .iter()
                .any(|node| node.text.as_deref().unwrap_or("").contains(needle))
        {
            return false;
        }
        if let Some(needles) = &self.all_text_contains {
            for needle in needles {
                let found = index
                    .eligible()
                    .iter()
                    .any(|node| node.text.as_deref().unwrap_or("").contains(needle));
                if !found {
                    return false;
                }
            }
        }
        if let Some(needles) = &self.any_text_contains {
            let found = index.eligible().iter().any(|node| {
                needles
                    .iter()
                    .any(|needle| node.text.as_deref().unwrap_or("").contains(needle))
            });
            if !found {
                return false;
            }
        }
        true
    }
}

fn view_id_matches(node: &ScreenNode, wanted: &str) -> bool {
    let Some(node_id) = node.view_id.as_deref() else {
        return false;
    };
    node_id == wanted
        || node_id
            .rsplit_once(':')
            .is_some_and(|(_, tail)| tail == wanted)
        || node_id
            .rsplit_once('/')
            .is_some_and(|(_, tail)| tail == wanted)
}

fn class_name_matches(node: &ScreenNode, wanted: &str) -> bool {
    node.class_name.rsplit('.').next() == wanted.rsplit('.').next()
}

#[cfg(test)]
mod tests {
    use super::NodeIndex;
    use crate::parse_screen::parse_screen_model;
    use crate::protocol::Selector;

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
                "text": "￥100.00立即支付",
                "desc": null,
                "hint": null,
                "cls": "Button",
                "viewId": null,
                "bounds": [0, 0, 100, 100],
                "clickable": true,
                "enabled": true,
                "editable": false,
                "password": false
            },
            {
                "id": "n1",
                "parentId": null,
                "text": "￥0.00立即支付",
                "desc": null,
                "hint": null,
                "cls": "Button",
                "viewId": null,
                "bounds": [0, 100, 100, 200],
                "clickable": true,
                "enabled": true,
                "editable": false,
                "password": false
            }
        ]
    }"#;

    #[test]
    fn rejects_nodes_with_forbidden_text() {
        // PANIC: this fixture is the test input; a parse failure means the fixture is broken.
        let Ok(screen) = parse_screen_model(SCREEN) else {
            panic!("test screen must parse");
        };
        let index = NodeIndex::new(&screen);
        let selector = Selector {
            text_contains: Some("立即支付".to_owned()),
            not_text_contains: Some("￥0.00".to_owned()),
            class_name: Some("Button".to_owned()),
            clickable: Some(true),
            ..Selector::default()
        };
        assert_eq!(
            selector.find_in(&index).map(|node| node.id.as_str()),
            Some("n0")
        );
    }
}
