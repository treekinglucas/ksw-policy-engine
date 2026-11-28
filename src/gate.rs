//! The quote gate: before a card enters the index, every line it quotes is looked for, word for
//! word, in the book it says it came from. A card with a line that is not there is MARKED
//! "quote not found" and written up; it is never dropped (nothing is deleted, every reference is
//! kept), so the index still answers from every card and a reader can see which cards need
//! correcting.
//!
//! Why a gate at all: KSW 1, point Nine — "Closing the door on any possibility of incorrect
//! technology." A card is our note about an issue; if the note's quoted line is not on the page,
//! the note is not the issue and must not be cited as one.
//!
//! What is compared, and how:
//!   - whitespace is collapsed;
//!   - the text layer's hyphen-space joins are joined back ("as- signed" -> "assigned"),
//!   because the OEC's text layer breaks words at the line end;
//!   - straight and curly quote marks are removed on both sides;
//!   - en and em dashes read as a hyphen.
//! Nothing else is changed: case and every letter are compared as they are.
//!
//! The comparison is against the book the card's folder belongs to (books.rs), never against a
//! card and never against a report. A book that cannot be read is said, and its cards are KEPT
//! ungated: a library that is down must not empty the index.

use crate::card::Card;
use crate::db;
use crate::fails;
use crate::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One card the gate MARKED "quote not found", with the line that failed. The card stays in the
/// index; this is the correction list, not a list of dropped cards.
#[derive(Debug, Clone)]
pub struct LeftOut {
    pub file: String,
    pub label: String,
    pub page: Option<i64>,
    pub line: String,
}

/// What the gate did, for the index command's line and for QUOTE-NOT-FOUND.md.
#[derive(Debug, Clone, Default)]
pub struct GateStats {
    pub books_gated: usize,
    pub cards_gated: usize,
    /// every card file the run saw, read or unreadable
    pub cards_total: usize,
    /// every card that came to the gate, kept whether or not a quote was found
    pub cards_kept: usize,
    /// cards with a quoted line the book does not hold: KEPT in the index, marked
    pub cards_quote_not_found: usize,
    pub quotes_checked: usize,
    /// quotes found in the book but not on the page the card gives (kept, and counted)
    pub quotes_off_page: usize,
    /// books the gate could not read; their cards are kept and said
    pub not_gated: Vec<String>,
    /// folders with no entry in books.rs; their cards are kept and said
    pub unmapped: Vec<String>,
    /// card files that could not be read at all: KEPT in the index, marked (index.rs)
    pub cards_unreadable: usize,
    pub unreadable: Vec<(String, String)>,
}

/// One book's text, normalised once, ready to be searched.
/// One library page: its text as it reads, and the same text with the letter spacing joined and
/// with every space gone, so a page check costs no rebuild per quote.
struct Page {
    n: i64,
    base: String,
    despaced: String,
    nospace: String,
}

pub struct BookGate {
    pub book: String,
    pages: Vec<Page>,
    full: String,
    words: HashSet<String>,
    /// the pages each long word (8+ letters) is on: a quote is looked for on a handful of pages,
    /// never over the whole book, unless a long word of it is nowhere in the book at all.
    long_words: std::collections::HashMap<String, Vec<i64>>,
    /// the book with the text layer's letter spacing joined ("WE A R  THE  HA T" -> "WEAR THE HAT")
    despaced: String,
    /// the book with every space removed: the last resort for text that is letter-spaced with no
    /// word gaps left ("G O N E P A S T A W O R D" -> "GONEPASTAWORD")
    nospace: String,
}

impl BookGate {
    /// Read the whole book, read-only, and hold it normalised. One sqlite3 child, one select.
    pub fn load(db_path: &Path, book: &str) -> Result<BookGate, String> {
        BookGate::load_within(db_path, book, Duration::from_secs(60))
    }

    pub fn load_within(db_path: &Path, book: &str, timeout: Duration) -> Result<BookGate, String> {
        let book_sql = book.replace('\'', "''");
        let sql = format!(
            "select page, content from lib where book='{}' order by page;",
            book_sql
        );
        let raw = db::query_json(db_path, &sql, timeout)?;
        let j = json::parse(&raw)?;
        let rows = j.as_arr().ok_or("the library did not answer with rows")?;
        let mut pages: Vec<Page> = Vec::with_capacity(rows.len());
        for r in rows {
            let p = r.get("page").and_then(|v| v.as_i64());
            let c = r.get("content").and_then(|v| v.as_str());
            if let (Some(p), Some(c)) = (p, c) {
                let base = normalise(strip_page_number(c));
                pages.push(Page {
                    n: p,
                    despaced: despace(&base),
                    nospace: nospace(&base),
                    base,
                });
            }
        }
        if pages.is_empty() {
            return Err(format!("the library holds no page of {}", book));
        }
        pages.sort_by_key(|p| p.n);
        // the pages joined with ONE space: a quote that runs over a page break must still read as
        // one line, and the printed page number at each page's head is not part of the issue.
        let mut full = String::with_capacity(pages.iter().map(|p| p.base.len() + 1).sum());
        for p in &pages {
            if !full.is_empty() {
                full.push(' ');
            }
            full.push_str(&p.base);
        }
        let despaced = despace(&full);
        let nospace: String = full.chars().filter(|c| !c.is_whitespace()).collect();
        let mut words: HashSet<String> = HashSet::with_capacity(full.len() / 8);
        let mut long_words: std::collections::HashMap<String, Vec<i64>> =
            std::collections::HashMap::new();
        for p in &pages {
            let mut seen_here: HashSet<&str> = HashSet::new();
            for w in p.base.split(|ch: char| !ch.is_alphanumeric()) {
                let n = w.chars().count();
                if n < 4 {
                    continue;
                }
                if n >= 8 && seen_here.insert(w) {
                    long_words.entry(w.to_string()).or_default().push(p.n);
                }
            }
        }
        for w in full.split(|ch: char| !ch.is_alphanumeric()) {
            if w.chars().count() >= 4 {
                words.insert(w.to_string());
            }
        }
        Ok(BookGate {
            book: book.to_string(),
            pages,
            full,
            words,
            long_words,
            despaced,
            nospace,
        })
    }

    fn page_at(&self, page: i64) -> Option<&Page> {
        // the pages are sorted; a binary search keeps a long book cheap
        self.pages
            .binary_search_by_key(&page, |p| p.n)
            .ok()
            .map(|i| &self.pages[i])
    }

    fn page_text(&self, page: i64) -> Option<&str> {
        self.page_at(page).map(|p| p.base.as_str())
    }

    /// Found on the page the card gives, or the one after it (a quote may run over a page foot),
    /// in the page's text as it reads, its letter spacing joined, or with every space gone.
    fn on_its_page(&self, quote: &str, page: i64) -> bool {
        let nq = nospace(quote);
        let spaced_ok = nq.chars().count() >= 12;
        for n in [page, page + 1] {
            if let Some(p) = self.page_at(n) {
                if p.base.contains(quote) || p.despaced.contains(quote) {
                    return true;
                }
                if spaced_ok && p.nospace.contains(&nq) {
                    return true;
                }
            }
        }
        false
    }

    /// Found anywhere in the book. A word of the quote that appears nowhere short-circuits it:
    /// the quote cannot be in the book, and no 5 MB scan is spent to prove it. Otherwise the
    /// quote is looked for on the pages its longest word is on (and the page before and after,
    /// because a quote may run over a page break), not over the whole book.
    fn anywhere(&self, quote: &str) -> bool {
        // 1. the book as it reads
        let mut longest: Option<&str> = None;
        let mut words_missing = false;
        for w in quote.split(|ch: char| !ch.is_alphanumeric()) {
            let n = w.chars().count();
            if n >= 4 && !self.words.contains(w) {
                words_missing = true;
                break;
            }
            if n >= 8 && longest.map(|l| n > l.chars().count()).unwrap_or(true) {
                longest = Some(w);
            }
        }
        if !words_missing {
            match longest.and_then(|w| self.long_words.get(w)) {
                Some(pages) => {
                    for p in pages {
                        for q in [*p - 1, *p] {
                            let mut joined = String::new();
                            if let Some(t) = self.page_text(q) {
                                joined.push_str(t);
                                joined.push(' ');
                                if let Some(n) = self.page_text(q + 1) {
                                    joined.push_str(n);
                                }
                                if joined.contains(quote) {
                                    return true;
                                }
                            }
                        }
                    }
                    if self.full.contains(quote) {
                        return true;
                    }
                }
                None => {
                    if self.full.contains(quote) {
                        return true;
                    }
                }
            }
        }
        // 2. the book with the text layer's letter spacing joined
        if self.despaced.contains(quote) {
            return true;
        }
        // 3. the book with every space gone: the only way to check text whose letters are spaced
        //    with no word gap left. Every letter must still be in the same order.
        // a short fragment is not much of a check; 12 letters in one order is
        let nq = nospace(quote);
        nq.chars().count() >= 12 && self.nospace.contains(&nq)
    }

    /// One card: Ok(off_page quotes) when every quoted line is in the book; Err when one is not.
    fn check(&self, c: &Card) -> Result<usize, LeftOut> {
        let mut off_page = 0usize;
        // a card's page numbers are the PRINTED pages; the library's own numbering may be shifted
        // (the Management Series runs 30 pages behind). The card carries both firsts.
        let offset = match (c.issue.library_pages.first(), c.issue.printed_pages.first()) {
            (Some(lp), Some(pp)) if *pp > 0 && *lp > 0 => lp - pp,
            _ => 0,
        };
        for (label, text, page) in quote_fields(c) {
            if text.trim().is_empty() {
                continue;
            }
            let q = normalise(&text);
            if q.is_empty() {
                continue;
            }
            if let Some(p) = page {
                // the card's page is read BOTH ways: shifted by the card's own first
                // printed/library pair, and as a library page already. OEC cards are found with
                // both conventions in the same folder, so neither can be assumed.
                if self.on_its_page(&q, p + offset) || (offset != 0 && self.on_its_page(&q, p)) {
                    continue;
                }
            }
            if self.anywhere(&q) {
                if page.is_some() {
                    off_page += 1;
                }
                continue;
            }
            return Err(LeftOut {
                file: c.file.clone(),
                label: label.to_string(),
                page,
                line: shorten(&q),
            });
        }
        Ok(off_page)
    }
}

/// Every line in a card that claims to be the issue's own words, with its page.
pub fn quote_fields(c: &Card) -> Vec<(&'static str, String, Option<i64>)> {
    let mut out: Vec<(&'static str, String, Option<i64>)> = Vec::new();
    for d in &c.definitions {
        // the TERM is the card writer's own label ("stable items / flow items"), not a quote of
        // the issue: the design's gate is on the rule, the step and the definition TEXT.
        out.push(("definitions.text", d.text.clone(), page_of(d.page)));
    }
    for r in &c.rules {
        out.push(("rules.text", r.text.clone(), page_of(r.page)));
    }
    for p in &c.procedures {
        for s in &p.steps {
            out.push(("procedure step.text", s.text.clone(), page_of(s.page)));
        }
    }
    for p in &c.penalties {
        out.push(("penalties_or_ethics.text", p.text.clone(), page_of(p.page)));
    }
    for p in &c.products {
        out.push(("products_and_stats.product", p.product.clone(), page_of(p.page)));
        if let Some(st) = &p.stat {
            if !st.trim().is_empty() {
                out.push(("products_and_stats.stat", st.clone(), page_of(p.page)));
            }
        }
    }
    out
}

/// The text layer prints each page's number at the head of the page. It is a page marker, not a
/// line of the issue: stripped, so a quote that runs over a page break is not cut by "102".
fn strip_page_number(content: &str) -> &str {
    let body = content.strip_prefix('\u{feff}').unwrap_or(content);
    match body.split_once('\n') {
        Some((first, rest)) if !first.trim().is_empty() && first.trim().chars().all(|c| c.is_ascii_digit()) => rest,
        _ => body,
    }
}

/// The book with the text layer's letter spacing joined. A word gap in that text is two or more
/// spaces; letters inside a word sit one space apart. So a run of one-character tokens, and a
/// two-letter token immediately before such a run, is one word: "WE A R  THE  HA T" is
/// "WEAR THE HAT". Ordinary text has no such runs and comes through unchanged.
fn despace(s: &str) -> String {
    // every token with the number of spaces that came before it
    let mut toks: Vec<(String, usize)> = Vec::new();
    let mut cur = String::new();
    let mut gap = 0usize;
    for ch in s.chars() {
        if ch == ' ' {
            if !cur.is_empty() {
                toks.push((std::mem::take(&mut cur), gap));
                gap = 0;
            }
            gap += 1;
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        toks.push((cur, gap));
    }

    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < toks.len() {
        let mut end = i + 1;
        while end < toks.len() && toks[end].1 == 1 {
            end += 1;
        }
        let chunk = &toks[i..end];
        let singles = chunk.iter().filter(|(t, _)| t.chars().count() == 1).count();
        if i > 0 && !out.is_empty() {
            out.push(' ');
        }
        if singles >= 2 {
            let mut j = 0;
            while j < chunk.len() {
                let n = chunk[j].0.chars().count();
                let next_single = j + 1 < chunk.len() && chunk[j + 1].0.chars().count() == 1;
                if n == 1 || (n == 2 && next_single) {
                    out.push_str(&chunk[j].0);
                    j += 1;
                    while j < chunk.len() && chunk[j].0.chars().count() == 1 {
                        out.push_str(&chunk[j].0);
                        j += 1;
                    }
                } else {
                    out.push_str(&chunk[j].0);
                    j += 1;
                }
                if j < chunk.len() {
                    out.push(' ');
                }
            }
        } else {
            for (n, t) in chunk.iter().enumerate() {
                if n > 0 {
                    out.push(' ');
                }
                out.push_str(&t.0);
            }
        }
        i = end;
    }
    out
}

/// Every space gone: for text whose letters are spaced with no word gap left at all.
fn nospace(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn page_of(p: i64) -> Option<i64> {
    if p > 0 {
        Some(p)
    } else {
        None
    }
}

fn shorten(s: &str) -> String {
    let mut out: String = s.chars().take(160).collect();
    if s.chars().count() > 160 {
        out.push('\u{2026}');
    }
    out
}

/// The comparison form of a passage. The same function for the card and for the page.
///
/// A hyphen is dropped and the space after it with it, on both sides: the text layer breaks words
/// at the line end ("as- signed", "half-\nminded") and a card writes them joined ("assigned",
/// "half-minded"), so both must reduce to the same letters ("assigned", "halfminded"). The same
/// rule makes "NON-EXISTENCE" and "NONEXISTENCE" one form; a hyphen is never the datum a quote
/// gate is there to catch.
pub fn normalise(s: &str) -> String {
    let mut stage = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}' | '\u{00ab}' | '\u{00bb}' => {}
            '\u{2013}' | '\u{2014}' | '-' => {
                while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
                    chars.next();
                }
            }
            _ => stage.push(ch),
        }
    }
    let mut out = String::with_capacity(stage.len());
    let mut space = false;
    for ch in stage.chars() {
        if ch.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(ch);
            space = false;
        }
    }
    while out.ends_with(' ') {
        out.pop();
    }
    out
}

/// One card after the gate: the card, and the line that failed if one did. A card with a failed
/// line is NOT thrown away (no reference is eliminated): it goes into the index marked "quote not
/// found", with the line beside it.
#[derive(Debug, Clone)]
pub struct Checked {
    pub card: Card,
    pub not_found: Option<LeftOut>,
}

/// Gate every card of one folder group against its book. Every card comes back.
pub fn gate_cards(gate: &BookGate, cards: Vec<Card>, stats: &mut GateStats) -> Vec<Checked> {
    let mut out: Vec<Checked> = Vec::with_capacity(cards.len());
    for c in cards {
        stats.cards_gated += 1;
        stats.quotes_checked += quote_fields(&c).len();
        match gate.check(&c) {
            Ok(off) => {
                stats.quotes_off_page += off;
                out.push(Checked {
                    card: c,
                    not_found: None,
                });
            }
            Err(l) => {
                stats.cards_quote_not_found += 1;
                out.push(Checked {
                    card: c,
                    not_found: Some(l),
                });
            }
        }
    }
    stats.cards_kept += out.len();
    out
}

/// Where QUOTE-NOT-FOUND.md is written: beside the index file, never inside the cards folder (the
/// cards are read, never written). The old name NOT-INDEXED.md is no longer true: every card is in
/// the index.
pub fn not_indexed_path(index_path: &Path) -> PathBuf {
    for key in ["POLICY_NOT_INDEXED", "POLICY_ENGINE_NOT_INDEXED"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    index_path.with_file_name("QUOTE-NOT-FOUND.md")
}

/// The report file. Rewritten whole on every index run, so it always matches the index beside it.
pub fn write_not_indexed(path: &Path, dir: &Path, stats: &GateStats, left: &[LeftOut]) -> Result<(), String> {
    let mut out = String::new();
    out.push_str("# QUOTE NOT FOUND \u{2014} the cards kept in the index and marked\n\n");
    out.push_str(&format!(
        "Run {} by policy-engine index. Cards folder: {}\n\n",
        fails::clock(),
        dir.display()
    ));
    out.push_str(&format!(
        "{} card file(s) in the folder, {} of them with a line in the index ({} through the gate, {} unreadable and kept anyway); {} marked quote not found; {} quoted lines checked, {} found away from their stated page.\n\n",
        stats.cards_total,
        stats.cards_kept + stats.cards_unreadable,
        stats.cards_kept,
        stats.cards_unreadable,
        stats.cards_quote_not_found,
        stats.quotes_checked,
        stats.quotes_off_page
    ));
    out.push_str("No card is dropped: nothing is deleted, every reference is kept, the earlier ones in the archive. A card here has a line it quotes that the book does not hold word for word (KSW 1, point Nine). It stays in the index marked \"quote not found\" and must not be cited as the issue's own words until a reader corrects it.\nThe line below is the one that failed.\n\n");
    if left.is_empty() {
        out.push_str("No card is marked quote not found.\n");
    }
    for l in left {
        out.push_str(&format!(
            "- `{}` \u{2014} {} {}\u{2014} \"{}\"\n",
            l.file,
            l.label,
            match l.page {
                Some(p) => format!("p. {} ", p),
                None => String::new(),
            },
            l.line
        ));
    }
    if !stats.unreadable.is_empty() {
        out.push_str("\n## Unreadable \u{2014} the card file could not be read (kept in the index, marked)\n\n");
        for (f, cause) in &stats.unreadable {
            out.push_str(&format!("- `{}` \u{2014} {}\n", f, cause));
        }
    }
    if !stats.not_gated.is_empty() {
        out.push_str("\n## Not gated: the library could not be read (cards kept)\n\n");
        for b in &stats.not_gated {
            out.push_str(&format!("- {}\n", b));
        }
    }
    if !stats.unmapped.is_empty() {
        out.push_str("\n## Not gated: folders with no book in books.rs (cards kept)\n\n");
        for f in &stats.unmapped {
            out.push_str(&format!("- {}\n", f));
        }
    }
    if let Some(d) = path.parent() {
        if !d.as_os_str().is_empty() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
        }
    }
    std::fs::write(path, out).map_err(|e| format!("{}: {}", path.display(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalising_joins_the_text_layers_broken_words() {
        assert_eq!(normalise("as- signed"), "assigned");
        assert_eq!(normalise("as-\n  signed"), "assigned");
        assert_eq!(normalise("half-\nminded"), normalise("half-minded"));
        assert_eq!(normalise("well  known"), "well known");
        assert_eq!(normalise("\u{201c}Sample rule line one.\u{201d}"), "Sample rule line one.");
        assert_eq!(normalise("NON\u{2013}EXISTENCE"), normalise("NON-EXISTENCE"));
        assert_eq!(normalise("  a\n\tb  "), "a b");
    }

    #[test]
    fn normalising_keeps_case_and_every_letter() {
        assert_ne!(normalise("FIND OUT WHERE YOU ARE."), normalise("find out where you are."));
        assert_eq!(normalise("DATA"), "DATA");
    }

    fn a_book(dir: &Path) -> PathBuf {
        let db = dir.join("library.db");
        let sql = "create table lib(book text, page int, section text, content text);\
                   insert into lib values('B',1,'','1' || char(10) || 'Sample rule line one. The sample is new- ly made.');\
                   insert into lib values('B',2,'','2' || char(10) || 'Sign the sample register.');";
        let st = std::process::Command::new("/usr/bin/sqlite3")
            .arg(&db)
            .arg(sql)
            .status()
            .expect("sqlite3 runs");
        assert!(st.success());
        db
    }

    const CARD: &str = r#"{
      "issue":{"kind":"HCO PL","date":"23 SEPTEMBER 1967","issue_no":null,"revised":null,
        "title":"A FIXTURE ISSUE","series":[],"vol":0,
        "printed_pages":[1,2],"library_pages":[1,2],"refs":[]},
      "one_line":"ours","applies_to":[],
      "definitions":[],"rules":[{"id":"r1","when":"w","who":"p","must":"do","text":"Sample rule line one.","page":1}],
      "procedures":[],"products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]}"#;

    #[test]
    fn a_line_on_its_page_passes_and_a_line_off_it_is_counted() {
        let dir = std::env::temp_dir().join(format!("pe-gate-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = a_book(&dir);
        let g = BookGate::load(&db, "B").expect("the book reads");
        let c = Card::from_json("f/x.json", CARD).expect("parses");
        assert_eq!(g.check(&c).expect("found"), 0);

        // the same line, stated on the wrong page: kept, and counted
        let moved = CARD.replace("\"page\":1", "\"page\":2");
        let c2 = Card::from_json("f/x.json", &moved).expect("parses");
        let g2 = BookGate::load(&db, "B").expect("reads");
        // page 2 and 3 are searched; "Sample rule line one." is not on them
        assert_eq!(g2.check(&c2).expect("found elsewhere"), 1);
    }

    #[test]
    fn an_altered_line_is_marked_and_kept_with_its_line() {
        // No reference is eliminated: the card comes back, marked.
        let dir = std::env::temp_dir().join(format!("pe-gate-alt-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = a_book(&dir);
        let g = BookGate::load(&db, "B").expect("the book reads");
        let altered = CARD.replace("Sample rule line one.", "Sample rule line one at once.");
        let c = Card::from_json("f/x.json", &altered).expect("parses");
        let mut stats = GateStats::default();
        let checked = gate_cards(&g, vec![c], &mut stats);
        assert_eq!(checked.len(), 1, "the card is kept");
        let l = checked[0].not_found.as_ref().expect("marked");
        assert_eq!(l.label, "rules.text");
        assert!(l.line.contains("at once"));
        assert_eq!(stats.cards_quote_not_found, 1);
        assert_eq!(stats.cards_kept, 1);
    }

    #[test]
    fn letter_spaced_text_is_read_as_words() {
        assert_eq!(despace("W E A R  A L O N E"), "WEAR ALONE");
        assert_eq!(despace("ordinary words here"), "ordinary words here");
        assert_eq!(nospace("a b  c"), "abc");
        assert_eq!(strip_page_number("102\nHUBBARD"), "HUBBARD");
        assert_eq!(strip_page_number("no number\nhere"), "no number\nhere");
        assert_eq!(strip_page_number("\u{feff}7\ntext"), "text");
    }

    #[test]
    fn a_quote_is_found_in_letter_spaced_text() {
        let dir = std::env::temp_dir().join(format!("pe-gate-spaced-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = dir.join("library.db");
        // the text layer's letter spacing, with the page number at the head of the page
        let sql = "create table lib(book text, page int, section text, content text);\
                   insert into lib values('B',1,'','1' || char(10) || 'S a m p l e  r u l e  l i n e  o n e .');";
        let st = std::process::Command::new("/usr/bin/sqlite3")
            .arg(&db)
            .arg(sql)
            .status()
            .expect("sqlite3 runs");
        assert!(st.success());
        let g = BookGate::load(&db, "B").expect("the book reads");
        let c = Card::from_json("f/x.json", CARD).expect("parses");
        assert!(g.check(&c).is_ok(), "a plain quote of letter-spaced text is the same line");
    }

    #[test]
    fn a_book_that_cannot_be_read_is_an_err_not_a_panic() {
        let p = std::env::temp_dir().join("pe-gate-no-such.db");
        let _ = std::fs::remove_file(&p);
        assert!(BookGate::load(&p, "B").is_err());
    }

    #[test]
    fn the_report_lists_every_marked_card_and_says_nothing_is_dropped() {
        let dir = std::env::temp_dir().join(format!("pe-gate-md-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut stats = GateStats::default();
        stats.cards_total = 3;
        stats.cards_gated = 2;
        stats.cards_kept = 2;
        stats.cards_quote_not_found = 1;
        stats.unreadable.push(("f/y.json".to_string(), "no title".to_string()));
        stats.cards_unreadable = 1;
        let left = vec![LeftOut {
            file: "f/x.json".to_string(),
            label: "rules.text".to_string(),
            page: Some(7),
            line: "a line that is not there".to_string(),
        }];
        let p = dir.join("QUOTE-NOT-FOUND.md");
        write_not_indexed(&p, &dir, &stats, &left).expect("written");
        let text = std::fs::read_to_string(&p).expect("read");
        assert!(
            text.contains("3 card file(s) in the folder, 3 of them with a line in the index"),
            "{}",
            text
        );
        assert!(text.contains("1 marked quote not found"));
        assert!(text.contains("No card is dropped"));
        assert!(text.contains("f/x.json"));
        assert!(text.contains("a line that is not there"));
        assert!(text.contains("f/y.json"), "an unreadable card is listed too");
    }
}
