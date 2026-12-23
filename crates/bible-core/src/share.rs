//! Sharing selected verses: references for a set of verse numbers and the
//! text put on the clipboard for each destination.
//!
//! A selection is a set of verse numbers in one chapter; which texts it
//! carries (和合本, KJV, the Hebrew) is chosen when sharing, not per verse.
//! Verses that follow each other form a run, and every format groups by run:
//! `約翰福音 3:16–18，20` is two runs.

use crate::{Chapter, TranslationId, Verse};

/// A text that can be shared for a verse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShareText {
    Translation(TranslationId),
    /// The MorphHB words of an Old Testament verse.
    Hebrew,
}

impl ShareText {
    /// The short name shown on the chip and in references.
    pub fn label(self) -> &'static str {
        match self {
            ShareText::Translation(TranslationId::Cuv1919) => "和合本",
            ShareText::Translation(TranslationId::Kjv) => "KJV",
            ShareText::Hebrew => "希伯來文",
        }
    }

    /// The verse's text, if it has one.
    pub fn of(self, verse: &Verse) -> Option<String> {
        match self {
            ShareText::Translation(id) => verse.get(id).map(str::to_owned),
            ShareText::Hebrew => verse
                .hebrew
                .as_ref()
                .filter(|w| !w.is_empty())
                .map(|words| {
                    words
                        .iter()
                        .map(|w| w.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                }),
        }
    }

    /// English texts cite `John 3:16`; the others `約翰福音 3:16`.
    fn english(self) -> bool {
        self == ShareText::Translation(TranslationId::Kjv)
    }

    /// Chinese runs its verses together; the others put a space between.
    fn verse_gap(self) -> &'static str {
        if self == ShareText::Translation(TranslationId::Cuv1919) {
            ""
        } else {
            " "
        }
    }
}

/// Where the copied text is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareTarget {
    /// Chat apps and email: superscript verse numbers, one line per text.
    #[default]
    Message,
    /// Word, Google Docs, slides: headings and paragraphs, as HTML.
    Document,
    /// Plain text notes, one verse per line.
    Notes,
    /// Tab-separated, one verse per row.
    Spreadsheet,
}

impl ShareTarget {
    pub const ALL: [ShareTarget; 4] = [
        ShareTarget::Message,
        ShareTarget::Document,
        ShareTarget::Notes,
        ShareTarget::Spreadsheet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShareTarget::Message => "訊息",
            ShareTarget::Document => "文件",
            ShareTarget::Notes => "筆記",
            ShareTarget::Spreadsheet => "試算表",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            ShareTarget::Message => "聊天軟體與電子郵件",
            ShareTarget::Document => "Word、Google 文件、簡報",
            ShareTarget::Notes => "分行的純文字",
            ShareTarget::Spreadsheet => "每節一列",
        }
    }
}

/// How several texts are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareLayout {
    /// 逐節對照: each verse in every text, then the next verse.
    #[default]
    VerseByVerse,
    /// 整段分列: the whole run in one text, then in the next.
    ByText,
}

impl ShareLayout {
    pub fn label(self) -> &'static str {
        match self {
            ShareLayout::VerseByVerse => "逐節對照",
            ShareLayout::ByText => "整段分列",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareOptions {
    /// In the order they are shown; empty shares nothing.
    pub texts: Vec<ShareText>,
    pub target: ShareTarget,
    pub layout: ShareLayout,
    /// Verse numbers before each verse.
    pub numbers: bool,
}

/// What goes on the clipboard: plain text, and HTML for a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharePayload {
    pub text: String,
    pub html: Option<String>,
}

/// Sorted verse numbers split where a number is skipped: `[16, 17, 18, 20]`
/// is `[(16, 18), (20, 20)]`.
pub fn verse_runs(numbers: &[u32]) -> Vec<(u32, u32)> {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for n in sorted {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == n => *last = n,
            _ => runs.push((n, n)),
        }
    }
    runs
}

fn run_label(&(a, b): &(u32, u32)) -> String {
    if a == b {
        format!("{a}")
    } else {
        format!("{a}–{b}")
    }
}

fn verses_label(runs: &[(u32, u32)], sep: &str) -> String {
    runs.iter().map(run_label).collect::<Vec<_>>().join(sep)
}

/// `約翰福音 3:16–18，20`; the chapter alone when nothing is selected.
pub fn format_ref_zh(chapter: &Chapter, numbers: &[u32]) -> String {
    cite_zh(chapter, &verse_runs(numbers))
}

/// `John 3:16–18, 20`; the chapter alone when nothing is selected.
pub fn format_ref_en(chapter: &Chapter, numbers: &[u32]) -> String {
    cite_en(chapter, &verse_runs(numbers))
}

fn cite_zh(chapter: &Chapter, runs: &[(u32, u32)]) -> String {
    if runs.is_empty() {
        return chapter.title_zh();
    }
    format!(
        "{} {}:{}",
        chapter.book_name_zh,
        chapter.chapter,
        verses_label(runs, "，")
    )
}

fn cite_en(chapter: &Chapter, runs: &[(u32, u32)]) -> String {
    if runs.is_empty() {
        return chapter.title_en();
    }
    format!(
        "{} {}:{}",
        chapter.book_name_en,
        chapter.chapter,
        verses_label(runs, ", ")
    )
}

fn superscript(n: u32) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string()
        .chars()
        .map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize])
        .collect()
}

/// The verses of one run that exist, with the texts each one has.
fn run_verses(
    chapter: &Chapter,
    &(a, b): &(u32, u32),
    texts: &[ShareText],
) -> Vec<(u32, Vec<(ShareText, String)>)> {
    chapter
        .verses
        .iter()
        .filter(|v| v.number >= a && v.number <= b)
        .map(|v| {
            let lanes = texts
                .iter()
                .filter_map(|&t| t.of(v).map(|s| (t, s)))
                .collect();
            (v.number, lanes)
        })
        .collect()
}

/// A run's reference for one text: `詩篇 23:1–2` or `Psalm 23:1–2`.
fn run_ref(chapter: &Chapter, run: &(u32, u32), text: ShareText) -> String {
    if text.english() {
        cite_en(chapter, &[*run])
    } else {
        cite_zh(chapter, &[*run])
    }
}

fn labels(texts: &[ShareText]) -> String {
    texts
        .iter()
        .map(|t| t.label())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The texts in `texts` that some verse of the selection has, in order.
fn present(chapter: &Chapter, numbers: &[u32], texts: &[ShareText]) -> Vec<ShareText> {
    texts
        .iter()
        .copied()
        .filter(|&t| {
            chapter
                .verses
                .iter()
                .any(|v| numbers.contains(&v.number) && t.of(v).is_some())
        })
        .collect()
}

/// The clipboard contents for `numbers` of `chapter`; `None` when nothing
/// would be copied.
pub fn share_payload(
    chapter: &Chapter,
    numbers: &[u32],
    options: &ShareOptions,
) -> Option<SharePayload> {
    let texts = present(chapter, numbers, &options.texts);
    let runs = verse_runs(numbers);
    if texts.is_empty() || runs.is_empty() {
        return None;
    }
    let numbered = options.numbers;
    let payload = match options.target {
        ShareTarget::Message => SharePayload {
            text: message(chapter, &runs, &texts, options.layout, numbered),
            html: None,
        },
        ShareTarget::Notes => SharePayload {
            text: notes(chapter, &runs, &texts, options.layout, numbered),
            html: None,
        },
        ShareTarget::Document => SharePayload {
            text: notes(chapter, &runs, &texts, options.layout, numbered),
            html: Some(document(chapter, &runs, &texts, options.layout, numbered)),
        },
        ShareTarget::Spreadsheet => SharePayload {
            text: spreadsheet(chapter, &runs, &texts),
            html: None,
        },
    };
    Some(payload)
}

/// ```text
/// ¹耶和華是我的牧者，我必不致缺乏。
/// ¹The LORD is my shepherd; I shall not want.
/// — 詩篇 23:1 (和合本, KJV)
/// ```
fn message(
    chapter: &Chapter,
    runs: &[(u32, u32)],
    texts: &[ShareText],
    layout: ShareLayout,
    numbered: bool,
) -> String {
    let mark = |n: u32| {
        if numbered {
            superscript(n)
        } else {
            String::new()
        }
    };
    let mut blocks = Vec::new();
    for run in runs {
        let verses = run_verses(chapter, run, texts);
        match layout {
            ShareLayout::VerseByVerse => {
                let body = verses
                    .iter()
                    .map(|(n, lanes)| {
                        lanes
                            .iter()
                            .map(|(_, s)| format!("{}{s}", mark(*n)))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                blocks.push(format!(
                    "{body}\n— {} ({})",
                    cite_zh(chapter, &[*run]),
                    labels(texts)
                ));
            }
            ShareLayout::ByText => {
                for &text in texts {
                    let body = verses
                        .iter()
                        .filter_map(|(n, lanes)| {
                            lanes
                                .iter()
                                .find(|(t, _)| *t == text)
                                .map(|(_, s)| format!("{}{s}", mark(*n)))
                        })
                        .collect::<Vec<_>>()
                        .join(text.verse_gap());
                    if body.is_empty() {
                        continue;
                    }
                    let cite = run_ref(chapter, run, text);
                    blocks.push(if text.english() {
                        format!("{body} ({cite} {})", text.label())
                    } else {
                        format!("{body}（{cite}，{}）", text.label())
                    });
                }
            }
        }
    }
    blocks.join("\n\n")
}

/// ```text
/// 詩篇 23:1–2 (和合本, KJV)
/// 1 耶和華是我的牧者，我必不致缺乏。
///   The LORD is my shepherd; I shall not want.
/// ```
fn notes(
    chapter: &Chapter,
    runs: &[(u32, u32)],
    texts: &[ShareText],
    layout: ShareLayout,
    numbered: bool,
) -> String {
    let mut blocks = Vec::new();
    for run in runs {
        let verses = run_verses(chapter, run, texts);
        match layout {
            ShareLayout::VerseByVerse => {
                let mut block = format!("{} ({})", cite_zh(chapter, &[*run]), labels(texts));
                for (n, lanes) in &verses {
                    let lead = if numbered {
                        format!("{n} ")
                    } else {
                        String::new()
                    };
                    let indent = " ".repeat(lead.chars().count());
                    for (i, (_, s)) in lanes.iter().enumerate() {
                        let prefix = if i == 0 { &lead } else { &indent };
                        block.push_str(&format!("\n{prefix}{s}"));
                    }
                }
                blocks.push(block);
            }
            ShareLayout::ByText => {
                for &text in texts {
                    let lines: Vec<String> = verses
                        .iter()
                        .filter_map(|(n, lanes)| {
                            let (_, s) = lanes.iter().find(|(t, _)| *t == text)?;
                            Some(if numbered {
                                format!("{n} {s}")
                            } else {
                                s.clone()
                            })
                        })
                        .collect();
                    if lines.is_empty() {
                        continue;
                    }
                    let cite = run_ref(chapter, run, text);
                    let header = if text.english() {
                        format!("{cite} ({})", text.label())
                    } else {
                        format!("{cite}（{}）", text.label())
                    };
                    blocks.push(format!("{header}\n{}", lines.join("\n")));
                }
            }
        }
    }
    blocks.join("\n\n")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A heading per run (or per run and text) and a paragraph per verse.
fn document(
    chapter: &Chapter,
    runs: &[(u32, u32)],
    texts: &[ShareText],
    layout: ShareLayout,
    numbered: bool,
) -> String {
    let num = |n: u32| {
        if numbered {
            format!("<sup>{n}</sup> ")
        } else {
            String::new()
        }
    };
    let dir = |t: ShareText| {
        if t == ShareText::Hebrew {
            " dir=\"rtl\""
        } else {
            ""
        }
    };
    let mut html = String::new();
    for run in runs {
        let verses = run_verses(chapter, run, texts);
        match layout {
            ShareLayout::VerseByVerse => {
                html.push_str(&format!(
                    "<h3>{} {}</h3>\n",
                    escape_html(&cite_zh(chapter, &[*run])),
                    escape_html(&labels(texts))
                ));
                for (n, lanes) in &verses {
                    for (i, (t, s)) in lanes.iter().enumerate() {
                        let lead = if i == 0 { num(*n) } else { String::new() };
                        html.push_str(&format!("<p{}>{lead}{}</p>\n", dir(*t), escape_html(s)));
                    }
                }
            }
            ShareLayout::ByText => {
                for &text in texts {
                    let body: Vec<String> = verses
                        .iter()
                        .filter_map(|(n, lanes)| {
                            let (_, s) = lanes.iter().find(|(t, _)| *t == text)?;
                            Some(format!("{}{}", num(*n), escape_html(s)))
                        })
                        .collect();
                    if body.is_empty() {
                        continue;
                    }
                    html.push_str(&format!(
                        "<h3>{} {}</h3>\n<p{}>{}</p>\n",
                        escape_html(&run_ref(chapter, run, text)),
                        text.label(),
                        dir(text),
                        body.join(text.verse_gap())
                    ));
                }
            }
        }
    }
    html
}

/// `經節編號 出處 和合本 KJV`, then one row per verse; the number is
/// book, chapter and verse as `BBCCCVVV`.
fn spreadsheet(chapter: &Chapter, runs: &[(u32, u32)], texts: &[ShareText]) -> String {
    let cell = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut rows = vec![format!(
        "經節編號\t出處\t{}",
        texts
            .iter()
            .map(|t| t.label())
            .collect::<Vec<_>>()
            .join("\t")
    )];
    for run in runs {
        for verse in chapter
            .verses
            .iter()
            .filter(|v| v.number >= run.0 && v.number <= run.1)
        {
            let mut row = vec![
                format!(
                    "{:02}{:03}{:03}",
                    chapter.book_id, chapter.chapter, verse.number
                ),
                format_ref_zh(chapter, &[verse.number]),
            ];
            row.extend(texts.iter().map(|t| cell(&t.of(verse).unwrap_or_default())));
            rows.push(row.join("\t"));
        }
    }
    rows.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HebrewWord;
    use std::sync::Arc;

    const CUV: ShareText = ShareText::Translation(TranslationId::Cuv1919);
    const KJV: ShareText = ShareText::Translation(TranslationId::Kjv);

    fn word(text: &str) -> HebrewWord {
        HebrewWord {
            text: text.into(),
            strongs: None,
            morph: None,
            translit: None,
            gloss_literal: None,
            gloss_idiomatic: None,
        }
    }

    /// Psalm 23 with verses 1–3 and 11; verse 1 has Hebrew, verse 3 no KJV.
    fn psalm() -> Chapter {
        let mut v1 = Verse::bilingual(1, "甲。", "One <a>.");
        v1.hebrew = Some(vec![word("א"), word("ב")]);
        let v3 = Verse::from_texts(3, vec![(TranslationId::Cuv1919, "丙。".into())]);
        Chapter {
            book: "Ps".into(),
            book_id: 19,
            book_name_zh: "詩篇".into(),
            book_name_en: "Psalm".into(),
            chapter: 23,
            verses: Arc::from(vec![
                v1,
                Verse::bilingual(2, "乙。", "Two\tsteps."),
                v3,
                Verse::bilingual(11, "丁。", "Eleven."),
            ]),
        }
    }

    fn opts(texts: &[ShareText], target: ShareTarget, layout: ShareLayout) -> ShareOptions {
        ShareOptions {
            texts: texts.to_vec(),
            target,
            layout,
            numbers: true,
        }
    }

    fn text(numbers: &[u32], o: &ShareOptions) -> String {
        share_payload(&psalm(), numbers, o)
            .expect("something to copy")
            .text
    }

    #[test]
    fn runs_split_at_gaps_whatever_the_order() {
        assert_eq!(verse_runs(&[20, 16, 18, 17, 17]), vec![(16, 18), (20, 20)]);
        assert_eq!(verse_runs(&[]), vec![]);
        let ps = psalm();
        assert_eq!(format_ref_zh(&ps, &[3, 1, 2, 11]), "詩篇 23:1–3，11");
        assert_eq!(format_ref_en(&ps, &[1, 3]), "Psalm 23:1, 3");
        assert_eq!(format_ref_zh(&ps, &[]), "詩篇 23");
    }

    #[test]
    fn message_verse_by_verse_cites_each_run_once() {
        let o = opts(&[CUV, KJV], ShareTarget::Message, ShareLayout::VerseByVerse);
        assert_eq!(
            text(&[1, 2, 11], &o),
            "¹甲。\n¹One <a>.\n\n²乙。\n²Two\tsteps.\n— 詩篇 23:1–2 (和合本, KJV)\n\n\
             ¹¹丁。\n¹¹Eleven.\n— 詩篇 23:11 (和合本, KJV)"
        );
    }

    #[test]
    fn message_by_text_joins_chinese_tight_and_english_with_spaces() {
        let mut o = opts(&[CUV, KJV], ShareTarget::Message, ShareLayout::ByText);
        assert_eq!(
            text(&[1, 2], &o),
            "¹甲。²乙。（詩篇 23:1–2，和合本）\n\n¹One <a>. ²Two\tsteps. (Psalm 23:1–2 KJV)"
        );
        o.numbers = false;
        assert_eq!(
            text(&[1, 2], &o),
            "甲。乙。（詩篇 23:1–2，和合本）\n\nOne <a>. Two\tsteps. (Psalm 23:1–2 KJV)"
        );
    }

    #[test]
    fn notes_indent_the_other_texts_under_the_number() {
        let mut o = opts(&[CUV, KJV], ShareTarget::Notes, ShareLayout::VerseByVerse);
        assert_eq!(
            text(&[2, 3], &o),
            "詩篇 23:2–3 (和合本, KJV)\n2 乙。\n  Two\tsteps.\n3 丙。"
        );
        o.numbers = false;
        assert_eq!(
            text(&[2, 3], &o),
            "詩篇 23:2–3 (和合本, KJV)\n乙。\nTwo\tsteps.\n丙。"
        );
        o.layout = ShareLayout::ByText;
        o.numbers = true;
        assert_eq!(
            text(&[2, 3], &o),
            "詩篇 23:2–3（和合本）\n2 乙。\n3 丙。\n\nPsalm 23:2–3 (KJV)\n2 Two\tsteps."
        );
    }

    #[test]
    fn spreadsheet_has_a_row_per_verse_and_no_tabs_inside_cells() {
        let o = opts(&[CUV, KJV], ShareTarget::Spreadsheet, ShareLayout::ByText);
        assert_eq!(
            text(&[2, 3], &o),
            "經節編號\t出處\t和合本\tKJV\n\
             19023002\t詩篇 23:2\t乙。\tTwo steps.\n\
             19023003\t詩篇 23:3\t丙。\t"
        );
    }

    #[test]
    fn document_is_html_with_a_notes_fallback() {
        let o = opts(
            &[KJV, ShareText::Hebrew],
            ShareTarget::Document,
            ShareLayout::ByText,
        );
        let payload = share_payload(&psalm(), &[1], &o).unwrap();
        assert_eq!(
            payload.html.as_deref(),
            Some(
                "<h3>Psalm 23:1 KJV</h3>\n<p><sup>1</sup> One &lt;a&gt;.</p>\n\
                 <h3>詩篇 23:1 希伯來文</h3>\n<p dir=\"rtl\"><sup>1</sup> א ב</p>\n"
            )
        );
        assert_eq!(
            payload.text,
            "Psalm 23:1 (KJV)\n1 One <a>.\n\n詩篇 23:1（希伯來文）\n1 א ב"
        );
    }

    #[test]
    fn texts_no_selected_verse_has_are_left_out() {
        let o = opts(
            &[CUV, ShareText::Hebrew],
            ShareTarget::Message,
            ShareLayout::VerseByVerse,
        );
        // Verse 2 has no Hebrew: the citation names only 和合本.
        assert_eq!(text(&[2], &o), "²乙。\n— 詩篇 23:2 (和合本)");
        let hebrew_only = opts(
            &[ShareText::Hebrew],
            ShareTarget::Message,
            ShareLayout::ByText,
        );
        assert_eq!(share_payload(&psalm(), &[2, 3], &hebrew_only), None);
        assert_eq!(share_payload(&psalm(), &[], &o), None);
    }

    #[test]
    fn verse_numbers_above_nine_are_superscript_digits() {
        assert_eq!(superscript(119), "¹¹⁹");
    }
}
