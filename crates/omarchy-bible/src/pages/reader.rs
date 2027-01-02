//! One scrolling list keeps translations aligned even when lines wrap differently.
use super::{hebrew, overlays, share};
use crate::store::{Overlay, Store, store};
use crate::ui::controls::{
    TOUCH_TARGET, backdrop, chip, control_text, field, label, menu_row, nav_button, search_button,
    tip, touch,
};
use crate::ui::theme::{reader, theme};
use bible_core::{TranslationId, ViewMode};
use nsh_base::dialog;
use nsh_core::element::AdaptiveColor;
use nsh_core::element::desktop::{MenuItem, popup_menu};
use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_core::{Haptic, HapticImpact};
use std::time::Duration;

pub fn reader_screen() -> impl IntoElement {
    let store = store();
    let narrow = signal(false);
    let width = signal(0.0_f32);
    let parallel = computed(move || {
        let count = store.settings.with(|s| s.view_mode.lane_count());
        count > 1 && width.get() >= 360.0 * count as f32
    });
    let search = move || {
        matches!(
            store.overlay.get(),
            Overlay::Search | Overlay::Versions { over_search: true }
        )
    };
    let study = move || store.hebrew_verse.get().is_some();
    view()
        .flex_1()
        .min_w(px(0.0))
        .on_layout(move |b: &Bounds<Points>| {
            narrow.set(b.size.width.0 < 690.0);
            if !narrow.get_untracked() {
                store.menu.set(false);
            }
        })
        .child(
            when(store.focused, move || {
                view()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_6()
                    .py_2()
                    .child(
                        label(move || SharedString::from(store.chapter.with(|c| c.0.title_zh())))
                            .flex_1(),
                    )
                    .child(chapter_arrows(store))
                    .child(chip(
                        "exit-focus",
                        "退出專注",
                        || false,
                        move || store.focused.set(false),
                    ))
            })
            .otherwise(move || toolbar(store, narrow)),
        )
        .child(when(
            move || store.overlay.get() == Overlay::Jump,
            move || jump(store),
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .style_with(move |s| {
                    if narrow.get() {
                        s.flex_col()
                    } else {
                        s.flex_row()
                    }
                })
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(0.0))
                        .items_center()
                        .on_layout(move |b: &Bounds<Points>| width.set(b.size.width.0))
                        .child(
                            view()
                                .flex_1()
                                .w_full()
                                .max_w(move || px(if parallel.get() { 1180.0 } else { 780.0 }))
                                .child(when(
                                    move || !store.focused.get(),
                                    move || heading(store, parallel),
                                ))
                                .child(verse_list(store, parallel)),
                        ),
                )
                .child(when(
                    move || store.sharing.get() || search() || study(),
                    move || {
                        view()
                            .style_with(move |s| {
                                if narrow.get() {
                                    // Typing leaves room for the results only.
                                    let typing = search() && keyboard_height().0 > 0.0;
                                    s.w_full()
                                        .h(percentage(if typing { 1.0 } else { 0.55 }))
                                        .border_t_1()
                                } else {
                                    s.w(px(336.0)).border_l_1()
                                }
                            })
                            .border_color(move || theme().border)
                            .bg(move || theme().card)
                            .child(when(store.sharing, move || share::share_panel(store)))
                            .child(when(search, move || overlays::search_panel(store)))
                            .child(when(study, hebrew::hebrew_screen))
                    },
                )),
        )
        .child(copied_notice(store))
        .child(when(store.menu, move || more_menu(store)))
}

/// Says which verse was copied, for a moment.
fn copied_notice(store: Store) -> impl IntoElement {
    effect(move || {
        if store.copied_verse.with(Option::is_some) {
            set_timeout(Duration::from_secs(2), move || store.copied_verse.set(None));
        }
    });
    when(
        move || store.copied_verse.with(Option::is_some),
        move || {
            view()
                .absolute()
                .top(px(12.0))
                .left(px(0.0))
                .right(px(0.0))
                .items_center()
                .pointer_events(PointerEvents::None)
                .child(
                    view()
                        .px_4()
                        .py_2()
                        .rounded_full()
                        .bg(move || theme().primary)
                        .child(
                            control_text(move || {
                                let verse = store.copied_verse.get().unwrap_or_default();
                                SharedString::from(format!("已複製 {verse}"))
                            })
                            .test_id("copied-verse")
                            .text_color(move || theme().primary_foreground),
                        ),
                )
        },
    )
}

/// The previous and next chapter, side by side.
fn chapter_arrows(store: Store) -> View {
    view()
        .flex_row()
        .gap_1()
        .child(nav_button("prev-ch", "‹", "上一章 [", move || {
            store.prev_chapter()
        }))
        .child(nav_button("next-ch", "›", "下一章 ]", move || {
            store.next_chapter()
        }))
}

/// A chip in an outline of its own: it opens a picker.
fn picker_chip(chip: impl IntoElement) -> View {
    view()
        .border_1()
        .border_color(move || theme().muted_foreground)
        .rounded(move || theme().radius)
        .child(chip)
}

/// The bar over the reader. In a narrow window it is one row that keeps the
/// place, the arrows and search, with everything else behind ⋯.
fn toolbar(store: Store, narrow: Signal<bool>) -> View {
    let book = chip(
        "book-picker-btn",
        move || SharedString::from(store.entry().meta.name_zh),
        || false,
        move || store.open_overlay(Overlay::BookPicker),
    );
    let chapter = chip(
        "chapter-picker-btn",
        move || {
            SharedString::from(format!(
                "{}/{}",
                store.chapter.with(|c| c.0.chapter),
                store.entry().chapter_count
            ))
        },
        || false,
        move || store.open_overlay(Overlay::ChapterPicker),
    );
    view()
        .test_id("toolbar")
        .flex_row()
        .items_center()
        .gap_2()
        .style_with(move |s| {
            if narrow.get() {
                s.px_3().py_2()
            } else {
                s.px_4().py_3().flex_wrap()
            }
        })
        .border_b_1()
        .border_color(move || theme().border)
        // A long book name gives way; what is beside it stays whole.
        .child(picker_chip(book).flex_shrink(1.0).min_w(px(0.0)))
        .child(picker_chip(chapter))
        .child(chapter_arrows(store).style_with(move |s| {
            if narrow.get() {
                s.flex_grow(1.0).justify_end()
            } else {
                s
            }
        }))
        .child(
            view()
                .flex_row()
                .gap_1()
                .child(search_button(
                    "open-search",
                    move || store.overlay.get() == Overlay::Search,
                    move || store.toggle_overlay(Overlay::Search),
                ))
                .child(when(narrow, move || {
                    nav_button("more", "⋯", "更多選項", move || store.menu.set(true))
                })),
        )
        .child(when(
            move || !narrow.get(),
            move || {
                dynamic(move || {
                    view()
                        .flex_1()
                        .flex_row()
                        .justify_end()
                        .items_center()
                        .gap_1()
                        .children(
                            tools(store, false)
                                .into_iter()
                                .map(|t| chip(t.id, t.label, t.active, t.press)),
                        )
                })
            },
        ))
}

/// Something the reader can open, as a chip in the toolbar or a row behind ⋯.
struct Tool {
    id: &'static str,
    label: Box<dyn Fn() -> SharedString>,
    active: Box<dyn Fn() -> bool>,
    press: Box<dyn Fn()>,
}

fn tools(store: Store, menu: bool) -> Vec<Tool> {
    let overlay = move |id, name: &'static str, kind| Tool {
        id,
        label: Box::new(move || name.into()),
        active: Box::new(move || store.overlay.get() == kind),
        press: Box::new(move || store.toggle_overlay(kind)),
    };
    let mut tools = vec![
        Tool {
            id: "versions",
            label: Box::new(move || {
                let name = store.settings.with(|s| match &s.view_mode {
                    ViewMode::Single(id) => id.short_label(),
                    ViewMode::Compare(_) => "對照",
                });
                SharedString::from(if menu {
                    format!("譯本：{name}")
                } else {
                    format!("{name} ▾")
                })
            }),
            active: Box::new(move || matches!(store.overlay.get(), Overlay::Versions { .. })),
            press: Box::new(move || {
                store.open_overlay(Overlay::Versions {
                    over_search: store.overlay.get_untracked() == Overlay::Search,
                })
            }),
        },
        overlay("toggle-jump", "跳轉", Overlay::Jump),
    ];
    if store.settings.with(|s| s.daily_reading) {
        tools.push(overlay("open-daily", "每日讀經", Overlay::Daily));
    }
    tools.extend([
        Tool {
            id: "toggle-share",
            label: Box::new(|| "分享".into()),
            active: Box::new(move || store.sharing.get()),
            press: Box::new(move || store.toggle_share()),
        },
        Tool {
            id: "focus-mode",
            label: Box::new(|| "專注".into()),
            active: Box::new(|| false),
            press: Box::new(move || {
                store.close_share();
                store.close_overlay();
                store.hebrew_verse.set(None);
                store.focused.set(true);
            }),
        },
        overlay("open-settings", "設定", Overlay::Settings),
    ]);
    tools
}

/// The list behind ⋯, under its button. What is open stays open beneath it,
/// so its row can show that and close it.
fn more_menu(store: Store) -> impl IntoElement {
    let close = move || store.menu.set(false);
    dialog()
        .animation(ModalAnimation::Fade)
        .on_cancel(close)
        .flex_1()
        .items_end()
        .pt(move || px(if touch() { 62.0 } else { 46.0 }))
        .px_3()
        .child(backdrop(close))
        .child(
            view()
                .test_id("more-menu")
                .min_w(px(200.0))
                .max_h(percentage(0.95))
                .p_1()
                .rounded(move || theme().radius)
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().popover)
                .child(
                    scroll()
                        .flex_shrink(1.0)
                        .min_h(px(0.0))
                        .child(
                            view().children(untracked(|| tools(store, true)).into_iter().map(
                                |t| {
                                    let press = t.press;
                                    menu_row(t.id, t.label, t.active, move || {
                                        batch(|| {
                                            close();
                                            press();
                                        })
                                    })
                                },
                            )),
                        ),
                ),
        )
}

fn jump(store: Store) -> View {
    view()
        .px_6()
        .pt_3()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    field(
                        "jump-input",
                        "約3:16 / John 3:16 / 1:3:5",
                        move || store.jump_draft.get(),
                        move |value| store.set_jump_draft(value),
                        move || store.submit_jump(),
                    )
                    .flex_1()
                    .label("跳轉到經文")
                    .auto_focus(true),
                )
                .child(chip(
                    "jump-go",
                    "前往",
                    || false,
                    move || store.submit_jump(),
                )),
        )
        .child(when(store.jump_error, || {
            text("找不到這段經文，試試「約3:16」或「1:3:5」")
                .text_sm()
                .text_color(move || theme().destructive)
        }))
}

fn heading(store: Store, parallel: Memo<bool>) -> View {
    view()
        .px_6()
        .pt_5()
        .pb_3()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    text(move || {
                        SharedString::from(store.chapter.with(|c| c.0.chapter.to_string()))
                    })
                    .text_size(px(40.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().primary),
                )
                .child(
                    view()
                        .child(
                            text(move || SharedString::from(store.entry().meta.name_zh))
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(reader),
                        )
                        .child(label(move || {
                            SharedString::from(store.chapter.with(|c| c.0.book_name_en.clone()))
                        })),
                ),
        )
        .child(
            when(parallel, move || {
                view()
                    .flex_row()
                    .pl(px(44.0))
                    .gap_8()
                    .children(TranslationId::ALL.iter().map(move |&id| {
                        when(
                            move || store.lanes().contains(&id),
                            move || label(id.label()).flex_1(),
                        )
                    }))
            })
            .otherwise(move || {
                label(move || {
                    SharedString::from(store.settings.with(|s| s.view_mode.header_label()))
                })
                .pl(px(44.0))
            }),
        )
}

fn verse_list(store: Store, parallel: Memo<bool>) -> impl IntoElement {
    let rows = element_ref();
    effect(move || {
        let (_, verse) = store.scroll_request.get();
        let index = verse
            .and_then(|n| {
                store
                    .chapter
                    .with_untracked(|c| c.0.verses.iter().position(|v| v.number == n))
            })
            .unwrap_or(0) as u32;
        set_timeout(std::time::Duration::ZERO, move || {
            rows.scroll_to_index(index, percentage(0.0), px(0.0), false)
        });
    });
    list(
        move || store.chapter.with(|c| c.0.verses.len()),
        move |at| verse_cell(store, at, parallel),
    )
    .keys(move || {
        store.chapter.with(|c| {
            c.0.verses
                .iter()
                .map(|v| (c.0.book_id, c.0.chapter, v.number))
                .collect::<Vec<_>>()
        })
    })
    .estimated_item_size(px(80.0))
    .content_padding_x(px(24.0))
    .content_padding_y(px(16.0))
    .row_gap(px(18.0))
    .test_id("verses")
    .flex_1()
    .element_ref(&rows)
}

/// A system without popup menus, where holding a verse copies it.
fn mobile() -> bool {
    matches!(os(), Os::Ios | Os::Android)
}

/// Makes a verse number a full target for a finger.
fn number_slop() -> EdgeInsets {
    EdgeInsets::all(px(if touch() {
        (TOUCH_TARGET - 28.0) / 2.0
    } else {
        0.0
    }))
}

fn verse_cell(store: Store, at: Position, parallel: Memo<bool>) -> impl IntoElement {
    let verse = computed(move || store.chapter.with(|c| c.0.verses.get(at.index()).cloned()));
    let number = move || verse.with(|v| v.as_ref().map_or(0, |v| v.number));
    let picked = move || store.sharing.get() && store.selected.with(|s| s.contains(&number()));
    let study = move || {
        !store.sharing.get()
            && verse.with(|v| {
                v.as_ref()
                    .and_then(|v| v.hebrew.as_ref())
                    .is_some_and(|w| !w.is_empty())
            })
    };
    let numeral = move || {
        text(move || SharedString::from(number().to_string()))
            .tabular_nums()
            .text_size(move || px(store.settings.with(|s| s.number_px()).min(15.0)))
            .text_color(move || {
                if picked() {
                    theme().primary_foreground
                } else {
                    theme().primary
                }
            })
    };
    view()
        .flex_row()
        .items_start()
        .gap_3()
        .on_context_menu(move |_: &ContextMenuEvent| {
            let number = untracked(number);
            // No popup menus there: a mouse's right button copies at once.
            if mobile() {
                store.copy_verse(number);
            } else {
                drop(popup_menu(vec![
                    MenuItem::new("複製經文").on_select(move || store.copy_verse(number)),
                ]));
            }
        })
        .rounded(move || theme().radius)
        .bg(move || {
            if store.hebrew_verse.get().or(store.highlight.get()) == Some(number()) {
                theme().accent
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(
            view().w(px(32.0)).items_center().child(
                when(study, move || {
                    nsh_base::button()
                        .accessibility_label("希伯來文形態")
                        .on_press(move |_: &()| store.open_hebrew(untracked(number)))
                        .cursor_pointer()
                        .rounded_full()
                        .w(px(28.0))
                        .h(px(28.0))
                        .hit_slop(number_slop)
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(move || theme().accent))
                        .child(numeral().tooltip(tip("研讀希伯來文")))
                })
                .otherwise(move || {
                    view()
                        .w(px(28.0))
                        .h(px(28.0))
                        .hit_slop(number_slop)
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .on_press(move || store.tap_verse(untracked(number)))
                        .border_1()
                        .border_color(move || {
                            if store.sharing.get() {
                                theme().primary
                            } else {
                                AdaptiveColor::TRANSPARENT
                            }
                        })
                        .bg(move || {
                            if picked() {
                                theme().primary
                            } else {
                                AdaptiveColor::TRANSPARENT
                            }
                        })
                        .child(numeral())
                }),
            ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .on_press(move || store.tap_verse(untracked(number)))
                .on_long_press(move |_: &PressEvent| {
                    // A held mouse button is no request to copy.
                    if mobile() {
                        haptic(Haptic::Impact(HapticImpact::Medium));
                        store.copy_verse(untracked(number));
                    }
                })
                .style_with(move |s| {
                    if parallel.get() {
                        s.flex_row().gap_8()
                    } else {
                        s.flex_col().gap_1()
                    }
                })
                .children(TranslationId::ALL.iter().map(move |&id| {
                    let size = move || {
                        store.settings.with(|s| {
                            if id.is_cjk() {
                                s.chinese_px()
                            } else {
                                s.english_px()
                            }
                        })
                    };
                    text(move || {
                        SharedString::from(
                            verse.with(|v| {
                                v.as_ref().and_then(|v| v.get(id)).unwrap_or("").to_owned()
                            }),
                        )
                    })
                    .min_w(px(0.0))
                    .style_with(move |s| {
                        if !store.lanes().contains(&id) {
                            s.hidden()
                        } else if parallel.get() {
                            s.flex_1()
                        } else {
                            s
                        }
                    })
                    .text_size(move || px(size()))
                    .line_height(move || px((size() * 1.65).round()))
                    .when(id.is_cjk(), |t| {
                        t.font_family(crate::ui::theme::READING_FONT_ZH)
                    })
                    .text_color(move || {
                        if id.is_cjk() {
                            reader()
                        } else {
                            theme().foreground
                        }
                    })
                })),
        )
}
