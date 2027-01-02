//! The reader's flows, headless on the real engine: what a user does and
//! what they then see. Each test has its own settings file in a temporary
//! directory, so none touches the user's.

use std::path::PathBuf;

use nsh_core::platform::{Idiom, Os};
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

struct App {
    app: Headless,
    settings: PathBuf,
}

impl std::ops::Deref for App {
    type Target = Headless;
    fn deref(&self) -> &Headless {
        &self.app
    }
}

impl std::ops::DerefMut for App {
    fn deref_mut(&mut self) -> &mut Headless {
        &mut self.app
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(dir) = self.settings.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn start_with(name: &str, settings_json: Option<&str>) -> App {
    start_at_width(name, settings_json, 980.0)
}

fn start_at_width(name: &str, settings_json: Option<&str>, width: f32) -> App {
    start_on(name, settings_json, width, Os::Linux, Idiom::Desktop)
}

fn start_phone(name: &str) -> App {
    start_on(name, None, 411.0, Os::Android, Idiom::Phone)
}

fn start_on(name: &str, settings_json: Option<&str>, width: f32, os: Os, idiom: Idiom) -> App {
    let dir =
        std::env::temp_dir().join(format!("omarchy-bible-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("settings.json");
    if let Some(json) = settings_json {
        std::fs::write(&settings, json).unwrap();
    }
    let path = settings.to_string_lossy().into_owned();
    let root = Root::new::<omarchy_bible::App>(move || omarchy_bible::AppProps {
        settings_path: Some(path.clone().into()).into(),
    });
    let mut config = EngineConfig::new(root);
    config.viewport = Size::new(Points(width), Points(760.0));
    config.environment.os = os;
    config.environment.idiom = idiom;
    let app = Headless::start(config).unwrap();
    let mut app = App { app, settings };
    // The Bible loads before the first frame: wait for the reader.
    app.wait_for_within("id:verses", std::time::Duration::from_secs(20))
        .expect("the reader shows");
    app
}

fn start(name: &str) -> App {
    start_with(name, None)
}

/// Opens a tool behind ⋯, where a narrow window keeps them.
fn press_more(app: &mut App, tool: &str) -> Result<(), String> {
    app.press("label:更多選項")?;
    app.press(tool)
}

fn change_versions(app: &mut App, toggles: &[&str]) -> Result<(), String> {
    app.press("id:versions")?;
    for id in toggles {
        app.press(&format!("id:version-{id}"))?;
    }
    app.press("id:versions-apply")?;
    app.wait_for_gone("id:versions-picker", std::time::Duration::from_secs(2))?;
    Ok(())
}

fn position(app: &App) -> String {
    app.screen()
        .texts()
        .into_iter()
        .find(|t| t.contains('/') && t.chars().all(|c| c.is_ascii_digit() || c == '/'))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn reader_reflows_when_sharing_and_focus_keeps_navigation() -> Result<(), String> {
    let mut app = start("reader-layout");
    let origins = |app: &App| -> Result<_, String> {
        let screen = app.screen();
        let zh = screen.layout("起初，神創造天地。")?.unwrap().bounds.origin;
        let en = screen
            .layout("text:/^In the beginning God created/")?
            .unwrap()
            .bounds
            .origin;
        Ok((zh, en))
    };
    let (zh, en) = origins(&app)?;
    assert!(en.x.0 > zh.x.0 + 300.0 && en.y == zh.y);
    assert!(!app.screen().shows("id:jump-input"));
    app.press("id:toggle-share")?;
    app.wait_for("id:share-panel")?;
    let (zh, en) = origins(&app)?;
    assert!(en.x == zh.x && en.y > zh.y);
    app.press("id:next-ch")?;
    app.wait_for("2/50")?;
    app.press("id:share-close")?;
    app.press("id:focus-mode")?;
    assert!(!app.screen().shows("id:toggle-share"));
    app.press_key("]")?;
    app.wait_for("創世記 3")?;
    app.press_key("escape")?;
    app.wait_for("id:toggle-share")?;
    Ok(())
}

#[test]
fn narrow_window_keeps_share_controls_below_the_reader() -> Result<(), String> {
    let mut app = start_at_width("narrow", None, 520.0);
    press_more(&mut app, "id:toggle-share")?;
    app.wait_for("id:share-panel")?;
    let screen = app.screen();
    let verses = screen.layout("id:verses")?.unwrap().bounds;
    let panel = screen.layout("id:share-panel")?.unwrap().bounds;
    let copy = screen.layout("id:share-copy")?.unwrap().bounds;
    let preview = screen.layout("id:share-preview-area")?.unwrap().bounds;
    assert!(preview.size.height.0 >= 60.0, "show at least two lines");
    assert!(verses.size.height.0 > 100.0 && panel.size.width.0 > 500.0);
    assert!(panel.origin.y.0 >= verses.origin.y.0 + verses.size.height.0 - 1.0);
    assert!(copy.origin.y > panel.origin.y && copy.origin.y.0 + copy.size.height.0 <= 760.0);
    app.press("id:next-ch")?;
    app.wait_for("2/50")?;
    Ok(())
}

#[test]
fn opens_at_genesis_one_in_compare_mode() -> Result<(), String> {
    let mut app = start("opens");
    app.wait_for("創世記")?;
    app.wait_for("1/50")?;
    app.wait_for("起初，神創造天地。")?;
    app.wait_for("In the beginning God created the heaven and the earth.")?;
    Ok(())
}

#[test]
fn chapter_buttons_step_and_cross_books() -> Result<(), String> {
    let mut app = start("step");
    app.wait_for("1/50")?;
    app.press("id:next-ch")?;
    app.wait_for("2/50")?;
    app.press("id:prev-ch")?;
    app.wait_for("1/50")?;
    // Before Genesis 1 there is nothing: it stays.
    app.press("id:prev-ch")?;
    app.wait_for("1/50")?;
    // Genesis 50 → Exodus 1.
    app.press("id:chapter-picker-btn")?;
    app.press("id:chapter-50")?;
    app.press("id:whole-chapter")?;
    app.wait_for("50/50")?;
    app.press("id:next-ch")?;
    app.wait_for("出埃及記")?;
    app.wait_for("1/40")?;
    // And back: Exodus 1 → Genesis 50.
    app.press("id:prev-ch")?;
    app.wait_for("創世記")?;
    app.wait_for("50/50")?;
    Ok(())
}

#[test]
fn bracket_keys_step_chapters() -> Result<(), String> {
    let mut app = start("keys");
    app.wait_for("1/50")?;
    app.press_key("]")?;
    app.wait_for("2/50")?;
    app.press_key("[")?;
    app.wait_for("1/50")?;
    Ok(())
}

#[test]
fn book_picker_navigates_only_after_a_verse_is_chosen() -> Result<(), String> {
    let mut app = start("books");
    app.press("id:book-picker-btn")?;
    app.wait_for("選擇書卷")?;
    app.press("id:book-tab-nt")?;
    app.press("label:約翰福音")?;
    app.press("id:chapter-3")?;
    app.wait_for("id:pick-verse-36")?;
    assert!(!app.screen().shows("id:pick-verse-37"));
    app.wait_for("1/50")?;
    app.press("id:back-to-chapters")?;
    app.press("id:chapter-3")?;
    app.press("id:pick-verse-16")?;
    app.wait_for("3/21")?;
    app.wait_for("text:/神愛世人/")?;
    app.press("id:toggle-share")?;
    app.wait_for("約翰福音 3:16")?;
    app.wait_for("已選 1 節")?;
    Ok(())
}

#[test]
fn book_picker_allows_back_cancel_and_single_chapter_books() -> Result<(), String> {
    let mut app = start("pages");
    app.press("id:book-picker-btn")?;
    app.wait_for("瑪拉基書")?;
    app.press("label:詩篇")?;
    app.wait_for("id:chapter-150")?;
    app.press("id:chapter-119")?;
    app.wait_for("id:pick-verse-176")?;
    app.press("id:back-to-chapters")?;
    app.press("id:back-to-books")?;
    app.press("label:出埃及記")?;
    app.press("id:chapter-2")?;
    app.wait_for("id:verse-picker")?;
    app.press_key("escape")?;
    app.wait_for("1/50")?;
    app.press("id:book-picker-btn")?;
    app.press("id:book-tab-nt")?;
    app.press("label:猶大書")?;
    app.wait_for("id:pick-verse-25")?;
    app.press("id:back-to-books")?;
    app.press("label:猶大書")?;
    app.press("id:whole-chapter")?;
    app.wait_for("1/1")?;
    Ok(())
}

#[test]
fn jump_field_goes_to_a_verse() -> Result<(), String> {
    let mut app = start("jump");
    app.press("id:toggle-jump")?;
    app.type_text("id:jump-input", "約3:16")?;
    app.press("id:jump-go")?;
    app.wait_for("約翰福音")?;
    app.wait_for("3/21")?;
    app.wait_for("text:/神愛世人/")?;
    // Numeric form: book 1, chapter 3.
    app.press("id:toggle-jump")?;
    app.clear("id:jump-input")?;
    app.type_text("id:jump-input", "1:3:5")?;
    app.submit("id:jump-input")?;
    app.wait_for("創世記")?;
    app.wait_for("3/50")?;
    Ok(())
}

#[test]
fn a_bad_reference_says_so_and_stays() -> Result<(), String> {
    let mut app = start("badjump");
    app.press("id:toggle-jump")?;
    app.type_text("id:jump-input", "不存在 9:9")?;
    app.press("id:jump-go")?;
    app.wait_for("text:/^找不到這段經文/")?;
    assert_eq!(position(&app), "1/50");
    // Typing again clears the error.
    app.type_text("id:jump-input", "x")?;
    app.wait_for_gone("text:/^找不到這段經文/", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn context_copy_uses_displayed_versions_and_saved_format() -> Result<(), String> {
    let mut app = start("context-copy");
    app.right_click("起初，神創造天地。")?;
    app.choose_menu_item("複製經文")?;
    assert_eq!(
        app.screen().clipboard(),
        Some(
            "創世記 1:1（和合本 1919 神版）\n起初，神創造天地。\n\n創世記 1:1（KJV）\nIn the beginning God created the heaven and the earth."
        )
    );
    change_versions(&mut app, &["Kjv"])?;
    app.press("id:open-settings")?;
    app.clear("id:copy-format")?;
    let template = r"{經文內容}\n【{經文} / {聖經版本}】";
    app.type_text("id:copy-format", template)?;
    let expected = "起初，神創造天地。\n【創世記 1:1 / 和合本 1919 神版】";
    app.wait_for(expected)?;
    app.press("id:copy-save")?;
    app.press("id:settings-close")?;
    app.wait_for_gone("id:settings-panel", std::time::Duration::from_secs(2))?;
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&app.settings).unwrap()).unwrap();
    assert_eq!(saved["copy_format"], template);
    app.right_click("起初，神創造天地。")?;
    app.choose_menu_item("複製經文")?;
    assert_eq!(app.screen().clipboard(), Some(expected));
    Ok(())
}

#[test]
fn holding_a_verse_copies_it_on_a_phone_only() -> Result<(), String> {
    let gone = std::time::Duration::from_secs(5);
    let mut app = start_phone("hold-copy");
    app.long_press("起初，神創造天地。")?;
    app.wait_for("已複製 創世記 1:1")?;
    assert!(
        app.screen()
            .clipboard()
            .is_some_and(|c| c.starts_with("創世記 1:1（和合本 1919 神版）\n起初"))
    );
    app.wait_for_gone("id:copied-verse", gone)?;
    // Holding is no tap: the selection of a share stays as it was.
    press_more(&mut app, "id:toggle-share")?;
    app.press("id:share-clear")?;
    app.long_press("起初，神創造天地。")?;
    app.wait_for("已複製 創世記 1:1")?;
    app.wait_for("尚未選取經節")?;
    drop(app);

    let mut app = start("hold-desktop");
    app.long_press("起初，神創造天地。")?;
    assert_eq!(app.screen().clipboard(), None);
    Ok(())
}

#[test]
fn back_closes_each_panel_on_a_phone() -> Result<(), String> {
    let gone = std::time::Duration::from_secs(2);
    let mut app = start_phone("back");
    for (open, shown) in [
        ("id:toggle-jump", "id:jump-input"),
        ("id:open-search", "id:search-panel"),
        ("id:toggle-share", "id:share-panel"),
        ("id:open-settings", "id:settings-panel"),
        ("label:希伯來文形態 >> nth=0", "id:hebrew-view"),
        ("id:focus-mode", "id:exit-focus"),
    ] {
        if open.starts_with("id:") && open != "id:open-search" {
            press_more(&mut app, open)?;
        } else {
            app.press(open)?;
        }
        app.wait_for(shown)?;
        app.back()?;
        app.wait_for_gone(shown, gone)?;
    }
    Ok(())
}

#[test]
fn a_phone_keeps_the_tools_behind_one_button() -> Result<(), String> {
    let gone = std::time::Duration::from_secs(2);
    // 1 Thessalonians: the longest name, on a small phone.
    let json = r#"{"daily_reading":true,"reading_position":[51,1]}"#;
    let mut app = start_on("more", Some(json), 320.0, Os::Android, Idiom::Phone);
    app.wait_for("帖撒羅尼迦前書")?;
    let screen = app.screen();
    let bounds = |s: &str| screen.layout(s).unwrap().unwrap().bounds;
    let (bar, more) = (bounds("id:toolbar"), bounds("label:更多選項"));
    assert!(bar.size.height.0 < 64.0, "one row");
    assert!(more.size.width.0 >= 44.0 && more.origin.x.0 + more.size.width.0 <= 320.0);
    assert!(!screen.shows("id:open-settings"));
    let search = bounds("label:搜尋");
    assert!(search.size.width.0 >= 44.0 && search.size.height.0 >= 44.0);
    assert!(search.origin.x.0 + search.size.width.0 <= more.origin.x.0);
    assert!(bounds("id:book-picker-btn").size.width.0 > 20.0);
    // Back closes the menu alone, whatever is open beneath it.
    press_more(&mut app, "id:toggle-share")?;
    app.wait_for("id:share-panel")?;
    app.press("label:更多選項")?;
    app.wait_for("id:open-daily")?;
    app.wait_for("✓")?;
    app.back()?;
    app.wait_for_gone("id:more-menu", gone)?;
    app.wait_for("id:share-panel")?;
    press_more(&mut app, "id:open-settings")?;
    app.wait_for("id:settings-panel")?;
    app.press("id:daily-toggle")?;
    app.back()?;
    app.wait_for_gone("id:settings-panel", gone)?;
    app.press("label:更多選項")?;
    app.wait_for("譯本：對照")?;
    assert!(!app.screen().shows("id:open-daily"), "off: not offered");
    Ok(())
}

#[test]
fn escape_closes_only_the_menu_in_a_narrow_window() -> Result<(), String> {
    let mut app = start_at_width("more-escape", None, 520.0);
    app.press("label:搜尋")?;
    app.wait_for("id:search-panel")?;
    app.press("label:更多選項")?;
    app.wait_for("id:more-menu")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:more-menu", std::time::Duration::from_secs(2))?;
    app.wait_for("id:search-panel")?;
    Ok(())
}

#[test]
fn chapters_turn_by_touch_while_focused() -> Result<(), String> {
    let mut app = start_phone("focus-arrows");
    press_more(&mut app, "id:focus-mode")?;
    app.press("id:next-ch")?;
    app.wait_for("創世記 2")?;
    app.press("id:prev-ch")?;
    app.wait_for("創世記 1")?;
    Ok(())
}

#[test]
fn the_arrows_stand_together_apart_from_the_pickers() -> Result<(), String> {
    for (mut app, target) in [
        (start_phone("toolbar-phone"), 44.0),
        (start("toolbar-desktop"), 0.0),
    ] {
        let screen = app.screen();
        let x = |id: &str| screen.layout(id).unwrap().unwrap().bounds.origin.x.0;
        assert!(x("id:book-picker-btn") < x("id:chapter-picker-btn"));
        assert!(x("id:chapter-picker-btn") < x("id:prev-ch"));
        assert!(x("id:prev-ch") < x("id:next-ch"));
        app.press("id:chapter-picker-btn")?;
        let screen = app.screen();
        let y = |id: &str| screen.layout(id).unwrap().unwrap().bounds.origin.y.0;
        // Rows of chapters are a finger apart on a phone.
        assert!(y("id:chapter-50") - y("id:chapter-1") >= target);
        assert!(y("id:chapter-7") - y("id:chapter-1") >= target);
    }
    Ok(())
}

#[test]
fn search_pages_clear_and_immediate_submit() -> Result<(), String> {
    let mut app = start("search-pages");
    app.press("id:open-search")?;
    app.type_text("id:search-input", "神")?;
    app.wait_for("id:search-next")?;
    app.press("id:search-next")?;
    app.wait_for("id:search-prev")?;
    app.wait_for("創世記 2:8")?;
    change_versions(&mut app, &["Cuv1919"])?;
    app.wait_for("沒有符合的經文")?;
    change_versions(&mut app, &["Kjv", "Cuv1919"])?;
    app.wait_for("創世記 1:1")?;
    app.press("id:search-clear")?;
    app.wait_for("輸入關鍵字（預設搜尋目前譯本）")?;
    app.type_text("id:search-input", "神愛世人")?;
    app.submit("id:search-input")?;
    app.wait_for("3/21")?;
    Ok(())
}

#[test]
fn search_finds_and_opens_a_verse() -> Result<(), String> {
    let mut app = start("search");
    app.press_key("/")?;
    app.wait_for("輸入關鍵字（預設搜尋目前譯本）")?;
    app.type_text("id:search-input", "神愛世人")?;
    app.wait_for("約翰福音 3:16")?;
    app.wait_for("1 筆")?;
    app.press("約翰福音 3:16")?;
    app.wait_for("約翰福音")?;
    app.wait_for("3/21")?;
    app.wait_for_gone("id:search-panel", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn search_reports_nothing_found_and_scope() -> Result<(), String> {
    let mut app = start("search-scope");
    app.press("id:open-search")?;
    app.type_text("id:search-input", "zzqqxx")?;
    app.wait_for("沒有符合的經文")?;
    // English, single CUV lane: no hits; all lanes: hits.
    app.press("id:search-close")?;
    change_versions(&mut app, &["Kjv"])?;
    app.press("id:open-search")?;
    app.clear("id:search-input")?;
    app.type_text("id:search-input", "only begotten")?;
    app.wait_for("沒有符合的經文")?;
    app.press("id:search-all")?;
    app.wait_for("約翰福音 3:16")?;
    Ok(())
}

#[test]
fn escape_closes_the_open_overlay() -> Result<(), String> {
    let mut app = start("escape");
    app.press("id:open-settings")?;
    app.wait_for("id:settings-panel")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:settings-panel", std::time::Duration::from_secs(2))?;
    app.press("id:chapter-picker-btn")?;
    app.wait_for("id:chapter-picker")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:chapter-picker", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn single_mode_shows_one_lane_and_persists() -> Result<(), String> {
    let mut app = start("single");
    app.wait_for("In the beginning God created the heaven and the earth.")?;
    assert!(!app.screen().shows("id:version-Kjv"));
    app.press("id:versions")?;
    app.press("id:version-Kjv")?;
    app.press("id:version-Cuv1919")?;
    app.wait_for("請至少選擇一個譯本")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:versions-picker", std::time::Duration::from_secs(2))?;
    app.wait_for("對照 ▾")?;
    change_versions(&mut app, &["Kjv"])?;
    app.wait_for("和合本 ▾")?;
    app.wait_for_gone(
        "In the beginning God created the heaven and the earth.",
        std::time::Duration::from_secs(2),
    )?;
    change_versions(&mut app, &["Cuv1919", "Kjv"])?;
    app.wait_for("KJV ▾")?;
    app.wait_for("In the beginning God created the heaven and the earth.")?;
    app.wait_for_gone("起初，神創造天地。", std::time::Duration::from_secs(2))?;
    let saved = std::fs::read_to_string(&app.settings).map_err(|e| e.to_string())?;
    assert!(saved.contains("\"kjv\""), "{saved}");
    change_versions(&mut app, &["Cuv1919"])?;
    app.wait_for("起初，神創造天地。")?;
    app.wait_for("對照 ▾")?;
    Ok(())
}

#[test]
fn share_starts_with_the_chapter_and_taps_toggle_verses() -> Result<(), String> {
    let mut app = start("share");
    app.press("id:toggle-share")?;
    app.wait_for("id:share-panel")?;
    app.wait_for("創世記 1:1–31")?;
    app.press("id:share-clear")?;
    app.wait_for("尚未選取經節")?;
    app.press("起初，神創造天地。")?;
    app.press("text:/^神說：「要有光」/")?;
    app.wait_for("創世記 1:1，3")?;
    // Only KJV, as notes.
    app.press("id:share-text-和合本")?;
    app.press("id:share-target-筆記")?;
    app.press("id:share-copy")?;
    let copied = app.screen().clipboard().unwrap_or_default().to_owned();
    assert_eq!(
        copied,
        "創世記 1:1 (KJV)\n1 In the beginning God created the heaven and the earth.\n\n\
         創世記 1:3 (KJV)\n3 And God said, Let there be light: and there was light."
    );
    app.wait_for("已複製")?;
    // A tap removes a verse again.
    app.press("起初，神創造天地。")?;
    app.wait_for("創世記 1:3")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:share-panel", std::time::Duration::from_secs(2))?;
    Ok(())
}

#[test]
fn share_after_a_jump_selects_that_verse() -> Result<(), String> {
    let mut app = start("share-jump");
    app.press("id:toggle-jump")?;
    app.type_text("id:jump-input", "約3:16")?;
    app.submit("id:jump-input")?;
    app.wait_for("text:/^「神愛世人/")?;
    app.press("id:toggle-share")?;
    app.wait_for("約翰福音 3:16")?;
    app.press("id:share-copy")?;
    let copied = app.screen().clipboard().unwrap_or_default().to_owned();
    assert!(copied.starts_with("¹⁶「神愛世人"), "{copied}");
    assert!(
        copied.ends_with("— 約翰福音 3:16 (和合本, KJV)"),
        "{copied}"
    );
    Ok(())
}

#[test]
fn settings_change_font_size_and_theme_and_persist() -> Result<(), String> {
    let mut app = start("settings");
    app.press("id:open-settings")?;
    app.wait_for("18 px")?;
    app.press("id:font-plus")?;
    app.wait_for("20 px")?;
    app.press("id:font-large")?;
    app.wait_for("22 px")?;
    app.press("id:theme-淺色")?;
    let saved = std::fs::read_to_string(&app.settings).map_err(|e| e.to_string())?;
    assert!(saved.contains("\"font_size\": 22"), "{saved}");
    assert!(saved.contains("\"light\""), "{saved}");
    app.press("id:theme-墨夜")?;
    let saved = std::fs::read_to_string(&app.settings).map_err(|e| e.to_string())?;
    assert!(saved.contains("\"midnight\""), "{saved}");
    Ok(())
}

#[test]
fn daily_reading_keeps_its_record_while_off_and_after_a_restart() -> Result<(), String> {
    let gone = std::time::Duration::from_secs(2);
    // A phone's width: the panel and its buttons fit there too.
    let mut app = start_at_width("daily", None, 390.0);
    assert!(!app.screen().shows("id:open-daily"), "off until turned on");
    press_more(&mut app, "id:open-settings")?;
    app.press("id:daily-toggle")?;
    app.press("id:settings-close")?;
    press_more(&mut app, "id:open-daily")?;
    app.wait_for("今日已讀 0 章")?;
    app.press("id:daily-mark")?;
    app.wait_for("今日已讀 1 章")?;
    app.press("id:daily-next")?;
    app.wait_for("2/50")?;
    press_more(&mut app, "id:open-settings")?;
    app.press("id:daily-toggle")?;
    app.press("id:settings-close")?;
    app.wait_for_gone("id:open-daily", gone)?;
    // Off: reading on is not tracked.
    app.press("id:next-ch")?;
    app.wait_for("3/50")?;
    let saved = std::fs::read_to_string(&app.settings).unwrap();
    drop(app);

    let mut app = start_with("daily-off", Some(&saved));
    app.wait_for("1/50")?;
    app.press("id:open-settings")?;
    app.press("id:daily-toggle")?;
    app.press("id:settings-close")?;
    app.press("id:next-ch")?;
    app.wait_for("2/50")?;
    let saved = std::fs::read_to_string(&app.settings).unwrap();
    drop(app);

    let mut app = start_with("daily-on", Some(&saved));
    app.wait_for("2/50")?;
    app.press("id:prev-ch")?;
    app.press("id:open-daily")?;
    app.wait_for("今日已讀 1 章")?;
    app.press("id:daily-mark")?;
    app.wait_for("今日已讀 0 章")?;
    Ok(())
}

#[test]
fn a_stamp_and_its_series_are_collected_with_the_last_chapter() -> Result<(), String> {
    // Revelation but for its last two chapters, read on an earlier day.
    let read: std::collections::BTreeMap<String, &str> =
        (1..=20).map(|n| (n.to_string(), "2026-01-01")).collect();
    let settings = serde_json::json!({
        "daily_reading": true,
        "reading_position": [65, 22],
        "completed": { "65": read },
    });
    let mut app = start_with("daily-stamp", Some(&settings.to_string()));
    app.wait_for("22/22")?;
    app.press("id:open-daily")?;
    app.wait_for("今日已讀 0 章")?;
    app.press("id:daily-mark")?;
    app.wait_for("藏書票 0 / 66　系列 0 / 10　已讀 21 章")?;
    // The last chapter is read but 21 was skipped: that is next.
    app.wait_for("接續閱讀 · 啟示錄 21 →")?;
    app.press("id:daily-next")?;
    app.wait_for("21/22")?;
    app.press("id:open-daily")?;
    app.press("id:daily-mark")?;
    app.wait_for("✦ 已收藏〈生命之樹〉")?;
    app.wait_for("藏書票 1 / 66　系列 1 / 10　已讀 22 章")?;
    app.wait_for("今日已讀 2 章")?;
    app.wait_for("接續閱讀 · 創世記 1 →")?;
    // Taking a mark away takes the stamp back.
    app.press("id:daily-mark")?;
    app.wait_for("藏書票 0 / 66　系列 0 / 10　已讀 21 章")?;
    // A stamp opens its book.
    app.press("id:daily-book-1")?;
    app.wait_for("1/40")?;
    Ok(())
}

#[test]
fn clearing_the_reading_record_asks_first_and_is_saved() -> Result<(), String> {
    let gone = std::time::Duration::from_secs(2);
    let json = r#"{"daily_reading":true,"font_size":22,"reading_position":[56,1],"completed":{"56":{"1":"2026-01-01"}}}"#;
    let mut app = start_with("daily-clear", Some(json));
    app.press("id:open-settings")?;
    app.press("id:daily-clear")?;
    app.wait_for("text:/^要清除 1 章已讀紀錄/")?;
    app.press("id:daily-clear-cancel")?;
    app.press("id:settings-close")?;
    app.press("id:open-daily")?;
    app.wait_for("✦ 已收藏〈接納之門〉")?;
    app.press("id:daily-close")?;
    app.press("id:open-settings")?;
    app.press("id:daily-clear")?;
    app.press("id:daily-clear-confirm")?;
    app.wait_for_gone("id:daily-clear", gone)?;
    let saved = std::fs::read_to_string(&app.settings).unwrap();
    drop(app);
    // Only the record goes: the switch, the place and the rest stay.
    let mut app = start_with("daily-cleared", Some(&saved));
    app.wait_for("腓利門書")?;
    app.press("id:open-daily")?;
    app.wait_for("藏書票 0 / 66　系列 0 / 10　已讀 0 章")?;
    app.press("id:daily-close")?;
    app.press("id:open-settings")?;
    app.wait_for("22 px")?;
    Ok(())
}

#[test]
fn saved_settings_are_read_at_start() -> Result<(), String> {
    let mut app = start_with(
        "saved",
        Some(r#"{ "theme": "light", "font_size": 26, "view_mode": { "single": "kjv" } }"#),
    );
    app.wait_for_gone("起初，神創造天地。", std::time::Duration::from_secs(2))?;
    app.wait_for("In the beginning God created the heaven and the earth.")?;
    assert!(!app.screen().shows("起初，神創造天地。"));
    app.press("id:open-settings")?;
    app.wait_for("26 px")?;
    Ok(())
}

#[test]
fn hebrew_page_shows_word_details_and_returns() -> Result<(), String> {
    let mut app = start("hebrew");
    // The verse number opens the study pane without unmounting the reader.
    app.press("label:希伯來文形態 >> nth=0")?;
    app.wait_for("創世記 1:1 · 希伯來文")?;
    app.wait_for("id:verses")?;
    app.wait_for("起初，神創造天地。")?;
    // The alignment's transliteration row of the first word.
    app.wait_for("bərēʾšiyt")?;
    assert!(!app.screen().shows("詞詳情"));
    // The first word: its detail opens with Strong's expanded.
    app.press("id:hebrew-word-0-0")?;
    app.wait_for("詞詳情")?;
    app.wait_for("id:hebrew-section-Strong's")?;
    let strongs_open = app.screen().shows("▼");
    assert!(
        strongs_open,
        "Strong's opens by default: {:?}",
        app.screen().texts()
    );
    // A second tap on the same word closes the detail.
    app.press("id:hebrew-word-0-0")?;
    app.wait_for_gone("詞詳情", std::time::Duration::from_secs(2))?;
    // Escape goes back to the reader at the verse.
    app.press_key("escape")?;
    app.wait_for("1/50")?;
    app.wait_for("id:verses")?;
    Ok(())
}

#[test]
fn new_testament_verses_have_no_hebrew_marker() -> Result<(), String> {
    let mut app = start("nt-hebrew");
    app.press("id:toggle-jump")?;
    app.type_text("id:jump-input", "太1")?;
    app.press("id:jump-go")?;
    app.wait_for("馬太福音")?;
    assert!(!app.screen().matches("label:希伯來文形態")?);
    assert!(app.screen().shows("1/28"));
    Ok(())
}

/// Every verse cell on screen shows its own number with its own text: the
/// pairs of (number, Chinese text) the screen reports, checked against the
/// chapter's data.
fn assert_cells_match(app: &App, osis: &str, chapter: u32) {
    let bible = bible_core::load_bible().unwrap();
    let index = bible.index_of(osis).unwrap();
    let loaded = bible.load_chapter_at(index, chapter).unwrap();
    let texts = app.screen().texts();
    let mut checked = 0;
    for w in texts.windows(2) {
        let Ok(n) = w[0].parse::<u32>() else {
            continue;
        };
        if w[1] == loaded.book_name_zh {
            continue;
        }
        let verse = loaded
            .verses
            .iter()
            .find(|v| v.number == n)
            .expect("verse in chapter");
        let zh = verse.get(bible_core::TranslationId::Cuv1919).unwrap();
        assert_eq!(w[1], zh, "verse {n} shows another verse's text");
        checked += 1;
    }
    assert!(checked > 5, "too few cells checked: {checked}");
}

#[test]
fn verses_far_down_a_long_chapter_render_their_own_text() -> Result<(), String> {
    let mut app = start("recycle");
    app.press("id:toggle-jump")?;
    // Psalm 119 has 176 verses; jumping to the end and back reuses cells for
    // other rows, which must then show their own verse.
    app.type_text("id:jump-input", "詩119:176")?;
    app.press("id:jump-go")?;
    app.wait_for("119/150")?;
    app.wait_for("text:/^我如亡羊走迷了路/")?;
    assert_cells_match(&app, "Ps", 119);
    app.press("id:toggle-jump")?;
    app.clear("id:jump-input")?;
    app.type_text("id:jump-input", "詩119:1")?;
    app.press("id:jump-go")?;
    app.wait_for("text:/^行為完全、遵行耶和華律法的/")?;
    assert_cells_match(&app, "Ps", 119);
    // Another chapter in the same cells.
    app.press("id:next-ch")?;
    app.wait_for("120/150")?;
    assert_cells_match(&app, "Ps", 120);
    Ok(())
}
