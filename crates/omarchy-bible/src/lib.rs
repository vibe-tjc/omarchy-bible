//! 聖經 (omarchy-bible) in Native Shell: the root component and its UI set.
//!
//! - `settings`: persisted preferences and the palette (plain Rust)
//! - `store`: the reader's state and its only writers
//! - `ui`: the app's theme tokens and styled controls over `nsh_base`
//! - `pages`: the reader, the overlays and the Hebrew page

pub mod pages;
pub mod settings;
pub mod store;
pub mod ui;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bible_core::Bible;
#[cfg(not(target_os = "android"))]
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

use crate::settings::omarchy_stamp;
use crate::store::{Overlay, SettingsFile, Store};

/// How often the Omarchy theme directory is checked while following the
/// system (the GPUI app polled at the same rate).
const THEME_POLL: Duration = Duration::from_millis(1500);

/// The app's UI set; `nsh.json` `"root"` names [`App`].
#[native_module("omarchy-bible/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The embedded Bible, parsed once per process.
pub fn bible() -> Arc<Bible> {
    static BIBLE: OnceLock<Arc<Bible>> = OnceLock::new();
    BIBLE
        .get_or_init(|| Arc::new(bible_core::load_bible().expect("load embedded CUV 神版 + KJV")))
        .clone()
}

/// The props of [`App`].
#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    /// Where settings are read and saved: the user's file when unset.
    /// Tests give a temporary path so they never touch it.
    pub settings_path: Prop<Option<SharedString>>,
}

/// The root: the reader with its overlays, or the Hebrew page.
#[component]
pub fn App(props: AppProps) -> impl IntoElement {
    let file = match props.settings_path.get_untracked() {
        Some(path) => SettingsFile(Some(std::path::PathBuf::from(path.as_ref()))),
        None => SettingsFile::user(),
    };
    let store = Store::new(bible(), file, dark());
    provide_context(store);

    follow_theme(store);
    shortcuts(store);
    debug_start_screen(store);

    let content = move || {
        view()
            .flex_1()
            .bg(move || ui::theme::theme().background)
            .text_color(move || ui::theme::theme().foreground)
            .child(pages::reader::reader_screen())
            .child(pages::overlays::overlays())
    };
    // Desktop roots show their content in a window they declare; it takes
    // the title, size and app id that `main.rs` launches with.
    #[cfg(not(target_os = "android"))]
    return app_window().id("main").content(content);
    #[cfg(target_os = "android")]
    content().p_safe_area().style_with(|s| {
        // The keyboard covers the bottom inset.
        if keyboard_height().0 > 0.0 {
            s.pb_keyboard()
        } else {
            s
        }
    })
}

/// Draws the app with the resolved palette, and re-resolves it when the
/// Omarchy theme or the system appearance changes.
fn follow_theme(store: Store) {
    effect(move || {
        let resolved = store.resolved.get();
        set_tokens(ui::theme::tokens_for(resolved.palette));
        set_color_scheme(if resolved.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        });
    });
    // The system appearance, read in a binding of its own so a change of it
    // re-resolves `System`.
    effect(move || {
        let _ = store.settings.with(|s| s.theme);
        store.refresh_system_theme(untracked(dark));
    });
    let last = stored(omarchy_stamp());
    set_interval(THEME_POLL, move || {
        let stamp = omarchy_stamp();
        if last.replace(stamp) != stamp {
            store.refresh_system_theme(dark());
        }
    });
}

/// The keyboard: `[` `]` chapters, `/` search, `Escape` (or Android's Back)
/// out of what is open. Ctrl+Q
/// and Cmd+Q quit through the platform, which keeps them.
fn shortcuts(store: Store) {
    let reading =
        move || !store.menu.get_untracked() && store.overlay.get_untracked() == Overlay::None;
    on_key("[", move |_| {
        if reading() {
            store.prev_chapter();
        }
    });
    on_key("]", move |_| {
        if reading() {
            store.next_chapter();
        }
    });
    on_key("/", move |_| {
        if reading() {
            store.open_overlay(Overlay::Search);
        }
    });
    on_key_with(
        "escape",
        KeyOptions {
            when: nsh_core::keymap::When::Always,
            ..KeyOptions::default()
        },
        move |_| {
            store.escape();
        },
    );
    // Android's Back: the same, and out of the app when nothing is open.
    on_back_press(move || store.escape());
}

/// Debug builds only: `OMARCHY_BIBLE_SCREEN` opens a screen at start
/// (`books`, `chapters`, `search`, `settings`, `share`, `hebrew`, `focus`, `jump`, `daily`, or
/// a reference such as `約3:16`), for screenshots of each screen.
#[cfg(debug_assertions)]
fn debug_start_screen(store: Store) {
    let Ok(screen) = std::env::var("OMARCHY_BIBLE_SCREEN") else {
        return;
    };
    match screen.as_str() {
        "books" => store.open_overlay(Overlay::BookPicker),
        "chapters" => store.open_overlay(Overlay::ChapterPicker),
        "search" => store.open_overlay(Overlay::Search),
        "settings" => store.open_overlay(Overlay::Settings),
        "focus" => store.focused.set(true),
        "jump" => store.open_overlay(Overlay::Jump),
        "daily" => store.open_overlay(Overlay::Daily),
        "share" => {
            store.open_share();
            for n in [3, 4, 6] {
                store.tap_verse(n);
            }
        }
        "hebrew" => {
            store.open_hebrew(1);
            store.select_hebrew_word(0);
        }
        reference => {
            store.set_jump_draft(reference);
            store.submit_jump();
        }
    }
}

#[cfg(not(debug_assertions))]
fn debug_start_screen(_: Store) {}
