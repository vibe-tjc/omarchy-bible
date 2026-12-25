//! The share panel, beside the verses while sharing: which verses (taps on
//! the verses add or remove them), which texts, where the copy is going and
//! how it is arranged, a preview of exactly what 複製 puts on the clipboard,
//! and 複製.
//!
//! It is not a dialog: the verses stay live behind it, so taps reach them.

use bible_core::{ShareLayout, SharePayload, ShareTarget, ShareText, TranslationId};
use nsh_core::prelude::*;

use crate::store::Store;
use crate::ui::controls::{action_button, chip, label, panel_header};
use crate::ui::theme::{reader, theme};

pub fn share_panel(store: Store) -> impl IntoElement {
    let payload = computed(move || store.share_payload());
    view()
        .test_id("share-panel")
        .flex_1()
        .min_h(px(0.0))
        .px_4()
        .py_3()
        .gap_2()
        .child(panel_header("分享經文", "share-close", move || {
            store.close_share()
        }))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .gap_2()
                .child(
                    scroll().max_h(percentage(0.55)).child(
                        view()
                            .gap_2()
                            .child(verses_section(store))
                            .child(texts_section(store))
                            .child(target_section(store))
                            .child(when(
                                move || store.share_target.get() != ShareTarget::Spreadsheet,
                                move || layout_section(store),
                            )),
                    ),
                )
                .child(preview(payload)),
        )
        .child(copy_button(store, payload))
}

fn verses_section(store: Store) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            text(move || SharedString::from(store.share_reference()))
                .test_id("share-ref")
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(reader),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(label(move || {
                    let n = store.selected.with(|s| s.len());
                    SharedString::from(format!("已選 {n} 節"))
                }))
                .child(
                    view()
                        .flex_row()
                        .gap_1()
                        .child(chip(
                            "share-all",
                            "全選",
                            || false,
                            move || store.select_all_verses(),
                        ))
                        .child(chip(
                            "share-clear",
                            "清除",
                            || false,
                            move || store.clear_selection(),
                        )),
                ),
        )
}

fn texts_section(store: Store) -> impl IntoElement {
    let text_chip = move |t: ShareText| {
        chip(
            format!("share-text-{}", t.label()),
            t.label(),
            move || store.share_texts.with(|ts| ts.contains(&t)),
            move || store.toggle_share_text(t),
        )
    };
    view().gap_2().child(label("經文")).child(
        view()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .child(text_chip(ShareText::Translation(TranslationId::Cuv1919)))
            .child(text_chip(ShareText::Translation(TranslationId::Kjv)))
            .child(when(
                move || store.chapter_has_hebrew(),
                move || text_chip(ShareText::Hebrew),
            )),
    )
}

fn target_section(store: Store) -> impl IntoElement {
    view()
        .gap_2()
        .child(label("要貼到哪裡"))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .children(ShareTarget::ALL.into_iter().map(move |target| {
                    chip(
                        format!("share-target-{}", target.label()),
                        target.label(),
                        move || store.share_target.get() == target,
                        move || store.share_target.set(target),
                    )
                })),
        )
        .child(label(move || {
            SharedString::from(store.share_target.get().note())
        }))
}

fn layout_section(store: Store) -> impl IntoElement {
    let layout_chip = move |layout: ShareLayout| {
        chip(
            format!("share-layout-{}", layout.label()),
            layout.label(),
            move || store.share_layout.get() == layout,
            move || store.share_layout.set(layout),
        )
    };
    view().gap_2().child(label("排列")).child(
        view()
            .flex_row()
            .flex_wrap()
            .gap_1()
            .child(layout_chip(ShareLayout::VerseByVerse))
            .child(layout_chip(ShareLayout::ByText))
            .child(chip(
                "share-numbers",
                "節數",
                move || store.share_numbers.get(),
                move || store.share_numbers.update(|on| *on = !*on),
            )),
    )
}

fn preview(payload: Memo<Option<SharePayload>>) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .gap_2()
        .child(label("預覽"))
        .child(
            scroll()
                .test_id("share-preview-area")
                .flex_1()
                .min_h(px(0.0))
                .rounded(move || theme().radius)
                .bg(move || theme().background)
                .border_1()
                .border_color(move || theme().border)
                .child(
                    text(move || {
                        SharedString::from(
                            payload
                                .with(|p| p.as_ref().map(|p| p.text.clone()))
                                .unwrap_or_else(|| {
                                    "選取經節與經文後，這裡會顯示要複製的內容。".into()
                                }),
                        )
                    })
                    .test_id("share-preview")
                    .px_3()
                    .py_2()
                    .text_sm()
                    .text_color(move || theme().foreground),
                ),
        )
}

fn copy_button(store: Store, payload: Memo<Option<SharePayload>>) -> impl IntoElement {
    view().flex_row().justify_end().child(action_button(
        "share-copy",
        move || {
            if store.copied.with(|last| {
                last.as_ref().is_some_and(|(target, text)| {
                    *target == store.share_target.get()
                        && payload.with(|p| p.as_ref().is_some_and(|p| p.text == *text))
                })
            }) {
                SharedString::from("已複製")
            } else {
                SharedString::from("複製")
            }
        },
        move || payload.with(Option::is_some),
        move || store.copy_share(),
    ))
}
