//! Phone preview for rendered fixtures and interface screens.

use std::rc::Rc;

use gpui::App;
use gpui::Window;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px, relative, rgb,
};
use gpui_component::Icon;
use num_traits::ToPrimitive as _;
use slop_core::{
    ActionStyle, Layout, RenderAction, RenderMetric, RenderProgress, RenderView, Tone, UiScreen,
    UiSubtitle,
};

use crate::icons;

/// Callback for selecting an action from an interactive preview.
pub type PreviewActionHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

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
    preview(view, None)
}

/// Renders one view with clickable action controls.
pub fn phone_preview_interactive(view: &RenderView, on_action: PreviewActionHandler) -> AnyElement {
    preview(view, Some(on_action))
}

/// Renders a design preview with selectable action controls.
pub fn ui_screen_preview_interactive(
    screen: &UiScreen,
    on_action: PreviewActionHandler,
) -> AnyElement {
    preview(&design_view(screen), Some(on_action))
}

fn design_view(screen: &UiScreen) -> RenderView {
    RenderView {
        title: screen.title.clone(),
        subtitle: screen.subtitle.as_ref().map(|subtitle| match subtitle {
            UiSubtitle::Literal(text) | UiSubtitle::Reference(text) => text.clone(),
        }),
        layout: screen.layout,
        metrics: screen
            .metrics
            .iter()
            .map(|metric| RenderMetric {
                id: metric.id.clone(),
                label: metric.label.clone(),
                value: metric.value_ref.clone(),
                unit: metric.unit.clone(),
                precision: metric.precision,
                tone: metric.tone,
                progress: metric.progress.as_ref().map(|_| RenderProgress {
                    current: 0.0,
                    total: 1.0,
                }),
            })
            .collect(),
        actions: screen
            .actions
            .iter()
            .map(|action| RenderAction {
                id: action.id.clone(),
                label: action.label.clone(),
                icon: action.icon.clone(),
                style: action.style,
                hue: action.hue,
            })
            .collect(),
    }
}

fn preview(view: &RenderView, on_action: Option<PreviewActionHandler>) -> AnyElement {
    let mut children = vec![preview_header(view)];
    if !view.metrics.is_empty() {
        children.push(metrics_section(view));
    }
    if !view.actions.is_empty() {
        children.push(actions_section(view, on_action));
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

fn actions_section(view: &RenderView, on_action: Option<PreviewActionHandler>) -> AnyElement {
    match view.layout {
        Layout::List => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(
                view.actions
                    .iter()
                    .map(|action| action_tile(action, on_action.clone())),
            )
            .into_any_element(),
        Layout::Grid => grid_actions(&view.actions, on_action.as_ref()),
        Layout::Pager => pager_actions(&view.actions, on_action),
    }
}

fn grid_actions(actions: &[RenderAction], on_action: Option<&PreviewActionHandler>) -> AnyElement {
    let mut rows = Vec::new();
    for chunk in actions.chunks(3) {
        let mut cells = chunk
            .iter()
            .map(|action| {
                div()
                    .flex_1()
                    .child(action_tile(action, on_action.cloned()))
                    .into_any_element()
            })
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

fn pager_actions(actions: &[RenderAction], on_action: Option<PreviewActionHandler>) -> AnyElement {
    let Some(first) = actions.first() else {
        return div().into_any_element();
    };
    let count = actions.len();
    let mut dots = div().flex().flex_row().items_center().gap(px(4.));
    for index in 0..count {
        let color = if index == 0 {
            PREVIEW_PRIMARY
        } else {
            PREVIEW_LINE
        };
        dots = dots.child(div().w(px(6.)).h(px(6.)).rounded(px(3.)).bg(rgb(color)));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(action_tile(first, on_action))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(dots)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(PREVIEW_MUTED))
                        .child(format!("Page 1 of {count}")),
                ),
        )
        .into_any_element()
}

fn action_tile(action: &RenderAction, on_action: Option<PreviewActionHandler>) -> AnyElement {
    let (background, foreground) = action_colors(action);
    let base = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .w_full()
        .h(px(46.))
        .rounded(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .bg(rgb(background))
        .text_color(rgb(foreground));
    let styled = if action.style == ActionStyle::Normal {
        base.border_1().border_color(rgb(PREVIEW_LINE))
    } else {
        base
    };
    let tile = styled
        .child(
            action_icon(&action.icon)
                .size(px(16.))
                .text_color(rgb(foreground)),
        )
        .child(action.label.clone());
    match on_action {
        Some(on_action) => {
            let action_id = action.id.clone();
            tile.id(action_id.clone())
                .cursor_pointer()
                .on_click(move |_event, window, cx| {
                    on_action(&action_id, window, cx);
                })
                .into_any_element()
        }
        None => tile.into_any_element(),
    }
}

fn action_colors(action: &RenderAction) -> (u32, u32) {
    let Some(hue) = action.hue else {
        return match action.style {
            ActionStyle::Primary => (PREVIEW_PRIMARY, PREVIEW_WHITE),
            ActionStyle::Danger => (PREVIEW_DANGER, PREVIEW_WHITE),
            ActionStyle::Normal => (PREVIEW_CARD, PREVIEW_TEXT),
        };
    };
    let (saturation, value) = match action.style {
        ActionStyle::Normal => (64, 248),
        ActionStyle::Primary => (196, 224),
        ActionStyle::Danger => (208, 176),
    };
    let background = hsv_color(hue, saturation, value);
    (background, readable_foreground(background))
}

/// Returns the primary-style button color for an action hue.
#[must_use]
pub fn hue_color(hue: u16) -> u32 {
    hsv_color(hue, 196, 224)
}

fn hsv_color(hue: u16, saturation: u16, value: u16) -> u32 {
    let chroma = value * saturation / 255;
    let sector = (hue % 360) / 60;
    let remainder = hue % 60;
    let second = match sector {
        0 | 2 | 4 => chroma * remainder / 60,
        _ => chroma * (60 - remainder) / 60,
    };
    let (red, green, blue) = match sector {
        0 => (chroma, second, 0),
        1 => (second, chroma, 0),
        2 => (0, chroma, second),
        3 => (0, second, chroma),
        4 => (second, 0, chroma),
        _ => (chroma, 0, second),
    };
    let minimum = value - chroma;
    let red = u32::from(red + minimum);
    let green = u32::from(green + minimum);
    let blue = u32::from(blue + minimum);
    (red << 16) | (green << 8) | blue
}

const fn readable_foreground(color: u32) -> u32 {
    let red = (color >> 16) & 0xff;
    let green = (color >> 8) & 0xff;
    let blue = color & 0xff;
    if red * 299 + green * 587 + blue * 114 >= 160_000 {
        PREVIEW_TEXT
    } else {
        PREVIEW_WHITE
    }
}

/// Returns the editor icon for a host action icon name.
pub fn action_icon(name: &str) -> Icon {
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
