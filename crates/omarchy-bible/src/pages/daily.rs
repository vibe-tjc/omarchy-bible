//! 每日讀經: marks chapters read and shows the 66-book collection. What is
//! collected is always derived from the chapters read, never saved.

use bible_core::BookEntry;
use nsh_core::element::{CanvasView, Painter, rgb};
use nsh_core::prelude::*;

use crate::store::Store;
use crate::ui::controls::{action_button, chip, label, panel, panel_header, title, touch};
use crate::ui::theme::{reader, theme};

/// Each series and the index after its last book.
const SERIES: [(&str, usize); 10] = [
    ("摩西五經", 5),
    ("歷史書", 17),
    ("詩歌智慧書", 22),
    ("大先知書", 27),
    ("小先知書", 39),
    ("四福音", 43),
    ("使徒行傳", 44),
    ("保羅書信", 57),
    ("一般書信", 65),
    ("啟示錄", 66),
];

/// The color of a collected stamp, by series.
const SERIES_COLORS: [u32; 10] = [
    0x37655a, 0x7c4b3d, 0x63517a, 0x344f72, 0x735638, 0x2a6070, 0x315976, 0x695171, 0x496247,
    0x774455,
];

#[rustfmt::skip]
const STAMPS: [&str; 66] = [
    "起初的光", "紅海之路", "聖潔的祭壇", "曠野營地", "記念之言",
    "耶利哥城", "勇士的角聲", "拾穗之恩", "牧童的琴", "大衛之約", "所羅門的殿",
    "火焰馬車", "族譜之根", "重建聖殿", "歸回之路", "城牆守望", "王后的冠冕",
    "風暴之聲", "讚美之琴", "智慧珍珠", "日光之下", "沙崙玫瑰",
    "展翅上騰", "窯匠之手", "晨光憐憫", "枯骨新生", "獅子坑中",
    "慈繩愛索", "秋雨春雨", "公義之河", "山巔之城", "深海大魚", "伯利恆之星",
    "山間佳音", "守望樓", "歡呼之城", "殿的榮耀", "金燈臺", "公義日光",
    "天國之鑰", "服事之手", "好牧人", "海邊的呼召",
    "聖靈之火",
    "因信稱義", "愛的篇章", "瓦器之寶", "自由之路", "全副軍裝", "喜樂之歌", "萬有之首",
    "盼望之錨", "堅定不移", "信心榜樣", "公義冠冕", "善行之果", "接納之門",
    "信心之旅", "行道之鏡", "活潑盼望", "晨星升起", "彼此相愛", "真理之路", "接待之愛",
    "竭力守護",
    "生命之樹",
];

/// One SVG path per book, in canonical order, drawn in an 80 × 64 box.
const MOTIFS: &str = include_str!("../../../../resources/book-stamps.paths");

/// Psalms are counted in 篇, every other book in 章.
fn unit(book: &BookEntry) -> &'static str {
    if book.meta.osis == "Ps" { "篇" } else { "章" }
}

pub fn daily_panel(store: Store) -> View {
    panel()
        .test_id("daily-panel")
        .w(px(548.0))
        .max_h(percentage(0.9))
        .child(panel_header("每日讀經", "daily-close", move || {
            store.close_overlay()
        }))
        .child(dynamic(move || today(store)))
        // The list stays mounted, so marking a chapter keeps its place.
        .child(
            scroll()
                .flex_shrink(1.0)
                .min_h(px(0.0))
                .child(dynamic(move || collection(store))),
        )
}

/// The open chapter, its mark, and where to read next.
fn today(store: Store) -> View {
    let index = store.book_index.get();
    let chapter = store.chapter.with(|c| c.0.chapter);
    let book = store.entry();
    let marked = store.settings.with(|s| s.is_read(index, chapter));
    let collected = store.first_unread(index).is_none();
    let next = store.next_unread();
    view()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(title(store.chapter.with(|c| c.0.title_zh())))
                .child(label(format!("今日已讀 {} 章", store.read_today()))),
        )
        .child(action_button(
            "daily-mark",
            if marked {
                "✓ 本章已讀 · 取消標記"
            } else {
                "標記本章已讀"
            },
            || true,
            move || store.toggle_read(),
        ))
        .when(collected, |v| {
            v.child(
                text(format!("✦ 已收藏〈{}〉", STAMPS[index]))
                    .text_sm()
                    .text_color(reader),
            )
        })
        .child(match next {
            Some((i, n)) => {
                let name = if i == index {
                    book.meta.name_zh
                } else {
                    store.catalog()[i].meta.name_zh
                };
                chip(
                    "daily-next",
                    format!("接續閱讀 · {name} {n} →"),
                    || true,
                    move || store.goto(i, n, None),
                )
                .into_element()
            }
            None => label("✦ 全本聖經已讀完").into_element(),
        })
}

/// Every book's stamp, by series.
fn collection(store: Store) -> View {
    let books = store.catalog();
    let collected: Vec<bool> = (0..books.len())
        .map(|i| store.first_unread(i).is_none())
        .collect();
    let mut motifs = MOTIFS.lines();
    let mut sections = Vec::new();
    let mut start = 0;
    let mut badges = 0;
    for ((name, end), color) in SERIES.into_iter().zip(SERIES_COLORS) {
        let size = end - start;
        let earned = collected[start..end].iter().filter(|&&c| c).count();
        badges += usize::from(earned == size);
        let cells: Vec<_> = (start..end)
            .map(|i| {
                let motif = motifs.next().expect("one motif per book");
                book_cell(store, books[i], collected[i], motif, color)
            })
            .collect();
        sections.push(
            view()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(title(name))
                        .child(label(if earned == size {
                            "✦ 系列已集齊".to_owned()
                        } else {
                            format!("{earned} / {size} 卷")
                        })),
                )
                .child(view().flex_row().flex_wrap().gap_2().children(cells)),
        );
        start = end;
    }
    view()
        .gap_4()
        .child(label(format!(
            "藏書票 {} / {}　系列 {badges} / {}　已讀 {} 章",
            collected.iter().filter(|&&c| c).count(),
            books.len(),
            SERIES.len(),
            store.settings.with(|s| s.read_count()),
        )))
        .children(sections)
}

/// A book's stamp; a press opens its first unread chapter.
fn book_cell(
    store: Store,
    book: BookEntry,
    collected: bool,
    motif: &str,
    color: u32,
) -> impl IntoElement {
    let index = book.index;
    let read = store
        .settings
        .with(|s| s.completed.get(&index).map_or(0, |c| c.len()));
    let status = if collected {
        format!("✦ {}", STAMPS[index])
    } else {
        format!("{read} / {} {}", book.chapter_count, unit(&book))
    };
    nsh_base::button()
        .accessibility_label(format!("{}，{status}", book.meta.name_zh))
        .on_press(move |_: &()| {
            store.goto(index, store.first_unread(index).unwrap_or(1), None);
        })
        .w(px(94.0))
        .items_center()
        .gap_1()
        .py_2()
        .rounded(move || theme().radius)
        .cursor_pointer()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.75))
        .focus(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(stamp(motif, collected.then_some(color), read > 0))
        .child(
            text(book.meta.name_zh)
                .test_id(&format!("daily-book-{index}"))
                .style_with(|s| if touch() { s.text_sm() } else { s.text_xs() })
                .text_center()
                .number_of_lines(2)
                .text_color(reader),
        )
        .child(label(status).number_of_lines(1))
}

/// A perforated stamp: the series' color once collected, blue while
/// reading, gray before.
fn stamp(motif: &str, collected: Option<u32>, started: bool) -> CanvasView {
    let (paper, ink) = match collected {
        Some(color) => (color, 0xffdfa2),
        None if started => (0x374960, 0xbadbff),
        None => (0x424959, 0xb5bfce),
    };
    let frame = Bounds {
        origin: Point {
            x: Points(2.0),
            y: Points(2.0),
        },
        size: Size {
            width: Points(68.0),
            height: Points(60.0),
        },
    };
    canvas(
        Painter::new()
            .fill_color(rgb(paper))
            .fill_rect(2.0, 2.0, 68.0, 60.0)
            .stroke_color(rgb(ink))
            .line_width(3.0)
            .line_dash(&[Points(3.0), Points(3.0)])
            .stroke_rect(frame)
            .line_dash(&[])
            .translate(8.0, 9.5)
            .scale(0.7, 0.7)
            .line_width(2.5)
            .stroke_svg(motif),
    )
    .w(px(72.0))
    .h(px(64.0))
}
