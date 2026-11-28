//! The index: one line per policy card, so a question is answered without reading 4,528 files.
//!
//! Line, tab separated:
//!   file  vol  date  title  first printed page  first library page  last printed page  last library page  words  book  cite  kind  issue_no  revised  status  note
//! The words are the card's title, series, one_line, applies_to, definitions, rules, procedures,
//! products and penalties, stemmed and lower-case, stop words out, each tagged with the field it
//! came from (T title, O one_line, A applies_to, D definitions, R rules and procedures) so the
//! ranking can weigh a title above a body line. Nothing is quoted here: the quote is read from
//! the card when it is printed.
//!
//! Fields 10 and 11 are the BOOK the card is in (the library's own name) and its short citation
//! ("Vol 0", "OEC Vol 1"), so two different books' "Vol 1" can never be read as one.
//!
//! Fields 12 to 14 are the issue's own identity — kind, issue number, revision — the three the
//! first version of this line did not carry and could not group on. Together with the
//! date and title they are what `group.rs` compares, exactly, before it shows two cards as one
//! issue. A line written before this (9 or 11 fields) still reads, but its identity is NOT KNOWN,
//! so it is never grouped with anything: shown separately, no guessing.
//!
//! Field 15 is the card's quote status: "ok", "quote not found" or "unreadable". NOTHING IS EVER
//! DROPPED (no reference is eliminated). A card whose quote the gate
//! could not find still has its line in the index, marked, with the failing line in field 16.
//! Field 16 is that note: the quote that failed, or why the card could not be read.

use crate::card::{self, Card};
use crate::fails;
use crate::gate;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A card's standing with the quote gate. The card is in the index whatever this says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// every quoted line was found in its book
    Ok,
    /// a quoted line was not found: the card is kept, and said to be unverified
    QuoteNotFound,
    /// the card file could not be read: the file is kept in the index, with the cause
    Unreadable,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::QuoteNotFound => "quote not found",
            Status::Unreadable => "unreadable",
        }
    }

    fn from_str(s: &str) -> Status {
        match s {
            "quote not found" => Status::QuoteNotFound,
            "unreadable" => Status::Unreadable,
            _ => Status::Ok,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub file: String,
    pub vol: i64,
    pub date: String,
    pub title: String,
    pub pp0: i64,
    pub lp0: i64,
    pub pp1: i64,
    pub lp1: i64,
    pub words: Vec<(char, String)>,
    pub book: String,
    pub cite: String,
    /// the issue's kind ("HCO PL", "HCOB"...), as the card gives it
    pub kind: String,
    /// the issue number (I, II, III...), as the card gives it; "" when the card gives none
    pub issue_no: String,
    /// the card's `revised` line ("REVISED 17 JUNE 1985"); "" when it has none
    pub revised: String,
    /// false for an older index line whose identity was not recorded, so it is never
    /// grouped with anything (shown separately, no guessing)
    pub identity_known: bool,
    pub status: Status,
    /// the quote that failed, or why the file could not be read
    pub note: String,
}

impl Entry {
    pub fn from_card(c: &Card) -> Entry {
        Entry::from_card_status(c, Status::Ok, "")
    }

    pub fn from_card_status(c: &Card, status: Status, note: &str) -> Entry {
        Entry {
            file: c.file.clone(),
            vol: c.issue.vol,
            date: c.issue.date.clone(),
            title: c.issue.title.clone(),
            pp0: c.issue.first_page(),
            lp0: c.issue.library_pages.first().copied().unwrap_or(0),
            pp1: c.issue.last_page(),
            lp1: c.issue.library_pages.last().copied().unwrap_or(0),
            words: c.tagged_words(),
            book: c.issue.book.clone(),
            cite: c.issue.cite.clone(),
            kind: c.issue.kind.clone(),
            issue_no: c.issue.issue_no.clone().unwrap_or_default(),
            revised: c.issue.revised.clone().unwrap_or_default(),
            identity_known: true,
            status,
            note: note.to_string(),
        }
    }

    /// A card file that could not be read still gets its line: the file is kept and said.
    pub fn unreadable(file: &str, folder: &str, cause: &str) -> Entry {
        let (book, cite) = match crate::books::for_folder(folder) {
            Some(b) => (b.name.to_string(), b.cite.to_string()),
            None => (String::new(), String::new()),
        };
        Entry {
            file: file.to_string(),
            vol: 0,
            date: String::new(),
            title: String::new(),
            pp0: 0,
            lp0: 0,
            pp1: 0,
            lp1: 0,
            words: Vec::new(),
            book,
            cite,
            kind: String::new(),
            issue_no: String::new(),
            revised: String::new(),
            identity_known: false,
            status: Status::Unreadable,
            note: cause.to_string(),
        }
    }

    fn cite_of(&self) -> String {
        if self.cite.is_empty() {
            format!("Vol {}", self.vol)
        } else {
            self.cite.clone()
        }
    }

    pub fn issue_line(&self) -> String {
        let mut s = String::new();
        if !self.kind.is_empty() {
            s.push_str(&self.kind);
            s.push(' ');
        }
        s.push_str(&self.date);
        if !self.issue_no.is_empty() {
            s.push(' ');
            s.push_str(&self.issue_no);
        }
        if !self.revised.is_empty() {
            // a revised line the card already brackets — "(Revised 30 March 1974)" — is printed
            // as it reads, never "((Revised 30 March 1974))"
            let r = self.revised.trim();
            if r.starts_with('(') && r.ends_with(')') {
                s.push(' ');
                s.push_str(r);
            } else {
                s.push_str(&format!(" ({})", r));
            }
        }
        if s.trim().is_empty() {
            // an unreadable card: its file is what names it
            return format!("(card unreadable: {}) \u{2014} {}", self.note, self.file);
        }
        s.push_str(&format!(" \u{2014} {} \u{2014} {}", self.title, self.cite_of()));
        if self.pp0 > 0 {
            s.push_str(&format!(" p. {}", self.pp0));
            if self.pp1 != self.pp0 {
                s.push_str(&format!("\u{2013}{}", self.pp1));
            }
        }
        s
    }

    /// The key every copy of THIS printing shares, and nothing else shares: kind, date (revision
    /// letters included), issue number, revision and title, all five. A line whose identity was
    /// not recorded is its own key, so it is never grouped.
    pub fn issue_key(&self) -> String {
        if !self.identity_known {
            return format!("file:{}", self.file);
        }
        crate::group::Identity::new(
            &self.kind,
            &self.date,
            Some(self.issue_no.as_str()),
            Some(self.revised.as_str()),
            &self.title,
        )
        .key()
    }

    /// The view that lists an issue's printings in order (latest revision first). Never merges.
    pub fn family_key(&self) -> String {
        if !self.identity_known {
            return format!("file:{}", self.file);
        }
        crate::group::Identity::new(
            &self.kind,
            &self.date,
            Some(self.issue_no.as_str()),
            Some(self.revised.as_str()),
            &self.title,
        )
        .family()
    }

    /// How late this printing is; only compared inside one family.
    pub fn rank(&self) -> (i64, u32) {
        if !self.identity_known {
            return (0, 0);
        }
        crate::group::Identity::new(
            &self.kind,
            &self.date,
            Some(self.issue_no.as_str()),
            Some(self.revised.as_str()),
            &self.title,
        )
        .rank()
    }

    pub fn status_is_ok(&self) -> bool {
        self.status == Status::Ok
    }

    /// The gate's mark on this card, in words, "" when every quote was found.
    pub fn mark(&self) -> String {
        match self.status {
            Status::Ok => String::new(),
            Status::QuoteNotFound => format!("quote not found: \"{}\"", self.note),
            Status::Unreadable => format!("unreadable: {}", self.note),
        }
    }

    fn line(&self) -> String {
        let words: Vec<String> = self
            .words
            .iter()
            .map(|(t, w)| format!("{}:{}", t, w))
            .collect();
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            self.file,
            self.vol,
            clean(&self.date),
            clean(&self.title),
            self.pp0,
            self.lp0,
            self.pp1,
            self.lp1,
            words.join(" "),
            clean(&self.book),
            clean(&self.cite),
            clean(&self.kind),
            clean(&self.issue_no),
            clean(&self.revised),
            self.status.as_str(),
            clean(&self.note)
        )
    }

    pub fn parse(line: &str) -> Option<Entry> {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 9 && f.len() != 11 && f.len() != 16 {
            return None;
        }
        let mut words: Vec<(char, String)> = Vec::new();
        // a card with no words (an unreadable one) has an empty field here, not a missing one
        for w in f[8].split(' ').filter(|w| !w.is_empty()) {
            // the word is written "T:word": the field tag, a colon, then the stemmed word
            let (t, rest) = w.split_once(':')?;
            let tag = t.chars().next()?;
            if rest.is_empty() {
                continue;
            }
            words.push((tag, rest.to_string()));
        }
        let vol: i64 = f[1].parse().ok()?;
        let (book, cite) = if f.len() >= 11 {
            (f[9].to_string(), f[10].to_string())
        } else {
            (
                crate::books::MANAGEMENT.to_string(),
                format!("Vol {}", vol),
            )
        };
        let (kind, issue_no, revised, status, note, identity_known) = if f.len() == 16 {
            let status = Status::from_str(f[14]);
            // an unreadable card was never parsed, so it has no identity to be exact about
            let known = status != Status::Unreadable;
            (
                f[11].to_string(),
                f[12].to_string(),
                f[13].to_string(),
                status,
                f[15].to_string(),
                known,
            )
        } else {
            (String::new(), String::new(), String::new(), Status::Ok, String::new(), false)
        };
        Some(Entry {
            file: f[0].to_string(),
            vol,
            date: f[2].to_string(),
            title: f[3].to_string(),
            pp0: f[4].parse().ok()?,
            lp0: f[5].parse().ok()?,
            pp1: f[6].parse().ok()?,
            lp1: f[7].parse().ok()?,
            words,
            book,
            cite,
            kind,
            issue_no,
            revised,
            identity_known,
            status,
            note,
        })
    }
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c })
        .collect()
}

pub fn index_path() -> PathBuf {
    for key in ["POLICY_INDEX", "POLICY_ENGINE_INDEX"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    // relative to the working directory: the checkout carries its own index
    PathBuf::from("index.tsv")
}

/// What one index run did, card by card.
#[derive(Debug, Clone)]
pub struct IndexRun {
    pub text: String,
    pub kept: usize,
    pub total: usize,
    pub gate: gate::GateStats,
    pub left_out: Vec<gate::LeftOut>,
    pub books: usize,
}

/// The folder a card is in is the book it is from.
fn folder_of(dir: &Path, rel: &str) -> String {
    if rel.contains('/') {
        rel.split('/').next().unwrap_or("").to_string()
    } else {
        dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string()
    }
}

/// Build the whole index text from the cards folder, every card quoted-checked against its book
/// first. NOTHING IS DROPPED: a card whose quote is not found keeps its line, marked "quote not
/// found"; a card file that cannot be read keeps its line, marked "unreadable"; a book that cannot
/// be read keeps its cards ungated (`gate.not_gated`). Every card in the folder has one line.
pub fn build_gated(dir: &Path, db_path: &Path) -> (String, usize, usize, gate::GateStats, Vec<gate::LeftOut>) {
    build_gated_within(dir, db_path, Duration::from_secs(60))
}

pub fn build_gated_within(
    dir: &Path,
    db_path: &Path,
    deadline: Duration,
) -> (String, usize, usize, gate::GateStats, Vec<gate::LeftOut>) {
    let mut stats = gate::GateStats::default();
    let mut left_out: Vec<gate::LeftOut> = Vec::new();

    // the cards, sorted by file, grouped by the book their folder belongs to
    let files = card::card_files(dir);
    let total = files.len();
    stats.cards_total = total;
    let mut by_book: Vec<(String, Vec<Card>)> = Vec::new();
    let mut unmapped: Vec<String> = Vec::new();
    let mut loose: Vec<Card> = Vec::new();
    let mut unreadable: Vec<Entry> = Vec::new();

    for path in &files {
        let rel = card::rel_name(dir, path);
        let folder = folder_of(dir, &rel);
        let card = match card::load_file_result(dir, path) {
            Ok(c) => c,
            Err(cause) => {
                stats.cards_unreadable += 1;
                stats.unreadable.push((rel.clone(), cause.clone()));
                unreadable.push(Entry::unreadable(&rel, &folder, &cause));
                continue;
            }
        };
        match crate::books::for_folder(&folder) {
            Some(b) => {
                let name = b.name.to_string();
                match by_book.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, v)) => v.push(card),
                    None => by_book.push((name, vec![card])),
                }
            }
            None => {
                if !unmapped.iter().any(|f| *f == folder) {
                    unmapped.push(folder.clone());
                }
                loose.push(card);
            }
        }
    }
    stats.unmapped = unmapped;

    let mut entries: Vec<Entry> = Vec::with_capacity(total);
    for (book, cards) in by_book {
        match gate::BookGate::load_within(db_path, &book, deadline) {
            Ok(g) => {
                stats.books_gated += 1;
                for checked in gate::gate_cards(&g, cards, &mut stats) {
                    match checked.not_found {
                        Some(l) => {
                            left_out.push(l.clone());
                            entries.push(Entry::from_card_status(
                                &checked.card,
                                Status::QuoteNotFound,
                                &l.line,
                            ));
                        }
                        None => entries.push(Entry::from_card_status(&checked.card, Status::Ok, "")),
                    }
                }
            }
            Err(cause) => {
                // the library is down: never an empty index for it, and never a false gate
                stats.not_gated.push(format!("{}: {}", book, cause));
                for c in cards {
                    stats.cards_kept += 1;
                    entries.push(Entry::from_card_status(&c, Status::Ok, ""));
                }
            }
        }
    }
    // cards whose folder is not in the table, and any card sitting directly in the cards folder:
    // kept, not gated, and said
    for c in loose {
        stats.cards_kept += 1;
        entries.push(Entry::from_card_status(&c, Status::Ok, ""));
    }
    entries.extend(unreadable);

    entries.sort_by(|a, b| a.file.cmp(&b.file));
    let mut out = String::with_capacity(entries.len() * 900);
    for e in &entries {
        out.push_str(&e.line());
    }
    let kept = entries.len();
    (out, kept, total, stats, left_out)
}

/// Build the whole index text from the cards folder. NO card file is skipped: an unreadable one
/// keeps its line, marked. No quote gate here: this is the in-memory path a question falls back
/// to when the index is stale, and it must answer even when the library cannot be read.
pub fn build(dir: &Path) -> (String, usize, usize) {
    let files = card::card_files(dir);
    let total = files.len();
    let mut entries: Vec<Entry> = Vec::with_capacity(total);
    for path in files {
        let rel = card::rel_name(dir, &path);
        match card::load_file_result(dir, &path) {
            Ok(c) => entries.push(Entry::from_card(&c)),
            Err(cause) => entries.push(Entry::unreadable(&rel, &folder_of(dir, &rel), &cause)),
        }
    }
    entries.sort_by(|a, b| a.file.cmp(&b.file));
    let mut out = String::with_capacity(entries.len() * 900);
    for e in &entries {
        out.push_str(&e.line());
    }
    let kept = entries.len();
    (out, kept, total)
}

pub fn write_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        if !d.as_os_str().is_empty() {
            fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
        }
    }
    fs::write(path, text).map_err(|e| format!("{}: {}", path.display(), e))
}

pub fn read_file(path: &Path) -> Result<Vec<Entry>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut out: Vec<Entry> = Vec::with_capacity(4800);
    let mut bad = 0usize;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match Entry::parse(line) {
            Some(e) => out.push(e),
            None => bad += 1,
        }
    }
    if bad > 0 {
        fails::note("index-line", &format!("{} lines of the index could not be read", bad));
    }
    Ok(out)
}

/// Checked on every index run: cards in = cards reachable from the index.
/// Every card file on disk must have a line, and every line must name a card file on disk.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    /// card files on disk that have an index line (compared with the file count by the caller)
    pub reachable: usize,
    /// index lines whose file is on disk
    pub named_on_disk: usize,
    pub files_without_a_line: Vec<String>,
    pub lines_naming_no_file: Vec<String>,
}

pub fn reach(dir: &Path, entries: &[Entry]) -> Reach {
    let files: Vec<String> = card::card_files(dir)
        .iter()
        .map(|p| card::rel_name(dir, p))
        .collect();
    let mut r = Reach::default();
    for f in &files {
        if entries.iter().any(|e| e.file == *f) {
            r.reachable += 1;
        } else {
            r.files_without_a_line.push(f.clone());
        }
    }
    for e in entries {
        if dir.join(&e.file).is_file() {
            r.named_on_disk += 1;
        } else {
            r.lines_naming_no_file.push(e.file.clone());
        }
    }
    r
}

/// The index is used only when it was written after the newest card.
fn is_fresh(index: &Path, dir: &Path) -> bool {
    let index_time = match fs::metadata(index).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(_) => return false,
    };
    for p in card::card_files(dir) {
        if let Ok(t) = fs::metadata(&p).and_then(|m| m.modified()) {
            if t > index_time {
                return false;
            }
        }
    }
    true
}

/// What every command works from: the cards folder, and its index.
pub struct Engine {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    /// the same entries as a word index, built on the first question and reused after: 4,528
    /// entries are not walked word by word for every question (the reach proof asks 4,528)
    ranker: std::sync::OnceLock<crate::search::Ranker>,
}

impl Engine {
    pub fn new(dir: PathBuf, entries: Vec<Entry>) -> Engine {
        Engine {
            dir,
            entries,
            ranker: std::sync::OnceLock::new(),
        }
    }

    /// The entries scored against a question, the best first (search.rs scores it one way only).
    pub fn rank(&self, question: &str) -> Vec<(f64, usize)> {
        self.ranker
            .get_or_init(|| crate::search::Ranker::new(&self.entries))
            .rank(question)
    }
}

impl Engine {
    /// The index file if it reads AND is newer than every card; otherwise the cards themselves,
    /// built once into memory. A card written after the index is never hidden by a stale index.
    pub fn open() -> Result<Engine, String> {
        let dir = card::cards_dir();
        if !dir.is_dir() {
            return Err(format!("the cards folder is not there: {}", dir.display()));
        }
        let path = index_path();
        let fresh = is_fresh(&path, &dir);
        let read = if fresh { read_file(&path) } else { Err("the index is older than a card".to_string()) };
        match read {
            // an old index carries no identity, so nothing could be grouped
            // exactly: read the cards instead of answering from it (never a silent wrong grouping)
            Ok(entries) if !entries.is_empty() && !entries.iter().all(|e| !e.identity_known) => {
                Ok(Engine::new(dir, entries))
            }
            Ok(entries) if !entries.is_empty() => {
                fails::note(
                    "index",
                    "the index carries no issue identity: read the cards; run `policy-engine index` to write the new one",
                );
                let (text, kept, total) = build(&dir);
                if kept == 0 {
                    return Err(format!("no card could be read from {} ({} files)", dir.display(), total));
                }
                let entries: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
                Ok(Engine::new(dir, entries))
            }
            _ => {
                let (text, kept, total) = build(&dir);
                if kept == 0 {
                    return Err(format!(
                        "no card could be read from {} ({} files)",
                        dir.display(),
                        total
                    ));
                }
                let entries: Vec<Entry> = text
                    .lines()
                    .filter_map(Entry::parse)
                    .collect();
                Ok(Engine::new(dir, entries))
            }
        }
    }

    pub fn card(&self, file: &str) -> Option<Card> {
        card::load_by_file(&self.dir, file)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The copy of an issue to show: the Management Series one (the newer edition, with the R
    /// revisions), else the first in file order. `files` are this issue's card files.
    pub fn preferred(&self, files: &[String]) -> Option<String> {
        files
            .iter()
            .min_by_key(|f| (crate::group::priority(&self.book_of(f)), (*f).clone()))
            .cloned()
    }

    fn book_of(&self, file: &str) -> String {
        self.entries
            .iter()
            .find(|e| e.file == *file)
            .map(|e| e.book.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Card;

    const ONE: &str = r#"{
      "issue": {"kind":"HCO PL","date":"9 FEBRUARY 1974R","issue_no":"I","revised":null,
        "title":"CONFUSION FORMULA AND EXPANDED CONFUSION FORMULA","series":[],
        "vol":0,"printed_pages":[445,446],"library_pages":[475,476],"refs":[]},
      "one_line":"Find out where you are.",
      "applies_to":["anyone in confusion"],
      "definitions":[],"rules":[{"id":"r1","when":"in confusion","who":"the person","must":"do","text":"FIND OUT WHERE YOU ARE.","page":445}],
      "procedures":[],"products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]
    }"#;

    #[test]
    fn an_entry_round_trips_through_its_line() {
        let c = Card::from_json("vol0/0445-x.json", ONE).expect("parses");
        let e = Entry::from_card(&c);
        let back = Entry::parse(e.line().trim_end_matches('\n')).expect("parses back");
        assert_eq!(back.file, "vol0/0445-x.json");
        assert_eq!(back.pp0, 445);
        assert_eq!(back.lp0, 475);
        assert_eq!(back.words, e.words);
        assert_eq!(back.book, "Management Series");
        assert_eq!(back.cite, "Vol 0");
        // the five identity fields the line carries
        assert_eq!(back.kind, "HCO PL");
        assert_eq!(back.issue_no, "I");
        assert_eq!(back.revised, "");
        assert!(back.identity_known);
        assert_eq!(back.issue_key(), e.issue_key());
        assert_eq!(back.family_key(), e.family_key());
        assert_eq!(back.status, Status::Ok);
        assert!(back.words.iter().any(|(t, w)| *t == 'T' && w == "confusion"));
    }

    #[test]
    fn a_marked_card_round_trips_with_its_status_and_note() {
        let c = Card::from_json("vol0/0445-x.json", ONE).expect("parses");
        let e = Entry::from_card_status(&c, Status::QuoteNotFound, "a line that is not there");
        let back = Entry::parse(e.line().trim_end_matches('\n')).expect("parses back");
        assert_eq!(back.status, Status::QuoteNotFound);
        assert_eq!(back.note, "a line that is not there");
        assert!(back.mark().contains("quote not found"));
    }

    #[test]
    fn an_unreadable_card_still_has_a_line() {
        let e = Entry::unreadable("vol0/0001-untitled.json", "vol0", "the issue has no title");
        let back = Entry::parse(e.line().trim_end_matches('\n')).expect("parses back");
        assert_eq!(back.status, Status::Unreadable);
        assert_eq!(back.file, "vol0/0001-untitled.json");
        assert!(!back.identity_known);
        assert_eq!(back.book, "Management Series");
        assert!(back.issue_line().contains("unreadable"));
    }

    #[test]
    fn a_nine_field_line_from_before_still_reads_but_is_never_grouped() {
        let old = "vol0/0445-x.json\t0\t9 FEBRUARY 1974R\tCONFUSION\t445\t475\t446\t476\tT:confusion";
        let e = Entry::parse(old).expect("the old line reads");
        assert_eq!(e.book, "Management Series");
        assert_eq!(e.cite, "Vol 0");
        assert!(!e.identity_known, "an old line did not record its identity");
        let other = "vol0/0446-y.json\t0\t9 FEBRUARY 1974R\tCONFUSION\t445\t475\t446\t476\tT:confusion";
        let o = Entry::parse(other).expect("reads");
        assert_ne!(e.issue_key(), o.issue_key(), "no identity = never grouped, no guessing");
    }
}
