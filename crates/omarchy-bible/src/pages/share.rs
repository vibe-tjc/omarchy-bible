//! The share panel, beside the verses while sharing: which verses (taps on
//! the verses add or remove them), which texts, where the copy is going and
//! how it is arranged, a preview of exactly what 複製 puts on the clipboard,
//! and 複製.
//!
//! It is not a dialog: the verses stay live behind it, so taps reach them.

use bible_core::{ShareLayout, ShareTarget, ShareText, TranslationId};
use nsh_core::prelude::*;

use crate::store::Store;
use crate::ui::controls::{action_button, chip, label, panel_header};
use crate::ui::theme::{reader, theme};

pub fn share_panel(store: Store) -> impl IntoElement {
    view()
        .test_id("share-panel")
        .w(px(340.0))
        .h_full()
        .bg(move || theme().card)
        .border_l_1()
        .border_color(move || theme().border)
        .px_5()
        .py_4()
        .gap_4()
        .child(panel_header("分享經文", "share-close", move || {
            store.close_share()
        }))
        .child(verses_section(store))
        .child(texts_section(store))
        .child(target_section(store))
        .child(when(
            move || store.share_target.get() != ShareTarget::Spreadsheet,
            move || layout_section(store),
        ))
        .child(preview(store))
        .child(copy_button(store))
}

fn verses_section(store: Store) -> impl IntoElement {
    view()
        .gap_2()
        .child(label("經節"))
        .child(
            text(move || SharedString::from(store.share_reference()))
                .test_id("share-ref")
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(reader),
        )
        .child(label(move || {
            let n = store.selected.with(|s| s.len());
            SharedString::from(format!("{n} 節 · 點經文可加入或移除"))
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

fn preview(store: Store) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .gap_2()
        .child(label("預覽"))
        .child(
            scroll()
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .rounded(move || theme().radius)
                .bg(move || theme().background)
                .border_1()
                .border_color(move || theme().border)
                .child(
                    text(move || {
                        SharedString::from(
                            store.share_payload().map(|p| p.text).unwrap_or_else(|| {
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

fn copy_button(store: Store) -> impl IntoElement {
    view().flex_row().justify_end().child(action_button(
        "share-copy",
        move || {
            let copied = store.copied.with(|c| c.clone());
            let now = store
                .share_payload()
                .map(|p| (store.share_target.get(), p.text));
            if copied.is_some() && copied == now {
                SharedString::from("已複製")
            } else {
                SharedString::from("複製")
            }
        },
        move || store.share_payload().is_some(),
        move || store.copy_share(),
    ))
}
