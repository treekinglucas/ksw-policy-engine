//! One issue, many cards — but ONLY when it is really the same issue.
//!
//! Two cards are grouped as one issue ONLY when ALL FIVE of these match exactly, after
//! normalising spaces and the text layer's punctuation noise:
//!
//!   1. the issue's kind      (HCO PL, HCOB, LRH ED...)
//!   2. its date              INCLUDING the revision letters ("9 FEBRUARY 1974R" and
//!                            "9 FEBRUARY 1974" are two DIFFERENT issues)
//!   3. its issue number      (I, II, III...; none is its own value, not a wildcard)
//!   4. its revision          (the card's `revised` line: "REVISED 17 JUNE 1985")
//!   5. its title
//!
//! Anything less than exact = shown separately. No guessing. A revised issue is never merged with
//! its original: both stay on disk, both stay in the index, both are reachable by their own file.
//!
//! TWO LABELS FOR ONE THING are joined, and only on the label the text layer split: the KIND
//! ("HCO PL" = "HCO POLICY LETTER", "HCOB" = "HCO BULLETIN") and the ISSUE NUMBER ("Issue I" = "I",
//! "11" = the Roman II the text layer misread). The field itself is never guessed: I, II, III stay
//! distinct; R, RA, RB stay distinct; no issue number stays distinct from an issue number. Every key
//! this joins is written to joined-keys.txt for a person to read (no join is hidden).
//!
//! `family_key` is a VIEW ONLY, used to LIST the printings of one issue in order: the latest
//! revision first, then any printing whose own revised date and revision letters are the same as
//! the one shown (under "same date, also printed"), then every genuinely earlier one (under
//! "earlier issues (archive)"). It merges no card and hides no card, and the program never
//! decides that any issue is cancelled or superseded (that is a person's decision, not the
//! program's).

/// The identity a card claims for itself: the five fields above, as the card gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub kind: String,
    pub date: String,
    pub issue_no: String,
    pub revised: String,
    pub title: String,
}

impl Identity {
    pub fn new(kind: &str, date: &str, issue_no: Option<&str>, revised: Option<&str>, title: &str) -> Identity {
        Identity {
            kind: kind.to_string(),
            date: date.to_string(),
            issue_no: issue_no.unwrap_or("").to_string(),
            revised: revised.unwrap_or("").to_string(),
            title: title.to_string(),
        }
    }

    /// The key every copy of THIS printing shares, and nothing else shares.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            norm(&norm_kind(&self.kind)),
            norm(&self.date),
            norm(&norm_issue_no(&self.issue_no)),
            norm(&self.revised),
            norm(&self.title)
        )
    }

    /// The key of the issue WITHOUT its revision: used only to list the printings of one issue
    /// latest-first. Never used to merge two cards.
    pub fn family(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            norm(&norm_kind(&self.kind)),
            norm(&without_revision(&self.date)),
            norm(&norm_issue_no(&self.issue_no)),
            norm(&self.title)
        )
    }

    /// The family key of this card as its own labels read, with NO joining of the text layer's two
    /// spellings of the same label. Used only to COUNT what the normalising joined (joined-keys.txt);
    /// nothing is ever shown or keyed by it.
    pub fn raw_family(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            norm(&self.kind),
            norm(&without_revision(&self.date)),
            norm(&self.issue_no),
            norm(&self.title)
        )
    }

    /// How late this printing is: (the `revised` date as yyyymmdd, the revision letter's rank).
    /// The original is (0, 0); "1974R" is (0, 1); "REVISED 17 JUNE 1985" is (19850617, 0).
    pub fn rank(&self) -> (i64, u32) {
        (revised_serial(&self.revised), revision_rank(&revision_letters(&self.date)))
    }
}

/// Upper case, every character that is not a letter or a digit dropped. This is the whole of the
/// normalising: it joins the text layer's stray spaces ("EV ALUATION" is EVALUATION) and its
/// punctuation variants ("NON\u{2013}EXISTENCE" is NON-EXISTENCE). Every letter and digit is kept,
/// so a revision letter and an issue number still count.
pub fn norm(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The KIND as one label. The text layer spells one kind two ways; these are joined, and only
/// these: "HCO PL" = "HCO POL" = "HCO POLICY LETTER", and "HCOB" = "HCO B" = "HCO BULLETIN".
/// Every other kind is left exactly as the card gives it (a kind this table does not name is never
/// guessed at: BTB and BOARD TECHNICAL BULLETIN stay apart until a person says they are one).
pub fn norm_kind(kind: &str) -> String {
    let k = kind.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    match k.as_str() {
        "HCO PL" | "HCO POL" | "HCO POLICY LETTER" => "HCO PL".to_string(),
        "HCOB" | "HCO B" | "HCO BULLETIN" => "HCOB".to_string(),
        _ => k,
    }
}

/// The ISSUE NUMBER as the numeral it is. "Issue I" and "I" are one number; "11" is the Roman II
/// the text layer misread (80 cards), and "Issue 2" is the Roman II written in Arabic. NOTHING
/// ELSE is mapped: I, II, III stay distinct from each other; a card with no issue number keeps
/// none; a number this table does not name is left as it reads.
pub fn norm_issue_no(no: &str) -> String {
    let mut t = no.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
    if let Some(rest) = t.strip_prefix("ISSUE ") {
        t = rest.trim().to_string();
    }
    if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
        let roman = match t.as_str() {
            "1" => "I",
            "2" => "II",
            "3" => "III",
            "4" => "IV",
            "5" => "V",
            "6" => "VI",
            "7" => "VII",
            "8" => "VIII",
            "9" => "IX",
            "10" => "X",
            // the text layer read the Roman II as 11 (and once as "Issue 11")
            "11" => "II",
            "12" => "XII",
            "13" => "XIII",
            _ => "",
        };
        if !roman.is_empty() {
            return roman.to_string();
        }
    }
    t
}

/// The revision letters on the date's year: "9 FEBRUARY 1974R" -> "R", "17 JUNE 1970RB" -> "RB",
/// "23 SEPTEMBER 1967" -> "".
pub fn revision_letters(date: &str) -> String {
    let t = match date.split_whitespace().last() {
        Some(t) => t,
        None => return String::new(),
    };
    if !t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return String::new();
    }
    let letters: String = t.chars().skip_while(|c| c.is_ascii_digit()).collect();
    if !letters.is_empty() && letters.chars().all(|c| c.is_ascii_alphabetic()) {
        letters.to_uppercase()
    } else {
        String::new()
    }
}

/// The date with its revision letters taken off, every other byte as it was.
pub fn without_revision(date: &str) -> String {
    let letters = revision_letters(date);
    if letters.is_empty() {
        return date.to_string();
    }
    let cut = date.len() - letters.len();
    date[..cut].to_string()
}

/// R is the first revision, RA the second, RB the third... An unknown letter ranks as one
/// revision (never as the original).
fn revision_rank(letters: &str) -> u32 {
    let cs: Vec<char> = letters.chars().collect();
    if cs.is_empty() {
        return 0;
    }
    if cs[0] != 'R' {
        return 1;
    }
    match cs.get(1) {
        None => 1,
        Some(c) if c.is_ascii_uppercase() => 2 + (*c as u32 - 'A' as u32),
        Some(_) => 1,
    }
}

/// A month name as a number: the whole word only — the full name, or its usual abbreviation
/// (JAN, FEB, MAR, APR, MAY, JUN, JUL, AUG, SEP, SEPT, OCT, NOV, DEC). A word that merely STARTS
/// with three month letters is not a month: JUNIOR is not JUNE and MARKETING is not MARCH.
pub fn month_of(t: &str) -> Option<i64> {
    const FULL: [(&str, i64); 12] = [
        ("JANUARY", 1),
        ("FEBRUARY", 2),
        ("MARCH", 3),
        ("APRIL", 4),
        ("MAY", 5),
        ("JUNE", 6),
        ("JULY", 7),
        ("AUGUST", 8),
        ("SEPTEMBER", 9),
        ("OCTOBER", 10),
        ("NOVEMBER", 11),
        ("DECEMBER", 12),
    ];
    const ABBR: [(&str, i64); 13] = [
        ("JAN", 1),
        ("FEB", 2),
        ("MAR", 3),
        ("APR", 4),
        ("MAY", 5),
        ("JUN", 6),
        ("JUL", 7),
        ("AUG", 8),
        ("SEP", 9),
        ("SEPT", 9),
        ("OCT", 10),
        ("NOV", 11),
        ("DEC", 12),
    ];
    if let Some((_, m)) = FULL.iter().find(|(n, _)| *n == t) {
        return Some(*m);
    }
    ABBR.iter().find(|(n, _)| *n == t).map(|(_, m)| *m)
}

/// A `revised` line as a number that sorts: the LATEST date it carries, never the first.
/// "REVISED 30 MARCH 1974 RE-REVISED 24 SEPTEMBER 1978" -> 19780924 (the re-revision governs).
/// A single date reads as before: "REVISED 17 JUNE 1985" -> 19850617. Anything that cannot be
/// read is 0 (the original), never a guess.
///
/// The FIRST date of the line is not the governing one: "REVISED 30 MARCH 1974 RE-REVISED 24
/// SEPTEMBER 1978" must read 19780924, so a 1974 revision is never handed as the governing
/// printing while a 1978 re-revision sits in the engine. A date is
/// read only when day and year really sit with the month — "17 DECEMBER 1971R" is not a year and
/// does not become 2011 — so the text layer's noise (REMIMMEO, "as BTB", "(Only change is
/// signature)", "Series No.") is ignored, as is a foreign issue's date after "REISSUED FROM"
/// (that is the source's date, not this issue's).
pub fn revised_serial(revised: &str) -> i64 {
    let t = revised.trim();
    if t.is_empty() {
        return 0;
    }
    let up = t.to_uppercase();
    let cut = ["REISSUED FROM", "RE-ISSUED FROM"]
        .iter()
        .filter_map(|n| up.find(n))
        .min()
        .unwrap_or(up.len());
    let toks: Vec<String> = up[..cut]
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect();
    let mut best = 0i64;
    for i in 0..toks.len() {
        let month = match month_of(&toks[i]) {
            Some(m) => m,
            None => continue,
        };
        let prev = i.checked_sub(1).map(|k| toks[k].as_str());
        let next = toks.get(i + 1).map(|s| s.as_str());
        let after = toks.get(i + 2).map(|s| s.as_str());
        let mut date: Option<i64> = None;
        // DAY MONTH YEAR, as the issues print it: "REVISED 30 MARCH 1974"
        if let (Some(p), Some(n)) = (prev, next) {
            if let (Some(d), Some(y)) = (day_of(p), year_of(n)) {
                date = Some(y * 10000 + month * 100 + d);
            }
        }
        // MONTH DAY, YEAR, as a US-typed line prints it: "Aug 25, 1959"
        if date.is_none() {
            if let (Some(n), Some(a)) = (next, after) {
                if let Some(d) = day_of(n) {
                    if let Some(y) = year_of(a) {
                        date = Some(y * 10000 + month * 100 + d);
                    }
                } else if let Some(y) = year_of(n) {
                    // MONTH YEAR only: no day to read
                    date = Some(y * 10000 + month * 100);
                }
            }
        }
        if let Some(s) = date {
            if s > best {
                best = s;
            }
        }
    }
    best
}

/// A day of the month: a plain number of one or two digits, 1 to 31. Anything else is not a day.
fn day_of(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 2 || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i64 = s.parse().ok()?;
    if (1..=31).contains(&n) {
        Some(n)
    } else {
        None
    }
}

/// A year: four digits 1900-2100, or two digits read the way these issues print them (79 is 1979,
/// 05 is 2005). "1971R" is not a year — the revision letter makes it an issue date, not a number.
fn year_of(s: &str) -> Option<i64> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i64 = s.parse().ok()?;
    match s.len() {
        4 if (1900..=2100).contains(&n) => Some(n),
        2 => Some(if n >= 50 { 1900 + n } else { 2000 + n }),
        _ => None,
    }
}

/// The order the printings of one issue are listed in: the LATEST revision first (by its revised
/// date and revision letters), then the Management Series copy, then the file. Takes two entries.
pub fn printing_order(a: &crate::index::Entry, b: &crate::index::Entry) -> std::cmp::Ordering {
    b.rank()
        .cmp(&a.rank())
        .then(priority(&a.book).cmp(&priority(&b.book)))
        .then(a.file.cmp(&b.file))
}

/// 0 for the Management Series (shown first), 1 for every other book.
pub fn priority(book: &str) -> u8 {
    if crate::books::is_management_book(book) {
        0
    } else {
        1
    }
}

/// Every entry's exact key, once: index i belongs to engine.entries[i].
pub fn keys(entries: &[crate::index::Entry]) -> Vec<String> {
    entries.iter().map(|e| e.issue_key()).collect()
}

/// Every entry's family key (the view that lists revisions), once.
pub fn family_keys(entries: &[crate::index::Entry]) -> Vec<String> {
    entries.iter().map(|e| e.family_key()).collect()
}

/// One key the normalising JOINED: two (or more) families as the cards' own labels read are one
/// family once the kind and the issue number are read as the numerals they are.
#[derive(Debug, Clone)]
pub struct Joined {
    /// the family key after normalising
    pub key: String,
    /// the family keys before normalising that are now one (two or more)
    pub raw_keys: Vec<String>,
    /// every card file of them, so a person can read each one
    pub cards: Vec<String>,
    /// the KIND as the cards give it, every spelling
    pub kinds: Vec<String>,
    /// the ISSUE NUMBER as the cards give it, every spelling
    pub issue_nos: Vec<String>,
}

/// What joining the text layer's two spellings of one label did, counted from the cards:
/// families before (each card's own labels) and after (the labels read as one), and every key
/// that was two or more families before and is one family now. Nothing is merged by this: it is
/// a count of keys, and every newly joined key is written out for a person to read.
pub fn joins(entries: &[crate::index::Entry]) -> (usize, usize, Vec<Joined>) {
    use std::collections::{BTreeMap, BTreeSet};
    #[derive(Default)]
    struct Acc {
        raws: BTreeMap<String, Vec<String>>,
        kinds: BTreeSet<String>,
        nos: BTreeSet<String>,
        cards: Vec<String>,
    }
    let mut by_canon: BTreeMap<String, Acc> = BTreeMap::new();
    for e in entries {
        if !e.identity_known {
            continue;
        }
        let id = Identity::new(&e.kind, &e.date, Some(e.issue_no.as_str()), Some(e.revised.as_str()), &e.title);
        let acc = by_canon.entry(id.family()).or_default();
        acc.raws
            .entry(id.raw_family())
            .or_default()
            .push(e.file.clone());
        acc.kinds.insert(e.kind.trim().to_string());
        acc.nos.insert(e.issue_no.trim().to_string());
        acc.cards.push(e.file.clone());
    }
    let before: usize = by_canon.values().map(|a| a.raws.len()).sum();
    let after = by_canon.len();
    let mut joined: Vec<Joined> = Vec::new();
    for (key, acc) in &by_canon {
        if acc.raws.len() < 2 {
            continue;
        }
        let mut cards = acc.cards.clone();
        cards.sort();
        joined.push(Joined {
            key: key.clone(),
            raw_keys: acc.raws.keys().cloned().collect(),
            cards,
            kinds: acc.kinds.iter().cloned().collect(),
            issue_nos: acc.nos.iter().cloned().collect(),
        });
    }
    (before, after, joined)
}

/// Write joined-keys.txt: every key the normalising joined, with every card under it, for a person
/// to read. The program joins nothing it does not also show.
pub fn write_joins(
    path: &std::path::Path,
    before: usize,
    after: usize,
    joined: &[Joined],
    stamp: &str,
) -> Result<(), String> {
    let mut out = String::new();
    out.push_str("# policy-engine joined-keys \u{2014} the text layer's two spellings of ONE label, read as one\n");
    out.push_str(&format!("# written {} CT by `policy-engine index` (no model, no network, no AI)\n", stamp));
    out.push_str("#\n");
    out.push_str("# THE RULE: certainty before two references are called one:\n");
    out.push_str("# two cards are one issue ONLY when the kind and the issue number are one label once the\n");
    out.push_str("# text layer's spellings are read as the numerals they are: HCO PL = HCO POLICY LETTER,\n");
    out.push_str("# HCOB = HCO BULLETIN, \"Issue I\" = \"I\", \"11\" = the Roman II the text layer misread.\n");
    out.push_str("# I, II, III stay distinct; the original, R, RA stay distinct; no issue number stays\n");
    out.push_str("# distinct from an issue number. A kind this table does not name is left as it reads.\n");
    out.push_str("# NOTHING IS MERGED: every card stays on disk and in the index; this is a list of keys.\n");
    out.push_str("#\n");
    out.push_str(&format!("# families before (each card's own labels): {}\n", before));
    out.push_str(&format!("# families after:                              {}\n", after));
    out.push_str(&format!("# newly joined keys:                          {}\n", joined.len()));
    for j in joined {
        out.push_str(&format!("\n# key: {}\n", j.key));
        if j.kinds.len() > 1 {
            out.push_str(&format!("#   kind:      {}\n", j.kinds.join("  =  ")));
        }
        if j.issue_nos.len() > 1 {
            let shown: Vec<String> = j
                .issue_nos
                .iter()
                .map(|n| if n.is_empty() { "(none)".to_string() } else { format!("\"{}\"", n) })
                .collect();
            out.push_str(&format!("#   issue_no:  {}\n", shown.join("  =  ")));
        }
        out.push_str("#   cards:\n");
        for c in &j.cards {
            out.push_str(&format!("#     {}\n", c));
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

    fn id(date: &str, title: &str) -> Identity {
        Identity::new("HCO PL", date, None, None, title)
    }

    #[test]
    fn a_revised_issue_and_its_original_are_two_different_issues() {
        let original = id("9 FEBRUARY 1974", "CONFUSION FORMULA AND EXPANDED CONFUSION FORMULA");
        let revised = id("9 FEBRUARY 1974R", "CONFUSION FORMULA AND EXPANDED CONFUSION FORMULA");
        assert_ne!(original.key(), revised.key(), "a revision is never merged into its original");
        assert_eq!(original.family(), revised.family(), "but both are listed as one issue's printings");
    }

    #[test]
    fn the_revision_letters_are_read_from_the_date() {
        assert_eq!(revision_letters("9 FEBRUARY 1974R"), "R");
        assert_eq!(revision_letters("17 JUNE 1970RB"), "RB");
        assert_eq!(revision_letters("23 SEPTEMBER 1967"), "");
        assert_eq!(without_revision("9 FEBRUARY 1974R"), "9 FEBRUARY 1974");
        assert_eq!(without_revision("23 SEPTEMBER 1967"), "23 SEPTEMBER 1967");
        assert_eq!(revision_rank("R"), 1);
        assert_eq!(revision_rank("RA"), 2);
        assert_eq!(revision_rank("RB"), 3);
        assert_eq!(revision_rank(""), 0);
    }

    #[test]
    fn the_latest_revision_ranks_first() {
        let plain = id("6 MAY 1964", "ACCOUNTS POLICIES");
        let r = id("6 MAY 1964R", "ACCOUNTS POLICIES");
        let ra = id("6 MAY 1964RA", "ACCOUNTS POLICIES");
        let dated = Identity::new("HCO PL", "6 MAY 1964", None, Some("REVISED 17 JUNE 1985"), "ACCOUNTS POLICIES");
        assert!(r.rank() > plain.rank());
        assert!(ra.rank() > r.rank());
        assert!(dated.rank() > ra.rank(), "a later revised date outranks a revision letter");
        assert_eq!(revised_serial("REVISED 17 JUNE 1985"), 19850617);
        assert_eq!(revised_serial("REVISED 29 NOV 79"), 19791129);
        assert_eq!(revised_serial(""), 0);
        assert_eq!(revised_serial("REVISED SOON"), 0, "an unreadable revision is the original, never a guess");
    }

    #[test]
    fn a_re_revision_line_gives_its_latest_date_not_its_first() {
        // revised_serial must give the LATEST date, so a 1978 re-revision is not lost to the 1974
        // revision written before it on the same line
        assert_eq!(
            revised_serial("HCOB 2 December 1970 Revised"),
            19701202,
            "one date reads as before"
        );
        assert_eq!(
            revised_serial("Revised 30 March 1974"),
            19740330
        );
        assert_eq!(
            revised_serial("REVISED 30 MARCH 1974 RE-REVISED 24 SEPTEMBER 1978"),
            19780924,
            "the re-revision is the latest date in the line"
        );
        assert_eq!(
            revised_serial("REVISED 25 JULY 1978 RE-REVISED 21 SEPTEMBER 1978"),
            19780921
        );
        assert_eq!(
            revised_serial("REVISED 20 FEBRUARY 1974 REISSUED 19 SEPTEMBER 1974 (Only change is signature)"),
            19740919
        );
        // noise words and a foreign issue's date are not read
        assert_eq!(revised_serial("Remimeo"), 0);
        assert_eq!(revised_serial("Reissued from Sthil"), 0);
        assert_eq!(revised_serial("Re-issued from Aug 25, 1959"), 0, "the source issue's date, not ours");
        assert_eq!(revised_serial("Revised & Reissued 18 July 1974 as BTB"), 19740718);
        assert_eq!(revised_serial("Revised and reissued on 28 October 1972 as HCO P/L 14 November 1971R Issue 11, same title"), 19721028, "1971R is not a year");
        assert_eq!(revised_serial("Aug 25, 1959"), 19590825, "a US-typed date reads too");
    }

    #[test]
    fn two_printings_with_the_same_serial_are_tied() {
        let a = Identity::new("HCOB", "17 DECEMBER 1971R", None, Some("Revised 30 March 1974"), "INTERIORIZATION SUMMARY");
        let b = Identity::new("HCOB", "17 DECEMBER 1971R", None, Some("(Revised 30 March 1974)"), "INTERIORIZATION SUMMARY");
        let c = Identity::new(
            "HCOB",
            "17 DECEMBER 1971R",
            None,
            Some("Revised 30 March 1974 (only change is signature)"),
            "INTERIORIZATION SUMMARY",
        );
        let d = Identity::new(
            "HCOB",
            "17 DECEMBER 1971",
            None,
            Some("REVISED 30 MARCH 1974 RE-REVISED 24 SEPTEMBER 1978"),
            "INTERIORIZATION SUMMARY",
        );
        assert_eq!(a.key(), b.key(), "one revised line bracketed is one printing");
        assert_eq!(a.rank(), c.rank(), "the same date with more words after it is a tie");
        assert_ne!(a.key(), c.key(), "a tie is a listing, never a merge");
        assert!(d.rank() > a.rank(), "the 1978 re-revision governs");
    }

    #[test]
    fn a_month_is_a_whole_word_never_the_first_three_letters() {
        // group.rs:181's fault: JUNIOR and MARKETING were read as months, and a "revised" line
        // that names no month came back as a date that sorts.
        assert_eq!(month_of("JUNE"), Some(6));
        assert_eq!(month_of("JUN"), Some(6));
        assert_eq!(month_of("SEPT"), Some(9));
        assert_eq!(month_of("JUNIOR"), None, "JUNIOR is not JUNE");
        assert_eq!(month_of("MARKETING"), None, "MARKETING is not MARCH");
        assert_eq!(month_of("NOVEMBER"), Some(11));
        assert_eq!(revised_serial("REVISED 17 JUNIOR 1985"), 0);
        assert_eq!(revised_serial("REVISED 17 MARKETING 1985"), 0);
        assert_eq!(revised_serial("REVISED 17 JUNE 1985"), 19850617);
    }

    #[test]
    fn one_label_spelled_two_ways_is_one_kind() {
        assert_eq!(norm_kind("HCO PL"), "HCO PL");
        assert_eq!(norm_kind("HCO POLICY LETTER"), "HCO PL");
        assert_eq!(norm_kind("HCO POL"), "HCO PL");
        assert_eq!(norm_kind("HCO BULLETIN"), "HCOB");
        assert_eq!(norm_kind("HCOB"), "HCOB");
        assert_eq!(norm_kind("HCO Bulletin"), "HCOB");
        // a kind the table does not name is left as it reads: no guessing
        assert_eq!(norm_kind("BTB"), "BTB");
        assert_eq!(norm_kind("BOARD TECHNICAL BULLETIN"), "BOARD TECHNICAL BULLETIN");
        // and the whole key joins on it
        let a = Identity::new("HCO PL", "9 FEBRUARY 1974", Some("I"), None, "CONFUSION");
        let b = Identity::new("HCO POLICY LETTER", "9 FEBRUARY 1974", Some("I"), None, "CONFUSION");
        assert_eq!(a.key(), b.key());
        assert_eq!(a.family(), b.family());
        assert_ne!(a.raw_family(), b.raw_family(), "the labels as they read were not one");
    }

    #[test]
    fn one_issue_number_spelled_two_ways_is_one_number() {
        assert_eq!(norm_issue_no("I"), "I");
        assert_eq!(norm_issue_no("Issue I"), "I");
        assert_eq!(norm_issue_no("II"), "II");
        assert_eq!(norm_issue_no("Issue II"), "II");
        assert_eq!(norm_issue_no("Issue 2"), "II");
        assert_eq!(norm_issue_no("11"), "II", "the text layer's 11 is the Roman II");
        assert_eq!(norm_issue_no("Issue 11"), "II");
        assert_eq!(norm_issue_no(""), "");
        // and what must stay distinct, stays distinct
        assert_ne!(norm_issue_no("I"), norm_issue_no("II"));
        assert_ne!(norm_issue_no("II"), norm_issue_no("III"));
        assert_ne!(norm_issue_no(""), norm_issue_no("I"), "none is not I");
        assert_ne!(id("6 MAY 1964R", "T").key(), id("6 MAY 1964RA", "T").key());
        assert_ne!(id("6 MAY 1964", "T").key(), id("6 MAY 1964R", "T").key());
    }

    #[test]
    fn the_join_is_counted_and_no_card_is_lost() {
        let a = Identity::new("HCO PL", "9 FEBRUARY 1974", Some("I"), None, "CONFUSION");
        let b = Identity::new("HCO POLICY LETTER", "9 FEBRUARY 1974", Some("I"), None, "CONFUSION");
        let c = Identity::new("HCO PL", "9 FEBRUARY 1974", Some("II"), None, "CONFUSION");
        let cards = [
            ("a.json", &a),
            ("b.json", &b),
            ("c.json", &c),
        ];
        let mut entries = Vec::new();
        for (file, idn) in cards {
            let mut e = crate::index::Entry::unreadable(file, "vol0", "");
            e.identity_known = true;
            e.kind = idn.kind.clone();
            e.date = idn.date.clone();
            e.issue_no = idn.issue_no.clone();
            e.revised = idn.revised.clone();
            e.title = idn.title.clone();
            entries.push(e);
        }
        let (before, after, joined) = joins(&entries);
        assert_eq!(before, 3, "the labels as the cards give them: three families");
        assert_eq!(after, 2, "read as one label: a and b are one family, c is another");
        assert_eq!(joined.len(), 1);
        assert_eq!(joined[0].raw_keys.len(), 2);
        assert_eq!(joined[0].cards, vec!["a.json".to_string(), "b.json".to_string()]);
    }

    #[test]
    fn every_one_of_the_five_fields_must_match() {
        let base = Identity::new("HCO PL", "6 MAY 1964", Some("I"), None, "ACCOUNTS POLICIES");
        assert_ne!(base.key(), Identity::new("HCOB", "6 MAY 1964", Some("I"), None, "ACCOUNTS POLICIES").key());
        assert_ne!(base.key(), Identity::new("HCO PL", "7 MAY 1964", Some("I"), None, "ACCOUNTS POLICIES").key());
        assert_ne!(base.key(), Identity::new("HCO PL", "6 MAY 1964", Some("II"), None, "ACCOUNTS POLICIES").key());
        assert_ne!(base.key(), Identity::new("HCO PL", "6 MAY 1964", None, None, "ACCOUNTS POLICIES").key());
        assert_ne!(
            base.key(),
            Identity::new("HCO PL", "6 MAY 1964", Some("I"), Some("REVISED 17 JUNE 1985"), "ACCOUNTS POLICIES").key()
        );
        assert_ne!(base.key(), Identity::new("HCO PL", "6 MAY 1964", Some("I"), None, "ACCOUNTS POLICIES II").key());
        assert_eq!(base.key(), Identity::new("HCO PL", "6 MAY 1964", Some("I"), None, "ACCOUNTS POLICIES").key());
    }

    #[test]
    fn stray_spaces_inside_a_word_do_not_make_a_second_issue() {
        assert_eq!(norm("EV ALUATION"), norm("EVALUATION"));
        assert_eq!(norm("NON\u{2013}EXISTENCE"), norm("NON-EXISTENCE"));
        assert_eq!(id("1 JANUARY 1970", "EV ALUATION").key(), id("1 JANUARY 1970", "EVALUATION").key());
    }

    #[test]
    fn the_management_series_is_shown_first() {
        assert_eq!(priority("Management Series"), 0);
        assert_eq!(priority("Organization Executive Course Vol 1"), 1);
    }
}
