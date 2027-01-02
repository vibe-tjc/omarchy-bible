//! The overlays over the reader: the book, chapter and verse picker, the
//! settings panel. Search is docked next to the reader.
//!
//! One is open at a time ([`Overlay`]), each in a `dialog` with a fading
//! backdrop: Escape and a press on the backdrop close it, and focus returns
//! to the reader. The dialog is in the view only while it is open, so its
//! content and drafts are made fresh each time (the search query is kept in
//! the store, so reopening search shows the last results).

use std::time::Duration;

use bible_core::{BookEntry, Testament, TranslationId, ViewMode};
use nsh_base::dialog;
use nsh_core::platform::Idiom;
use nsh_core::prelude::*;

use crate::settings::{
    FONT_LARGE, FONT_MEDIUM, FONT_SMALL, ThemePreference, default_copy_format,
    settings_location_note_zh,
};
use crate::store::{Overlay, SEARCH_PAGE_SIZE, Store, store};
use crate::ui::controls::{
    TOUCH_TARGET, action_button, backdrop, chip, control_text, field, label, panel, panel_header,
    section, title, touch,
};
use crate::ui::theme::{reader, theme};

pub fn overlays() -> impl IntoElement {
    let store = store();
    let open = move |o: Overlay| move || store.overlay.get() == o;
    view()
        .child(when(open(Overlay::BookPicker), move || picker(store, None)))
        .child(when(open(Overlay::ChapterPicker), move || {
            picker(store, Some(store.entry()))
        }))
        .child(when(
            move || matches!(store.overlay.get(), Overlay::Versions { .. }),
            move || versions(store),
        ))
        .child(when(open(Overlay::Settings), move || {
            settings_drawer(store)
        }))
        .child(when(open(Overlay::Daily), move || {
            centered(store, 44.0, super::daily::daily_panel(store))
        }))
}

/// A dialog with a backdrop and `content` centered `top` points below the
/// top of the window.
fn centered(store: Store, top: f32, content: View) -> impl IntoElement {
    dialog()
        .animation(ModalAnimation::Fade)
        .on_cancel(move || store.close_overlay())
        .flex_1()
        .items_center()
        .pt(px(top))
        .child(backdrop(move || store.close_overlay()))
        .child(content.max_w(percentage(0.92)))
}

fn versions(store: Store) -> impl IntoElement {
    let draft = signal(untracked(|| store.lanes()));
    let count = move || draft.with(Vec::len);
    let rows = TranslationId::ALL.iter().map(move |&id| {
        let checked = move || draft.with(|ids| ids.contains(&id));
        nsh_base::checkbox()
            .checked(checked)
            .accessibility_label(id.label())
            .on_change(move |on: &bool| {
                draft.update(|ids| {
                    if *on {
                        ids.push(id);
                    } else {
                        ids.retain(|&item| item != id);
                    }
                })
            })
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py_3()
            .rounded(move || theme().radius)
            .bg(move || {
                if checked() {
                    theme().accent
                } else {
                    theme().background
                }
            })
            .cursor_pointer()
            .hover(|s| s.opacity(0.85))
            .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
            .child(
                view()
                    .w(px(20.0))
                    .h(px(20.0))
                    .rounded(px(5.0))
                    .border_1()
                    .border_color(move || {
                        if checked() {
                            theme().primary
                        } else {
                            theme().muted_foreground
                        }
                    })
                    .bg(move || {
                        if checked() {
                            theme().primary
                        } else {
                            theme().background
                        }
                    })
                    .items_center()
                    .justify_center()
                    .child(
                        text(move || if checked() { "✓" } else { "" })
                            .text_sm()
                            .text_color(move || theme().primary_foreground),
                    ),
            )
            .child(
                text(id.label())
                    .test_id(&format!("version-{id:?}"))
                    .flex_1()
                    .text_color(reader),
            )
    });
    centered(
        store,
        64.0,
        panel()
            .w(px(380.0))
            .max_h(percentage(0.88))
            .test_id("versions-picker")
            .child(panel_header("選擇譯本", "versions-close", move || {
                store.close_overlay()
            }))
            .child(label("勾選一個譯本閱讀，或勾選多個逐節對照。"))
            .child(
                scroll()
                    .flex_shrink(1.0)
                    .min_h(px(0.0))
                    .child(view().gap_2().children(rows)),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(label(move || {
                        SharedString::from(match count() {
                            0 => "請至少選擇一個譯本".to_owned(),
                            1 => "單一譯本".to_owned(),
                            n => format!("{n} 個譯本對照"),
                        })
                    }))
                    .child(action_button(
                        "versions-apply",
                        "套用",
                        move || count() > 0,
                        move || {
                            let ids = draft.with_untracked(|selected| {
                                TranslationId::ALL
                                    .iter()
                                    .copied()
                                    .filter(|id| selected.contains(id))
                                    .collect()
                            });
                            store.set_view_mode(ViewMode::compare(ids));
                            store.close_overlay();
                        },
                    )),
            ),
    )
}

// ── Book picker ──────────────────────────────────────────────────────

fn picker(store: Store, initial: Option<BookEntry>) -> impl IntoElement {
    let pending = signal(initial);
    centered(
        store,
        48.0,
        view()
            .w(px(620.0))
            .max_h(percentage(0.92))
            .child(dynamic(move || {
                let Some(book) = pending.get() else {
                    return book_picker(store, pending);
                };
                let chapter = signal((book.chapter_count == 1).then_some(1_u32));
                view()
                    .flex_shrink(1.0)
                    .min_h(px(0.0))
                    .child(dynamic(move || {
                        number_picker(store, book, pending, chapter)
                    }))
            })),
    )
}

fn book_picker(store: Store, pending: Signal<Option<BookEntry>>) -> View {
    let testament = move |t: Testament| move || store.book_picker_testament.get() == t;
    panel()
        .test_id("book-picker")
        .child(panel_header(
            "選擇書卷",
            "book-picker-close",
            move || store.close_overlay(),
        ))
        .child(
            view()
                .flex_row()
                .gap_1()
                .child(chip(
                    "book-tab-ot",
                    "舊約",
                    testament(Testament::Old),
                    move || store.set_book_testament(Testament::Old),
                ))
                .child(chip(
                    "book-tab-nt",
                    "新約",
                    testament(Testament::New),
                    move || store.set_book_testament(Testament::New),
                )),
        )
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .child(
            scroll()
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .child(dynamic(move || {
                    let books = store.books_of(store.book_picker_testament.get());
                    view().flex_row().flex_wrap().gap_1().children(
                        books
                            .into_iter()
                            .map(move |book| book_cell(store, book, pending)),
                    )
                })),
        )
}

fn book_cell(
    store: Store,
    book: BookEntry,
    pending: Signal<Option<BookEntry>>,
) -> impl IntoElement {
    let current = move || book.index == store.book_index.get();
    nsh_base::button()
        .accessibility_label(book.meta.name_zh)
        .on_press(move |_: &()| pending.set(Some(book)))
        .style_with(|s| match idiom() {
            // Two columns, so the longest names fit in larger text.
            Idiom::Phone => s.w(percentage(0.49)).min_h(px(TOUCH_TARGET)),
            Idiom::Pad => s.w(px(160.0)).min_h(px(TOUCH_TARGET)),
            _ => s.w(px(113.0)).h(px(38.0)),
        })
        .px_1()
        .items_start()
        .justify_center()
        .rounded(move || theme().radius)
        .cursor_pointer()
        .bg(move || {
            if current() {
                theme().accent
            } else {
                theme().card
            }
        })
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.75))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(control_text(book.meta.name_zh).text_color(move || {
            if current() {
                theme().primary
            } else {
                theme().foreground
            }
        }))
}

// ── Chapter and verse picker ─────────────────────────────────────────

fn number_picker(
    store: Store,
    book: BookEntry,
    pending: Signal<Option<BookEntry>>,
    chapter: Signal<Option<u32>>,
) -> View {
    let selected = chapter.get();
    let (heading, unit, id, numbers) = match selected {
        Some(n) => {
            let data = store
                .bible()
                .load_chapter_at(book.index, n)
                .expect("chapter from catalog");
            (
                format!("{} 第 {n} 章", book.meta.name_zh),
                "節",
                "pick-verse",
                data.verses.iter().map(|v| v.number).collect::<Vec<_>>(),
            )
        }
        None => (
            book.meta.name_zh.to_owned(),
            "章",
            "chapter",
            (1..=book.chapter_count).collect(),
        ),
    };
    let current =
        (store.book_index.get() == book.index).then(|| store.chapter.with(|c| c.0.chapter));
    let marked = match selected {
        Some(n) if current == Some(n) => store.highlight.get(),
        Some(_) => None,
        None => current,
    };
    panel()
        .flex_shrink(1.0)
        .min_h(px(0.0))
        .test_id(if selected.is_some() {
            "verse-picker"
        } else {
            "chapter-picker"
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(title(heading))
                .child(chip(
                    "picker-close",
                    "關閉",
                    || false,
                    move || store.close_overlay(),
                )),
        )
        .child({
            let mut row = view().flex_row().items_center().gap_2();
            if selected.is_some() && book.chapter_count > 1 {
                row = row.child(chip(
                    "back-to-chapters",
                    "‹ 重選章",
                    || false,
                    move || chapter.set(None),
                ));
            } else {
                row = row.child(chip(
                    "back-to-books",
                    "‹ 重選書卷",
                    || false,
                    move || pending.set(None),
                ));
            }
            row = row.child(label(format!("選{unit} · 共 {} {unit}", numbers.len())));
            if let Some(n) = selected {
                row = row.child(view().flex_1()).child(chip(
                    "whole-chapter",
                    "讀整章",
                    || true,
                    move || store.goto(book.index, n, None),
                ));
            }
            row
        })
        .child(
            scroll().flex_shrink(1.0).min_h(px(0.0)).child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .children(numbers.into_iter().map(move |n| {
                        let current = marked == Some(n);
                        nsh_base::button()
                            .accessibility_label(format!("第 {n} {unit}"))
                            .on_press(move |_: &()| match selected {
                                Some(ch) => store.goto(book.index, ch, Some(n)),
                                None => chapter.set(Some(n)),
                            })
                            .w(px(54.0))
                            .h(move || px(if touch() { TOUCH_TARGET } else { 36.0 }))
                            .items_center()
                            .justify_center()
                            .rounded(move || theme().radius)
                            .cursor_pointer()
                            .bg(move || {
                                if current {
                                    theme().accent
                                } else {
                                    theme().card
                                }
                            })
                            .hover(|s| s.bg(move || theme().accent))
                            .active(|s| s.opacity(0.75))
                            .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                            .child(
                                control_text(n.to_string())
                                    .test_id(&format!("{id}-{n}"))
                                    .tabular_nums()
                                    .text_color(move || {
                                        if current {
                                            theme().primary
                                        } else {
                                            theme().foreground
                                        }
                                    }),
                            )
                    })),
            ),
        )
}

// ── Search ───────────────────────────────────────────────────────────

/// Typing debounce, as the GPUI app's.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(180);

pub fn search_panel(store: Store) -> View {
    let offset = signal(0_usize);
    let total = move || store.search_hits.with(|h| h.len());
    // Debounce: each change cancels the last wait (the effect's rerun
    // disposes the task it spawned), so only the last query runs.
    effect(move || {
        let query = store.search_query.get();
        offset.set(0);
        if query.trim().is_empty() || !store.search_pending.get() {
            return;
        }
        spawn(async move {
            timer(SEARCH_DEBOUNCE).await;
            store.run_search();
        });
    });
    let status = move || -> SharedString {
        let total = total();
        let start = offset.get();
        if store.search_query.with(|q| q.trim().is_empty()) {
            "輸入關鍵字（預設搜尋目前譯本）".into()
        } else if store.search_pending.get() {
            "搜尋中…".into()
        } else if total == 0 {
            "沒有符合的經文".into()
        } else if total > SEARCH_PAGE_SIZE {
            format!(
                "{}–{} / {total} 筆",
                start + 1,
                (start + SEARCH_PAGE_SIZE).min(total)
            )
            .into()
        } else {
            format!("{total} 筆").into()
        }
    };
    view()
        .flex_1()
        .min_h(px(0.0))
        .px_4()
        .py_4()
        .gap_3()
        .test_id("search-panel")
        .child(panel_header("搜尋", "search-close", move || {
            store.close_overlay()
        }))
        .child(
            field(
                "search-input",
                "搜尋經文…",
                move || store.search_query.get(),
                move |text| store.set_search_query(text),
                move || store.open_first_hit(),
            )
            .label("搜尋經文")
            .auto_focus(true),
        )
        .child(
            view()
                .flex_row()
                .gap_1()
                .child(chip(
                    "search-current",
                    "目前譯本",
                    move || !store.search_all_lanes.get(),
                    move || store.set_search_all_lanes(false),
                ))
                .child(chip(
                    "search-all",
                    "全部譯本",
                    move || store.search_all_lanes.get(),
                    move || store.set_search_all_lanes(true),
                ))
                .child(view().flex_1())
                .child(when(
                    move || store.search_query.with(|q| !q.is_empty()),
                    move || {
                        chip(
                            "search-clear",
                            "清除",
                            || false,
                            move || store.set_search_query(""),
                        )
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(label(status).test_id("search-status"))
                .child(view().flex_1())
                .child(when(
                    move || offset.get() > 0,
                    move || {
                        chip(
                            "search-prev",
                            "上一頁",
                            || false,
                            move || offset.update(|n| *n -= SEARCH_PAGE_SIZE),
                        )
                    },
                ))
                .child(when(
                    move || offset.get() + SEARCH_PAGE_SIZE < total(),
                    move || {
                        chip(
                            "search-next",
                            "下一頁",
                            || false,
                            move || offset.update(|n| *n += SEARCH_PAGE_SIZE),
                        )
                    },
                )),
        )
        .child(dynamic(move || {
            let start = offset.get();
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(view().gap_1().child(each(
                    move || {
                        store.search_hits.with(|h| {
                            h.iter()
                                .skip(start)
                                .take(SEARCH_PAGE_SIZE)
                                .cloned()
                                .collect::<Vec<_>>()
                        })
                    },
                    |hit| (hit.book_index, hit.chapter, hit.verse, hit.translation),
                    move |hit, _| search_row(store, hit),
                )))
        }))
}

fn search_row(store: Store, hit: ReadSignal<bible_core::SearchHit>) -> impl IntoElement {
    nsh_base::button()
        .on_press(move |_: &()| store.open_hit(&hit.get_untracked()))
        .w_full()
        .px_3()
        .py_2()
        .gap_1()
        .rounded(move || theme().radius)
        .cursor_pointer()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.75))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    control_text(move || SharedString::from(hit.with(|h| h.ref_zh())))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(reader),
                )
                .child(label(move || {
                    SharedString::from(hit.with(|h| h.translation.label()))
                })),
        )
        .child(
            control_text(move || SharedString::from(hit.with(|h| h.snippet.clone())))
                .text_color(move || theme().foreground),
        )
}

// ── Settings ─────────────────────────────────────────────────────────

fn daily_settings(store: Store) -> View {
    let on = move || store.settings.with(|s| s.daily_reading);
    let switch = nsh_base::switch()
        .test_id("daily-toggle")
        .accessibility_label("每日讀經")
        .checked(on)
        .on_change(move |on: &bool| store.set_daily_reading(*on))
        .hit_slop(EdgeInsets::all(px(8.0)))
        .cursor_pointer()
        .track_class("w-11 h-6 p-0.5 rounded-full bg-muted-foreground checked:bg-primary")
        .thumb_class("w-5 h-5 rounded-full bg-background checked:translate-x-5");
    section("每日讀經", Some(switch.into_element()))
        .child(label(
            "標記已讀、收集 66 卷藏書票，並從上次的章節開始。關閉後保留紀錄。",
        ))
        .child(when(
            move || store.settings.with(|s| s.read_count() > 0),
            move || clear_record(store),
        ))
}

/// 清除讀經紀錄, which asks once more: it cannot be undone.
fn clear_record(store: Store) -> View {
    let asking = signal(false);
    view().items_start().child(
        when(asking, move || {
            view()
                .gap_1()
                .child(
                    text(move || {
                        format!(
                            "要清除 {} 章已讀紀錄和所有藏書票嗎？清除後無法復原。",
                            store.settings.with(|s| s.read_count())
                        )
                    })
                    .text_sm()
                    .text_color(move || theme().destructive),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_1()
                        .child(chip(
                            "daily-clear-cancel",
                            "取消",
                            || false,
                            move || asking.set(false),
                        ))
                        .child(chip(
                            "daily-clear-confirm",
                            "確定清除",
                            || true,
                            move || store.clear_reading_record(),
                        )),
                )
        })
        .otherwise(move || {
            chip(
                "daily-clear",
                "清除讀經紀錄",
                || true,
                move || asking.set(true),
            )
        }),
    )
}

/// What the screen itself does not show: gestures, or the mouse and keys.
fn operation_hints() -> View {
    let hints: &[(&str, &str)] = if touch() {
        &[
            ("長按經文", "複製單節"),
            ("點舊約節數", "研讀希伯來文"),
            ("返回手勢", "關閉面板"),
        ]
    } else {
        &[
            ("右鍵經文", "複製單節"),
            ("點舊約節數", "研讀希伯來文"),
            ("[ ]", "上一章、下一章"),
            ("/", "搜尋"),
            ("Esc", "關閉面板"),
        ]
    };
    section("操作說明", None).child(view().gap_2().children(hints.iter().map(
        |&(action, result)| {
            view()
                .flex_row()
                .justify_between()
                .gap_2()
                .child(label(action).text_color(move || theme().foreground))
                .child(label(result))
        },
    )))
}

/// How a verse is copied here, in the name of its format.
fn copy_format_name() -> &'static str {
    if touch() {
        "長按經文的複製格式"
    } else {
        "右鍵複製格式"
    }
}

fn copy_settings(store: Store) -> View {
    let draft = signal(store.settings.with_untracked(|s| s.copy_format.clone()));
    let save = move || {
        store.set_copy_format(draft.get_untracked());
        draft.set(store.settings.with_untracked(|s| s.copy_format.clone()));
    };
    section(copy_format_name(), None)
        .child(
            field(
                "copy-format",
                "使用預設格式",
                move || draft.get(),
                move |value| draft.set(value.to_owned()),
                save,
            )
            .label(copy_format_name()),
        )
        .child(
            view().gap_1().child(label("點變數加到格式末尾")).child(
                view().flex_row().flex_wrap().gap_1().children(
                    [
                        ("經文", "{經文}"),
                        ("經文內容", "{經文內容}"),
                        ("聖經版本", "{聖經版本}"),
                        ("換行", r"\n"),
                    ]
                    .into_iter()
                    .map(move |(name, token)| {
                        chip(
                            format!("copy-{name}"),
                            name,
                            || false,
                            move || draft.update(|s| s.push_str(token)),
                        )
                    }),
                ),
            ),
        )
        .child(
            view().gap_1().child(label("預覽")).child(
                text(move || {
                    let format = draft.get();
                    let number = store
                        .highlight
                        .get()
                        .unwrap_or_else(|| store.chapter.with(|c| c.0.verses[0].number));
                    SharedString::from(store.verse_copy_text(
                        number,
                        &if format.trim().is_empty() {
                            default_copy_format()
                        } else {
                            format
                        },
                    ))
                })
                .text_sm()
                .text_color(reader)
                .p_3()
                .rounded(move || theme().radius)
                .bg(move || theme().card),
            ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(chip(
                    "copy-reset",
                    "還原預設",
                    || false,
                    move || draft.set(default_copy_format()),
                ))
                .child(view().flex_1())
                .child(
                    when(
                        move || store.settings.with(|s| s.copy_format != draft.get()),
                        move || chip("copy-save", "儲存格式", || true, save),
                    )
                    .otherwise(|| label("已儲存")),
                ),
        )
}

/// The settings panel: a drawer on the right edge, full height.
fn settings_drawer(store: Store) -> impl IntoElement {
    let theme_pref = move || store.settings.with(|s| s.theme);
    let font = move || store.settings.with(|s| s.font_size);
    dialog()
        .animation(ModalAnimation::Fade)
        .on_cancel(move || store.close_overlay())
        .flex_1()
        .flex_row()
        .justify_end()
        .child(backdrop(move || store.close_overlay()))
        .child(
            view()
                .test_id("settings-panel")
                .w(move || px(if touch() { 380.0 } else { 340.0 }))
                .max_w(percentage(0.92))
                .h_full()
                .bg(move || theme().card)
                .border_l_1()
                .border_color(move || theme().border)
                .px_4()
                .pt_4()
                .pb_keyboard_plus(px(16.0))
                .gap_4()
                .child(panel_header("設定", "settings-close", move || {
                    store.close_overlay()
                }))
                .child(
                    scroll().flex_1().min_h(px(0.0)).child(
                        view()
                            .gap_4()
                            .child(
                                section("主題", None)
                                    .child(view().flex_row().flex_wrap().gap_1().children(
                                        ThemePreference::ALL.into_iter().map(move |pref| {
                                            chip(
                                                format!("theme-{}", pref.label_zh()),
                                                pref.label_zh(),
                                                move || theme_pref() == pref,
                                                move || store.set_theme(pref),
                                            )
                                        }),
                                    ))
                                    .child(when(
                                        move || theme_pref() == ThemePreference::System,
                                        move || {
                                            label(move || {
                                                let r = store.resolved.get();
                                                SharedString::from(r.source.note_zh(r.dark))
                                            })
                                        },
                                    )),
                            )
                            .child(
                                section("字體大小", None)
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(chip(
                                                "font-minus",
                                                "−",
                                                || false,
                                                move || store.bump_font(-2),
                                            ))
                                            .child(
                                                text(move || {
                                                    SharedString::from(format!("{} px", font()))
                                                })
                                                .test_id("font-size")
                                                .min_w(px(56.0))
                                                .text_sm()
                                                .tabular_nums()
                                                .text_color(reader),
                                            )
                                            .child(chip(
                                                "font-plus",
                                                "+",
                                                || false,
                                                move || store.bump_font(2),
                                            )),
                                    )
                                    .child(
                                        view()
                                            .flex_row()
                                            .gap_1()
                                            .child(chip(
                                                "font-small",
                                                "小",
                                                move || font() == FONT_SMALL,
                                                move || store.set_font_size(FONT_SMALL),
                                            ))
                                            .child(chip(
                                                "font-medium",
                                                "中",
                                                move || font() == FONT_MEDIUM,
                                                move || store.set_font_size(FONT_MEDIUM),
                                            ))
                                            .child(chip(
                                                "font-large",
                                                "大",
                                                move || font() == FONT_LARGE,
                                                move || store.set_font_size(FONT_LARGE),
                                            )),
                                    ),
                            )
                            .child(daily_settings(store))
                            .child(copy_settings(store))
                            .child(operation_hints())
                            .child(label(settings_location_note_zh())),
                    ),
                ),
        )
}
