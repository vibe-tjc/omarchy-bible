//! The reader's state: one `Copy` store of signals, made once by the root
//! and given to the screens through context. Its methods are the only
//! writers; views read through it in bindings.
//!
//! The Bible itself is immutable and shared through a `Stored` handle, so
//! nothing re-renders when it is read.

use std::collections::BTreeSet;
use std::sync::Arc;

use bible_core::{
    Bible, BookEntry, Chapter, SearchHit, ShareLayout, ShareOptions, SharePayload, ShareTarget,
    ShareText, Testament, TranslationId, ViewMode, format_ref_zh, parse_bible_ref, share_payload,
};
use nsh_core::prelude::*;

use crate::settings::{
    AppSettings, FONT_MAX, FONT_MIN, ResolvedTheme, ThemePreference, resolve_theme,
};

/// Results shown in the search panel; the total is still reported.
pub const SEARCH_DISPLAY_CAP: usize = 80;
/// 4×4 book grid; the New Testament fits in two pages.
pub const BOOK_GRID_PAGE_SIZE: usize = 16;

/// The open accordion section of the Hebrew word detail (at most one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HebrewSection {
    Strongs,
    Morph,
    Pos,
}

/// The overlay over the reader, if any. One at a time, as in the GPUI app,
/// where opening one closed the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    #[default]
    None,
    BookPicker,
    ChapterPicker,
    Search,
    Settings,
}

/// Where the settings are read from and written to. Tests point it at a
/// temporary file so they never touch the user's settings.
#[derive(Clone)]
pub struct SettingsFile(pub Option<std::path::PathBuf>);

impl SettingsFile {
    pub fn user() -> Self {
        Self(Some(AppSettings::config_path()))
    }

    pub fn load(&self) -> AppSettings {
        match &self.0 {
            Some(path) => AppSettings::load_from(path),
            None => AppSettings::default(),
        }
    }

    pub fn save(&self, settings: &AppSettings) {
        if let Some(path) = &self.0
            && let Err(err) = settings.save_to(path)
        {
            log::warn!("omarchy-bible: failed to save settings: {err}");
        }
    }
}

#[derive(Clone, Copy)]
pub struct Store {
    bible: Stored<Arc<Bible>>,
    file: Stored<SettingsFile>,
    pub book_index: Signal<usize>,
    pub chapter: Signal<Arc<ChapterData>>,
    pub settings: Signal<AppSettings>,
    pub resolved: Signal<ResolvedTheme>,
    pub overlay: Signal<Overlay>,
    pub highlight: Signal<Option<u32>>,
    /// Asks the reader to scroll to this verse; a counter so the same verse
    /// can be asked twice.
    pub scroll_request: Signal<(u64, Option<u32>)>,
    /// The share panel is open and verse taps select.
    pub sharing: Signal<bool>,
    /// The selected verse numbers of the open chapter.
    pub selected: Signal<BTreeSet<u32>>,
    pub share_texts: Signal<Vec<ShareText>>,
    pub share_target: Signal<ShareTarget>,
    pub share_layout: Signal<ShareLayout>,
    pub share_numbers: Signal<bool>,
    pub search_query: Signal<String>,
    pub search_all_lanes: Signal<bool>,
    pub search_hits: Signal<Arc<Vec<SearchHit>>>,
    pub search_total: Signal<usize>,
    pub book_picker_testament: Signal<Testament>,
    pub book_picker_page: Signal<usize>,
    pub jump_draft: Signal<String>,
    pub jump_error: Signal<bool>,
    pub hebrew_verse: Signal<Option<u32>>,
    pub hebrew_word: Signal<Option<usize>>,
    pub hebrew_section: Signal<Option<HebrewSection>>,
    /// The text last put on the clipboard, so 複製 can say 已複製 while the
    /// share is unchanged.
    pub copied: Signal<Option<(ShareTarget, String)>>,
    system_dark: Signal<bool>,
}

/// A loaded chapter, wrapped so the signal compares it cheaply.
#[derive(Debug)]
pub struct ChapterData(pub Chapter);

impl PartialEq for ChapterData {
    fn eq(&self, other: &Self) -> bool {
        self.0.book == other.0.book && self.0.chapter == other.0.chapter
    }
}

impl Store {
    pub fn new(bible: Arc<Bible>, file: SettingsFile, system_dark: bool) -> Self {
        let settings = file.load();
        let resolved = resolve_theme(settings.theme, system_dark);
        let first = bible.load_chapter_at(0, 1).expect("load 創世記 1");
        let first_verse = first.verses.first().map(|v| v.number);
        Self {
            bible: stored(bible),
            file: stored(file),
            book_index: signal(0),
            chapter: signal(Arc::new(ChapterData(first))),
            settings: signal(settings),
            resolved: signal(resolved),
            overlay: signal(Overlay::None),
            highlight: signal(None),
            scroll_request: signal((0, first_verse)),
            sharing: signal(false),
            selected: signal(BTreeSet::new()),
            share_texts: signal(Vec::new()),
            share_target: signal(ShareTarget::default()),
            share_layout: signal(ShareLayout::default()),
            share_numbers: signal(true),
            search_query: signal(String::new()),
            search_all_lanes: signal(false),
            search_hits: signal(Arc::new(Vec::new())),
            search_total: signal(0),
            book_picker_testament: signal(Testament::Old),
            book_picker_page: signal(0),
            jump_draft: signal(String::new()),
            jump_error: signal(false),
            hebrew_verse: signal(None),
            hebrew_word: signal(None),
            hebrew_section: signal(None),
            copied: signal(None),
            system_dark: signal(system_dark),
        }
    }

    pub fn bible(&self) -> Arc<Bible> {
        self.bible.with(|b| b.clone())
    }

    pub fn entry(&self) -> BookEntry {
        let index = self.book_index.get();
        self.bible
            .with(|b| b.book_at(index))
            .expect("book index in range")
    }

    pub fn catalog(&self) -> Vec<BookEntry> {
        self.bible.with(|b| b.catalog())
    }

    pub fn lanes(&self) -> Vec<TranslationId> {
        self.settings.with(|s| s.view_mode.lanes())
    }

    // ── Navigation ────────────────────────────────────────────────────

    /// Opens `chapter` of book `book_index`, scrolled to `verse` (or the
    /// top) with `verse` highlighted. While sharing, the selection starts
    /// over in the new chapter; the pickers close.
    pub fn goto(&self, book_index: usize, chapter: u32, verse: Option<u32>) {
        let Ok(loaded) = self.bible.with(|b| b.load_chapter_at(book_index, chapter)) else {
            return;
        };
        let top = verse.or_else(|| loaded.verses.first().map(|v| v.number));
        batch(|| {
            self.book_index.set(book_index);
            self.chapter.set(Arc::new(ChapterData(loaded)));
            self.highlight.set(verse);
            self.scroll_request.update(|(n, v)| {
                *n += 1;
                *v = top;
            });
            if self.sharing.get_untracked() {
                self.selected.set(self.default_selection());
            }
            if matches!(
                self.overlay.get_untracked(),
                Overlay::BookPicker | Overlay::ChapterPicker
            ) {
                self.overlay.set(Overlay::None);
            }
        });
    }

    pub fn goto_chapter(&self, chapter: u32) {
        self.goto(self.book_index.get_untracked(), chapter, None);
    }

    /// The previous chapter, crossing into the previous book at chapter 1.
    pub fn prev_chapter(&self) {
        let chapter = self.chapter.with_untracked(|c| c.0.chapter);
        let index = self.book_index.get_untracked();
        if chapter > 1 {
            self.goto(index, chapter - 1, None);
        } else if index > 0
            && let Some(prev) = self.bible.with(|b| b.book_at(index - 1))
        {
            self.goto(index - 1, prev.chapter_count, None);
        }
    }

    /// The next chapter, crossing into the next book after the last one.
    pub fn next_chapter(&self) {
        let chapter = self.chapter.with_untracked(|c| c.0.chapter);
        let index = self.book_index.get_untracked();
        let (count, books) = self
            .bible
            .with(|b| (b.book_at(index).map_or(0, |e| e.chapter_count), b.len()));
        if chapter < count {
            self.goto(index, chapter + 1, None);
        } else if index + 1 < books {
            self.goto(index + 1, 1, None);
        }
    }

    /// Jumps to the typed reference (`1:3:5`, `約3:16`, `John 3:16`). Leaves
    /// the draft and flags it when it does not parse.
    pub fn submit_jump(&self) {
        let raw = self.jump_draft.get_untracked();
        let Some(parsed) = parse_bible_ref(&raw) else {
            self.jump_error.set(!raw.trim().is_empty());
            return;
        };
        // Prefer the OSIS match in case catalog order ever drifts.
        let found = self.bible.with(|b| {
            b.catalog()
                .into_iter()
                .find(|e| e.meta.osis == parsed.book.osis)
        });
        let Some(entry) = found else {
            self.jump_error.set(true);
            return;
        };
        let chapter = parsed.chapter.clamp(1, entry.chapter_count.max(1));
        batch(|| {
            self.jump_error.set(false);
            self.goto(entry.index, chapter, parsed.verse);
        });
    }

    pub fn set_jump_draft(&self, text: &str) {
        batch(|| {
            self.jump_draft.set(text.to_owned());
            self.jump_error.set(false);
        });
    }

    // ── Overlays ──────────────────────────────────────────────────────

    pub fn toggle_overlay(&self, overlay: Overlay) {
        if self.overlay.get_untracked() == overlay {
            self.overlay.set(Overlay::None);
        } else {
            self.open_overlay(overlay);
        }
    }

    pub fn open_overlay(&self, overlay: Overlay) {
        if overlay == Overlay::BookPicker {
            let entry = self
                .bible
                .with(|b| b.book_at(self.book_index.get_untracked()));
            if let Some(entry) = entry {
                let books = self.books_of(entry.meta.testament);
                let pos = books
                    .iter()
                    .position(|e| e.index == entry.index)
                    .unwrap_or(0);
                batch(|| {
                    self.book_picker_testament.set(entry.meta.testament);
                    self.book_picker_page.set(pos / BOOK_GRID_PAGE_SIZE);
                });
            }
        }
        self.overlay.set(overlay);
    }

    pub fn close_overlay(&self) {
        self.overlay.set(Overlay::None);
    }

    /// Escape: the Hebrew page, then the selection, then the overlay.
    pub fn escape(&self) {
        if self.hebrew_verse.get_untracked().is_some() {
            self.close_hebrew();
        } else if self.sharing.get_untracked() {
            self.close_share();
        } else {
            self.close_overlay();
        }
    }

    // ── Book picker ───────────────────────────────────────────────────

    pub fn books_of(&self, testament: Testament) -> Vec<BookEntry> {
        self.bible.with(|b| {
            b.catalog()
                .into_iter()
                .filter(|e| e.meta.testament == testament)
                .collect()
        })
    }

    pub fn book_pages(&self) -> usize {
        let testament = self.book_picker_testament.get();
        self.books_of(testament)
            .len()
            .div_ceil(BOOK_GRID_PAGE_SIZE)
            .max(1)
    }

    /// The books on the shown page, padded to the full grid with `None`.
    pub fn book_page(&self) -> Vec<Option<BookEntry>> {
        let testament = self.book_picker_testament.get();
        let books = self.books_of(testament);
        let pages = books.len().div_ceil(BOOK_GRID_PAGE_SIZE).max(1);
        let page = self.book_picker_page.get().min(pages - 1);
        let mut cells: Vec<Option<BookEntry>> = books
            .into_iter()
            .skip(page * BOOK_GRID_PAGE_SIZE)
            .take(BOOK_GRID_PAGE_SIZE)
            .map(Some)
            .collect();
        cells.resize(BOOK_GRID_PAGE_SIZE, None);
        cells
    }

    pub fn set_book_testament(&self, testament: Testament) {
        batch(|| {
            self.book_picker_testament.set(testament);
            self.book_picker_page.set(0);
        });
    }

    pub fn shift_book_page(&self, delta: i32) {
        let pages = self.book_pages() as i32;
        let next = (self.book_picker_page.get_untracked() as i32 + delta).rem_euclid(pages);
        self.book_picker_page.set(next as usize);
    }

    // ── Sharing ───────────────────────────────────────────────────────

    /// What a share starts with: the verse the reader went to, else the
    /// whole chapter.
    fn default_selection(&self) -> BTreeSet<u32> {
        let highlight = self.highlight.get_untracked();
        self.chapter.with_untracked(|c| {
            let numbers = c.0.verses.iter().map(|v| v.number);
            match highlight {
                Some(n) if c.0.verses.iter().any(|v| v.number == n) => BTreeSet::from([n]),
                _ => numbers.collect(),
            }
        })
    }

    pub fn toggle_share(&self) {
        if self.sharing.get_untracked() {
            self.close_share();
        } else {
            self.open_share();
        }
    }

    /// Opens the share panel with the default selection and the shown
    /// translations.
    pub fn open_share(&self) {
        let texts = self
            .lanes_untracked()
            .into_iter()
            .map(ShareText::Translation)
            .collect();
        batch(|| {
            self.overlay.set(Overlay::None);
            self.sharing.set(true);
            self.selected.set(self.default_selection());
            self.share_texts.set(texts);
        });
    }

    pub fn close_share(&self) {
        batch(|| {
            self.sharing.set(false);
            self.selected.set(BTreeSet::new());
        });
    }

    /// A tap on a verse while sharing adds it or takes it out.
    pub fn tap_verse(&self, number: u32) {
        if !self.sharing.get_untracked() {
            return;
        }
        self.selected.update(|set| {
            if !set.remove(&number) {
                set.insert(number);
            }
        });
    }

    pub fn select_all_verses(&self) {
        let all = self
            .chapter
            .with_untracked(|c| c.0.verses.iter().map(|v| v.number).collect());
        self.selected.set(all);
    }

    pub fn clear_selection(&self) {
        self.selected.set(BTreeSet::new());
    }

    /// Adds or removes a text, keeping 和合本, KJV, 希伯來文 order.
    pub fn toggle_share_text(&self, text: ShareText) {
        self.share_texts.update(|texts| {
            if let Some(i) = texts.iter().position(|t| *t == text) {
                texts.remove(i);
            } else {
                texts.push(text);
                texts.sort();
            }
        });
    }

    /// Whether the open chapter has the Hebrew (Old Testament).
    pub fn chapter_has_hebrew(&self) -> bool {
        self.chapter
            .with(|c| c.0.verses.iter().any(|v| v.hebrew.is_some()))
    }

    /// `詩篇 23:1，5–6`, or a prompt when nothing is selected.
    pub fn share_reference(&self) -> String {
        let numbers: Vec<u32> = self.selected.with(|s| s.iter().copied().collect());
        if numbers.is_empty() {
            return "尚未選取經節".to_owned();
        }
        self.chapter.with(|c| format_ref_zh(&c.0, &numbers))
    }

    /// What 複製 would put on the clipboard now.
    pub fn share_payload(&self) -> Option<SharePayload> {
        let numbers: Vec<u32> = self.selected.with(|s| s.iter().copied().collect());
        let options = ShareOptions {
            texts: self.share_texts.get(),
            target: self.share_target.get(),
            layout: self.share_layout.get(),
            numbers: self.share_numbers.get(),
        };
        self.chapter
            .with(|c| share_payload(&c.0, &numbers, &options))
    }

    pub fn copy_share(&self) {
        let Some(payload) = untracked(|| self.share_payload()) else {
            return;
        };
        let _ = match payload.html {
            Some(html) => {
                // Non-exhaustive: filled in from the default.
                let mut item = ClipboardItem::default();
                item.text = payload.text.clone();
                item.html = Some(html);
                set_clipboard_item(item)
            }
            None => set_clipboard_text(payload.text.clone()),
        };
        self.copied
            .set(Some((self.share_target.get_untracked(), payload.text)));
    }

    fn lanes_untracked(&self) -> Vec<TranslationId> {
        self.settings.with_untracked(|s| s.view_mode.lanes())
    }

    // ── Search ────────────────────────────────────────────────────────

    pub fn set_search_query(&self, text: &str) {
        self.search_query.set(text.to_owned());
        if text.trim().is_empty() {
            batch(|| {
                self.search_hits.set(Arc::new(Vec::new()));
                self.search_total.set(0);
            });
        }
    }

    pub fn set_search_all_lanes(&self, all: bool) {
        self.search_all_lanes.set(all);
        self.run_search();
    }

    /// Searches now (the panel debounces typing before calling this).
    pub fn run_search(&self) {
        let query = self.search_query.get_untracked();
        if query.trim().is_empty() {
            return;
        }
        let lanes = if self.search_all_lanes.get_untracked() {
            TranslationId::ALL.to_vec()
        } else {
            self.lanes_untracked()
        };
        let hits = self.bible.with(|b| b.search(&query, &lanes));
        batch(|| {
            self.search_total.set(hits.len());
            self.search_hits.set(Arc::new(
                hits.into_iter().take(SEARCH_DISPLAY_CAP).collect(),
            ));
        });
    }

    pub fn open_hit(&self, hit: &SearchHit) {
        batch(|| {
            self.goto(hit.book_index, hit.chapter, Some(hit.verse));
            self.close_overlay();
        });
    }

    pub fn open_first_hit(&self) {
        let first = self.search_hits.with_untracked(|h| h.first().cloned());
        if let Some(hit) = first {
            self.open_hit(&hit);
        }
    }

    // ── Hebrew ────────────────────────────────────────────────────────

    pub fn open_hebrew(&self, verse: u32) {
        batch(|| {
            self.hebrew_verse.set(Some(verse));
            self.hebrew_word.set(None);
            self.hebrew_section.set(None);
            self.overlay.set(Overlay::None);
        });
    }

    /// Back to the reader, highlighting and scrolling to the verse.
    pub fn close_hebrew(&self) {
        let verse = self.hebrew_verse.get_untracked();
        batch(|| {
            self.hebrew_verse.set(None);
            self.hebrew_word.set(None);
            self.hebrew_section.set(None);
            if let Some(n) = verse {
                self.highlight.set(Some(n));
                self.scroll_request.update(|(c, v)| {
                    *c += 1;
                    *v = Some(n);
                });
            }
        });
    }

    /// The words of the open Hebrew verse.
    pub fn hebrew_words(&self) -> Vec<bible_core::HebrewWord> {
        let Some(n) = self.hebrew_verse.get() else {
            return Vec::new();
        };
        self.chapter.with(|c| {
            c.0.verses
                .iter()
                .find(|v| v.number == n)
                .and_then(|v| v.hebrew.clone())
                .unwrap_or_default()
        })
    }

    /// A tap on a word column: selects it (opening its default section), or
    /// deselects it when it is already selected.
    pub fn select_hebrew_word(&self, index: usize) {
        if self.hebrew_word.get_untracked() == Some(index) {
            batch(|| {
                self.hebrew_word.set(None);
                self.hebrew_section.set(None);
            });
            return;
        }
        let words = untracked(|| self.hebrew_words());
        let section = words.get(index).and_then(default_section);
        batch(|| {
            self.hebrew_word.set(Some(index));
            self.hebrew_section.set(section);
        });
    }

    pub fn toggle_hebrew_section(&self, section: HebrewSection) {
        self.hebrew_section.update(|s| {
            *s = if *s == Some(section) {
                None
            } else {
                Some(section)
            };
        });
    }

    // ── Settings and theme ────────────────────────────────────────────

    fn update_settings(&self, change: impl FnOnce(&mut AppSettings)) {
        let mut next = self.settings.get_untracked();
        change(&mut next);
        let next = next.clamp();
        self.file.with(|f| f.save(&next));
        let resolved = resolve_theme(next.theme, self.system_dark.get_untracked());
        batch(|| {
            self.settings.set(next);
            self.resolved.set(resolved);
        });
    }

    pub fn set_theme(&self, theme: ThemePreference) {
        self.update_settings(|s| s.theme = theme);
    }

    pub fn set_font_size(&self, size: u32) {
        self.update_settings(|s| s.font_size = size);
    }

    pub fn bump_font(&self, delta: i32) {
        let current = self.settings.with_untracked(|s| s.font_size) as i32;
        self.set_font_size((current + delta).clamp(FONT_MIN as i32, FONT_MAX as i32) as u32);
    }

    pub fn set_view_mode(&self, mode: ViewMode) {
        self.update_settings(|s| s.view_mode = mode.sanitized());
    }

    /// Re-reads the system appearance and the Omarchy theme; updates the
    /// resolved theme only when it changed.
    pub fn refresh_system_theme(&self, system_dark: bool) {
        self.system_dark.set(system_dark);
        let pref = self.settings.with_untracked(|s| s.theme);
        if pref != ThemePreference::System {
            return;
        }
        self.resolved.set(resolve_theme(pref, system_dark));
    }
}

/// Strong's when it has one, else the form; nothing when it has neither.
fn default_section(word: &bible_core::HebrewWord) -> Option<HebrewSection> {
    let present = |s: &Option<String>| s.as_deref().is_some_and(|s| !s.trim().is_empty());
    if present(&word.strongs) {
        Some(HebrewSection::Strongs)
    } else if present(&word.morph) {
        Some(HebrewSection::Morph)
    } else {
        None
    }
}

/// The store the root provided. Read while building, never in a listener.
pub fn store() -> Store {
    use_context::<Store>().expect("the root provides the store")
}
