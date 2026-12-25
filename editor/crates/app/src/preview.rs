//! Read-only phone preview for a rendered fixture.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, relative, rgb,
};
use gpui_component::Icon;
use num_traits::ToPrimitive as _;
use slop_core::{
    ActionStyle, Layout, RenderAction, RenderMetric, RenderProgress, RenderView, Tone,
};

use crate::icons;

const PREVIEW_BG: u32 = 0xf6_f2e8;
const PREVIEW_CARD: u32 = 0xff_ffff;
const PREVIEW_TEXT: u32 = 0x1d_1b18;
const PREVIEW_MUTED: u32 = 0x64_5f55;
const PREVIEW_LINE: u32 = 0xe3_dc_cf;
const PREVIEW_PRIMARY: u32 = 0x1f_6f_eb;
const PREVIEW_DANGER: u32 = 0xc6_28_28;
const PREVIEW_OK: u32 = 0x1b_7f_4c;
const PREVIEW_WARN: u32 = 0x9a_6700;
const PREVIEW_WHITE: u32 = 0xff_ffff;

/// Renders one view as a read-only phone card.
pub fn phone_preview(view: &RenderView) -> AnyElement {
    let mut children = vec![preview_header(view)];
    if !view.metrics.is_empty() {
        children.push(metrics_section(view));
    }
    if !view.actions.is_empty() {
        children.push(actions_section(view));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(PREVIEW_LINE))
        .bg(rgb(PREVIEW_BG))
        .p(px(14.))
        .children(children)
        .into_any_element()
}

fn preview_header(view: &RenderView) -> AnyElement {
    let mut header = div().flex().flex_col().gap(px(4.)).child(
        div()
            .text_size(px(24.))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(PREVIEW_TEXT))
            .child(view.title.clone()),
    );
    if let Some(subtitle) = &view.subtitle {
        header = header.child(
            div()
                .text_size(px(13.))
                .text_color(rgb(PREVIEW_MUTED))
                .child(subtitle.clone()),
        );
    }
    header.into_any_element()
}

fn metrics_section(view: &RenderView) -> AnyElement {
    let cards = view.metrics.iter().map(metric_card).collect::<Vec<_>>();
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(cards)
        .into_any_element()
}

fn metric_card(metric: &RenderMetric) -> AnyElement {
    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(8.))
        .bg(rgb(PREVIEW_CARD))
        .px(px(10.))
        .py(px(8.))
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgb(PREVIEW_MUTED))
                .child(metric.label.clone()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(tone_color(metric.tone)))
                        .child(metric.value.clone()),
                )
                .when(!metric.unit.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(PREVIEW_MUTED))
                            .child(metric.unit.clone()),
                    )
                }),
        );
    if let Some(progress) = &metric.progress {
        card = card.child(progress_bar(progress));
    }
    card.into_any_element()
}

fn progress_bar(progress: &RenderProgress) -> AnyElement {
    let ratio = (progress.current / progress.total).clamp(0., 1.);
    let width = ratio.to_f32().unwrap_or(0.);
    div()
        .w_full()
        .h(px(4.))
        .rounded(px(2.))
        .bg(rgb(PREVIEW_LINE))
        .child(
            div()
                .h_full()
                .w(relative(width))
                .rounded(px(2.))
                .bg(rgb(PREVIEW_PRIMARY)),
        )
        .into_any_element()
}

fn actions_section(view: &RenderView) -> AnyElement {
    match view.layout {
        Layout::List => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(view.actions.iter().map(action_tile))
            .into_any_element(),
        Layout::Grid => grid_actions(&view.actions),
    }
}

fn grid_actions(actions: &[RenderAction]) -> AnyElement {
    let mut rows = Vec::new();
    for chunk in actions.chunks(3) {
        let mut cells = chunk
            .iter()
            .map(|action| div().flex_1().child(action_tile(action)).into_any_element())
            .collect::<Vec<_>>();
        for _ in chunk.len()..3 {
            cells.push(div().flex_1().into_any_element());
        }
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(8.))
                .children(cells)
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(rows)
        .into_any_element()
}

fn action_tile(action: &RenderAction) -> AnyElement {
    let base = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .w_full()
        .h(px(46.))
        .rounded(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM);
    let (icon_color, styled) = match action.style {
        ActionStyle::Primary => (
            PREVIEW_WHITE,
            base.bg(rgb(PREVIEW_PRIMARY)).text_color(rgb(PREVIEW_WHITE)),
        ),
        ActionStyle::Danger => (
            PREVIEW_WHITE,
            base.bg(rgb(PREVIEW_DANGER)).text_color(rgb(PREVIEW_WHITE)),
        ),
        ActionStyle::Normal => (
            PREVIEW_TEXT,
            base.bg(rgb(PREVIEW_CARD))
                .text_color(rgb(PREVIEW_TEXT))
                .border_1()
                .border_color(rgb(PREVIEW_LINE)),
        ),
    };
    styled
        .child(
            action_icon(&action.icon)
                .size(px(16.))
                .text_color(rgb(icon_color)),
        )
        .child(action.label.clone())
        .into_any_element()
}

fn action_icon(name: &str) -> Icon {
    match name {
        "phone" => icons::phone(),
        "chat" => icons::chat_circle(),
        "bolt" => icons::lightning(),
        "home" => icons::house(),
        "back" => icons::arrow_left(),
        "close" => icons::x(),
        "family" => icons::users_three(),
        "confirm" => icons::check_circle(),
        _ => icons::question(),
    }
}

const fn tone_color(tone: Tone) -> u32 {
    match tone {
        Tone::Normal => PREVIEW_TEXT,
        Tone::Ok => PREVIEW_OK,
        Tone::Warn => PREVIEW_WARN,
        Tone::Danger => PREVIEW_DANGER,
    }
}
