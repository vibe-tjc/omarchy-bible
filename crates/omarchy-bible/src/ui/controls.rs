//! The reader's controls: `nsh_base` wrapped once with the app's look.
//! Screens use these and never restyle a base control themselves.
//!
//! Sizes follow the GPUI app on a desktop: chips `px_2 py_1 text_sm`, nav
//! buttons `px_3 py_1`, 6 pt corners, hover and pressed states native. Under
//! a finger ([`touch`]) text is a step larger and targets are 44 pt.

use nsh_base::{button, input};
use nsh_core::canvas::LineCap;
use nsh_core::element::{Painter, Text};
use nsh_core::platform::Idiom;
use nsh_core::prelude::*;

use super::theme::{reader, scrim, theme};

/// The smallest side of something a finger presses.
pub const TOUCH_TARGET: f32 = 44.0;

/// The screen is pressed with fingers (a phone or a tablet), not a pointer.
pub fn touch() -> bool {
    matches!(idiom(), Idiom::Phone | Idiom::Pad)
}

/// The text of something pressed: small on a desktop, body size under a
/// finger.
pub fn control_text(value: impl IntoReactive<SharedString>) -> Text {
    text(value).style_with(|s| if touch() { s.text_base() } else { s.text_sm() })
}

/// A chip: a quiet text button that shows `active` in the accent.
///
/// `id` is the test id (on its content: `id:<id>` presses the chip);
/// `label` may be a binding.
pub fn chip(
    id: impl AsRef<str>,
    label: impl IntoReactive<SharedString>,
    active: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = std::rc::Rc::new(active);
    let fg = active.clone();
    button()
        .selected(move || active())
        .on_press(move |_: &()| on_press())
        .px_2()
        .py_1()
        .style_with(|s| {
            if touch() {
                s.min_w(px(TOUCH_TARGET)).min_h(px(TOUCH_TARGET))
            } else {
                s
            }
        })
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .cursor_pointer()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.75))
        .selected_style(|s| s.bg(move || theme().accent))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            control_text(label)
                .test_id(id.as_ref())
                .number_of_lines(1)
                .text_color(move || {
                    if fg() {
                        theme().primary
                    } else {
                        theme().foreground
                    }
                }),
        )
}

/// A row of a menu: the full width, with a check while `active`.
pub fn menu_row(
    id: &str,
    label: impl IntoReactive<SharedString>,
    active: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = std::rc::Rc::new(active);
    let (fg, check) = (active.clone(), active.clone());
    let color = move || {
        if fg() {
            theme().primary
        } else {
            theme().foreground
        }
    };
    button()
        .selected(move || active())
        .on_press(move |_: &()| on_press())
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .px_3()
        .min_h(move || px(if touch() { TOUCH_TARGET } else { 32.0 }))
        .rounded(move || theme().radius)
        .cursor_pointer()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.75))
        .selected_style(|s| s.bg(move || theme().accent))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(control_text(label).test_id(id).text_color(color))
        .child(
            control_text(move || if check() { "✓" } else { "" })
                .text_color(move || theme().primary),
        )
}

/// A filled button of one glyph (‹ › ⋯), with a spoken label.
pub fn nav_button(
    id: &str,
    glyph: &'static str,
    label: &'static str,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    filled_button(
        label,
        || false,
        on_press,
        text(glyph)
            .test_id(id)
            .tooltip(tip(label))
            .style_with(|s| if touch() { s.text_2xl() } else { s.text_sm() })
            .text_color(move || theme().primary),
    )
}

/// The magnifying glass that opens search, its colors swapped while `active`.
pub fn search_button(
    id: &str,
    active: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let side = || if touch() { 24.0 } else { 16.0 };
    let shown = active.clone();
    let icon = canvas(move || {
        let ink = if shown() {
            theme().primary_foreground
        } else {
            theme().primary
        };
        let scale = side() / 24.0;
        Painter::new()
            .scale(scale, scale)
            .stroke_color(color(ink))
            .line_width(2.0)
            .line_cap(LineCap::Round)
            .stroke_svg("M17 10.5a6.5 6.5 0 1 1-13 0a6.5 6.5 0 1 1 13 0M15.3 15.3L20.5 20.5")
    })
    .test_id(id)
    .tooltip(tip("搜尋 /"))
    .w(move || px(side()))
    .h(move || px(side()));
    filled_button("搜尋", active, on_press, icon)
}

fn filled_button(
    label: &'static str,
    active: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    let (shown, hovered) = (active.clone(), active.clone());
    button()
        .accessibility_label(label)
        .selected(active)
        .on_press(move |_: &()| on_press())
        .py_1()
        .style_with(|s| {
            if touch() {
                s.px_2().min_w(px(TOUCH_TARGET)).min_h(px(TOUCH_TARGET))
            } else {
                s.px_3().min_h(px(28.0))
            }
        })
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .bg(move || {
            if shown() {
                theme().primary
            } else {
                theme().accent
            }
        })
        .cursor_pointer()
        // The icon is drawn for the color of `active`, hovered or not.
        .hover(move |s| {
            s.bg(move || {
                if hovered() {
                    theme().primary
                } else {
                    theme().border
                }
            })
        })
        .active(|s| s.opacity(0.75))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(content)
}

/// The filled button of a panel's main action (複製), dimmed while it has
/// nothing to do.
pub fn action_button(
    id: &str,
    label: impl IntoReactive<SharedString>,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let enabled = std::rc::Rc::new(enabled);
    let dim = enabled.clone();
    button()
        .disabled(move || !enabled())
        .on_press(move |_: &()| on_press())
        .px_4()
        .py_2()
        .style_with(|s| {
            if touch() {
                s.min_h(px(TOUCH_TARGET))
            } else {
                s
            }
        })
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .bg(move || theme().primary)
        .opacity(move || if dim() { 1.0_f32 } else { 0.5 })
        .cursor_pointer()
        .active(|s| s.opacity(0.75))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            control_text(label)
                .test_id(id)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().primary_foreground),
        )
}

/// A tooltip bubble with `label`.
pub fn tip(label: impl IntoReactive<SharedString>) -> AnyElement {
    view()
        .px_2()
        .py_1()
        .rounded(move || theme().radius)
        .bg(move || theme().popover)
        .border_1()
        .border_color(move || theme().border)
        .child(
            text(label)
                .text_xs()
                .text_color(move || theme().popover_foreground),
        )
        .into_element()
}

/// A single-line text field bound to `value`.
pub fn field(
    id: &str,
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
    on_submit: impl Fn() + 'static,
) -> nsh_core::element::Input {
    input()
        .value(value)
        .on_change(move |text: &str| on_change(text))
        .on_submit(move |_: &str| on_submit())
        .submit_behavior(SubmitBehavior::Submit)
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .test_id(id)
        .px_3()
        .style_with(|s| {
            if touch() {
                s.h(px(TOUCH_TARGET)).text_base()
            } else {
                s.h(px(32.0)).text_sm()
            }
        })
        .text_color(move || theme().foreground)
        .bg(move || theme().background)
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().input)
        .focus(|s| s.border_color(move || theme().ring))
}

/// A section label (主題, 字體大小, …): small and muted.
pub fn label(value: impl IntoReactive<SharedString>) -> Text {
    text(value)
        .style_with(|s| if touch() { s.text_sm() } else { s.text_xs() })
        .text_color(move || theme().muted_foreground)
}

/// A panel title: large and emphasised.
pub fn title(value: impl IntoReactive<SharedString>) -> Text {
    text(value)
        .text_lg()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(reader)
}

/// One group of settings: a box of its own under its name, with `trailing`
/// (a switch) across from it.
pub fn section(name: &'static str, trailing: Option<AnyElement>) -> View {
    view()
        .p_3()
        .gap_3()
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    control_text(name)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(reader),
                )
                .children(trailing),
        )
}

/// The surface of a picker or panel.
pub fn panel() -> View {
    view()
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .rounded(move || theme().radius)
        .px_4()
        .py_3()
        .gap_3()
}

/// A panel's header row: its title and a 關閉 chip.
pub fn panel_header(
    name: &'static str,
    close_id: &str,
    on_close: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .child(title(name))
        .child(chip(close_id, "關閉", || false, on_close))
}

/// The dimmed backdrop behind an overlay; a press on it dismisses.
pub fn backdrop(on_press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .absolute()
        .inset_0()
        .bg(scrim)
        .label("關閉")
        .on_press(on_press)
}
