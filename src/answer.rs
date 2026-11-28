//! The five answers: find, for, check, card, page. Every one of them is built from the cards'
//! verbatim lines with their printed pages; everything of ours is labelled "(ours)".

use crate::books;
use crate::card::Card;
use crate::db;
use crate::index::Engine;
use crate::json::quote as q;
use crate::search::{self, QueryTerm};

pub const SETTLE: &str = "Settle any disagreement on these pages, not by argument. (ours)";

#[derive(Debug, Clone)]
pub struct RuleHit {
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone)]
pub struct Place {
    pub file: String,
    pub issue: String,
    /// what the quote gate says about this card: "" when every quote was found; otherwise
    /// "quote not found: <the line>" or "unreadable: <the cause>" (index.rs Status)
    pub mark: String,
    /// a second, third... copy of a printing already listed: printed as "also in"
    pub also: bool,
    /// a printing whose own revised date and revision letters are the SAME as the printing
    /// shown: headed "same date, also printed", never called earlier (a same-date printing is not
    /// an earlier issue)
    pub tied: bool,
}

impl Place {
    pub fn of(e: &crate::index::Entry) -> Place {
        Place {
            file: e.file.clone(),
            issue: e.issue_line(),
            mark: match e.status {
                crate::index::Status::Ok => String::new(),
                crate::index::Status::QuoteNotFound => {
                    format!("quote not found: \"{}\"", e.note)
                }
                crate::index::Status::Unreadable => format!("unreadable: {}", e.note),
            },
            also: false,
            tied: false,
        }
    }

    /// The same printing printed in a second book.
    pub fn also_of(e: &crate::index::Entry) -> Place {
        Place {
            also: true,
            ..Place::of(e)
        }
    }

    /// The file and issue with the gate's mark on it, for one line of output.
    pub fn line(&self) -> String {
        let lead = if self.also { "also in: " } else { "" };
        if self.mark.is_empty() {
            format!("{}{} (card: {})", lead, self.issue, self.file)
        } else {
            format!(
                "{}{} (card: {}) \u{2014} MARKED {}",
                lead, self.issue, self.file, self.mark
            )
        }
    }
}

#[derive(Debug, Clone)]
pub struct FindHit {
    pub issue: String,
    pub one_line: String,
    pub file: String,
    pub rules: Vec<RuleHit>,
    /// every place the GOVERNING printing is printed, the Management Series copy first
    pub places: Vec<Place>,
    /// every OTHER printing of this issue (a revision, an earlier issue), each a card of its own,
    /// never merged with this one: ordered latest first. Nothing is eliminated; the earlier ones
    /// stay in the archive.
    pub archive: Vec<Place>,
    /// the quote gate's mark on the card shown ("" when every quote was found)
    pub mark: String,
}

#[derive(Debug, Clone)]
pub struct ForHit {
    pub issue: String,
    pub one_line: String,
    pub file: String,
    /// the quote gate's mark on this card ("" when every quote was found). A governing card is
    /// said to be marked, never cited as the issue's own words as if it were clean.
    pub mark: String,
    /// every place the governing printing is printed
    pub places: Vec<Place>,
    /// every other printing of the issue: the same-serial ones now, then the earlier ones, a
    /// printing's `tied` mark choosing the heading ("same date, also printed" / "earlier issues
    /// (archive)")
    pub archive: Vec<Place>,
}

#[derive(Debug, Clone)]
pub struct StepOut {
    pub procedure: String,
    pub n: i64,
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone)]
pub struct ForResult {
    pub question: String,
    pub hits: Vec<ForHit>,
    pub steps: Vec<StepOut>,
    /// the issue the steps came from; None when no card had steps
    pub steps_from: Option<String>,
    pub products: Vec<String>,
    pub out_policy: Vec<RuleHit>,
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CheckStep {
    pub met: bool,
    pub n: i64,
    pub text: String,
    pub page: i64,
    pub matched: usize,
    pub total: usize,
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub who: String,
    pub act: String,
    pub issue: Option<String>,
    pub file: Option<String>,
    /// the quote gate's mark on the governing card ("" when every quote was found)
    pub mark: String,
    pub steps: Vec<CheckStep>,
    /// every place the governing printing is printed
    pub places: Vec<Place>,
    /// every other printing of the governing issue, a printing's `tied` mark choosing the heading
    pub archive: Vec<Place>,
    pub others: Vec<String>,
    pub synonyms: Vec<String>,
}

/// The quote gate's mark on a card, "" when every quote was found or the card is not in the
/// index (an old index line carries no status).
fn mark_of(engine: &Engine, file: &str) -> String {
    engine
        .entries
        .iter()
        .find(|e| e.file == file)
        .map(|e| e.mark())
        .unwrap_or_default()
}

/// Every entry of the engine, keyed as group.rs keys it: the issue (family) it belongs to, the
/// entry that is SHOWN for that issue, and every entry of the issue.
///
/// The entry SHOWN for an issue is its LEAST printing — the latest revision (by date and revision
/// letters), and of that printing the Management Series copy (group.rs). It is chosen by the
/// card's own date and revision, never by which card the question happened to match — so `find`,
/// `for` and `check` never hand a superseded original as the governing issue while a later
/// revision sits in the engine.
pub struct Families {
    /// the family key of every entry, in the engine's order
    pub fam_of: Vec<String>,
    /// family -> the entry to show (the latest printing, its Management Series copy)
    show: std::collections::HashMap<String, usize>,
    /// family -> every entry of it: every printing, every copy
    members: std::collections::HashMap<String, Vec<usize>>,
    /// the title as the cards give it, normalised -> the entries with that title: a question that
    /// IS a title reaches its card even when every word in it is too short or too common for the
    /// word search ("Q AND A", "WHAT THE C/S IS DOING")
    titles: std::collections::HashMap<String, Vec<usize>>,
}

/// One issue a question matched, in the order the answers show it.
#[derive(Debug, Clone)]
pub struct Match {
    pub score: f64,
    /// the family key of the issue
    pub family: String,
}

impl Families {
    pub fn build(engine: &Engine) -> Families {
        let mut fam_of: Vec<String> = Vec::with_capacity(engine.entries.len());
        let mut show: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut members: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        let mut titles: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        for (i, e) in engine.entries.iter().enumerate() {
            let fam = e.family_key();
            members.entry(fam.clone()).or_default().push(i);
            match show.get(&fam) {
                None => {
                    show.insert(fam.clone(), i);
                }
                Some(j) => {
                    if crate::group::printing_order(&engine.entries[*j], e) == std::cmp::Ordering::Greater {
                        show.insert(fam.clone(), i);
                    }
                }
            }
            if !e.title.trim().is_empty() {
                titles
                    .entry(crate::group::norm(&e.title))
                    .or_default()
                    .push(i);
            }
            fam_of.push(fam);
        }
        Families {
            fam_of,
            show,
            members,
            titles,
        }
    }

    /// The entry to show for a family: its latest printing, the Management Series copy.
    pub fn show_of(&self, family: &str) -> Option<usize> {
        self.show.get(family).copied()
    }

    /// The entries of a family, in engine order.
    pub fn members_of(&self, family: &str) -> &[usize] {
        self.members.get(family).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// The issues a question matches, in the order the answers show them: the exact-title matches
    /// first (a title typed as it is printed), then the word search, then any card reached by its
    /// own file name ("0183-untitled" — how a card with no title is reached).
    pub fn matched(&self, engine: &Engine, question: &str) -> Vec<Match> {
        let mut out: Vec<Match> = Vec::new();
        self.each_match(engine, question, |m| {
            out.push(m.clone());
            true
        });
        out
    }

    /// Is this issue one of the issues the question matches? The same walk as `matched`, stopped
    /// at the first sight of the issue (the reach proof asks this 4,528 times).
    pub fn matched_has(&self, engine: &Engine, question: &str, family: &str) -> bool {
        let mut has = false;
        self.each_match(engine, question, |m| {
            if m.family == family {
                has = true;
                false
            } else {
                true
            }
        });
        has
    }

    /// One walk, in the order the answers show them. `f` says whether to carry on:
    /// 1. a question that IS a title (a title typed as it is printed — "Q AND A" reaches its card
    ///    even when every word of it is too short or too common for the word search);
    /// 2. a question that reads like a card's own file name ("0183-untitled" — how a card the
    ///    library could not read is reached: it has no title to search);
    /// 3. the word search.
    fn each_match(&self, engine: &Engine, question: &str, mut f: impl FnMut(&Match) -> bool) {
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for i in self.titles.get(&crate::group::norm(question)).cloned().unwrap_or_default() {
            let fam = self.fam_of[i].as_str();
            if seen.insert(fam) {
                let m = Match {
                    score: 0.0,
                    family: fam.to_string(),
                };
                if !f(&m) {
                    return;
                }
            }
        }
        let name = question.trim().to_lowercase();
        if name.contains('-') && name.chars().any(|c| c.is_ascii_digit()) {
            for (i, e) in engine.entries.iter().enumerate() {
                if e.file.to_lowercase().contains(&name) {
                    let fam = self.fam_of[i].as_str();
                    if seen.insert(fam) {
                        let m = Match {
                            score: 0.0,
                            family: fam.to_string(),
                        };
                        if !f(&m) {
                            return;
                        }
                    }
                }
            }
        }
        for (score, i) in engine.rank(question) {
            let fam = self.fam_of[i].as_str();
            if seen.insert(fam) {
                let m = Match {
                    score,
                    family: fam.to_string(),
                };
                if !f(&m) {
                    return;
                }
            }
        }
    }
}

/// The places one printing is printed: the copy shown first, every other as "also in".
fn places_of(engine: &Engine, copies: &[usize], show: usize) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    out.push(Place::of(&engine.entries[show]));
    for j in copies {
        if *j != show {
            out.push(Place::also_of(&engine.entries[*j]));
        }
    }
    out
}

/// Every copy of every printing AFTER the first, latest first, each printing's further copies
/// said as "also in" — none hidden. A printing whose own revised date and revision letters are
/// the same as the printing shown is marked `tied`, so it is headed "same date, also printed"
/// and never called an earlier issue.
fn archive_of(engine: &Engine, prints: &[Vec<usize>]) -> Vec<Place> {
    let top = prints
        .first()
        .and_then(|g| g.first())
        .map(|j| engine.entries[*j].rank())
        .unwrap_or((0, 0));
    let mut out: Vec<Place> = Vec::new();
    for group in prints.iter().skip(1) {
        if let Some(first) = group.first() {
            let tied = engine.entries[*first].rank() == top;
            let before = out.len();
            out.extend(places_of(engine, group, *first));
            if tied {
                for p in out[before..].iter_mut() {
                    p.tied = true;
                }
            }
        }
    }
    out
}

/// The archive as a person reads it: the tied printings first, under "same date, also printed",
/// then every genuinely earlier one under "earlier issues (archive)". `indent` is the heading's
/// indentation; each line hangs two spaces further in. Nothing is dropped or merged.
pub fn archive_text(archive: &[Place], indent: &str) -> String {
    let bullet = format!("{}  - ", indent);
    let mut out = String::new();
    let mut same_headed = false;
    let mut earlier_headed = false;
    for p in archive {
        if p.tied {
            if !same_headed {
                out.push_str(&format!("{}same date, also printed:\n", indent));
                same_headed = true;
            }
        } else if !earlier_headed {
            out.push_str(&format!("{}earlier issues (archive):\n", indent));
            earlier_headed = true;
        }
        out.push_str(&format!("{}{}\n", bullet, p.line()));
    }
    out
}

/// The copies of one printing, the Management Series copy first, then by file.
fn sort_copies(engine: &Engine, v: &mut [usize]) {
    v.sort_by(|a, b| {
        let (ea, eb) = (&engine.entries[*a], &engine.entries[*b]);
        (crate::group::priority(&ea.book), ea.file.clone())
            .cmp(&(crate::group::priority(&eb.book), eb.file.clone()))
    });
}

/// Every printing of one issue, LATEST FIRST; inside a printing, every copy with the Management
/// Series copy first. A printing is never merged with another: this is a list, not a merge
/// (group.rs).
fn printings(engine: &Engine, fams: &Families, family: &str) -> Vec<Vec<usize>> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for &j in fams.members_of(family) {
        let key = engine.entries[j].issue_key();
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(j),
            None => groups.push((key, vec![j])),
        }
    }
    for (_, v) in &mut groups {
        sort_copies(engine, v);
    }
    groups.sort_by(|a, b| {
        crate::group::printing_order(&engine.entries[a.1[0]], &engine.entries[b.1[0]])
    });
    groups.into_iter().map(|(_, v)| v).collect()
}

/// The governing printing of an issue: its latest revision. `None` when the family has no entry.
fn governing(engine: &Engine, fams: &Families, family: &str) -> Option<Vec<usize>> {
    printings(engine, fams, family).into_iter().next()
}

/// The governing card of an issue, read from the first copy that reads: the latest printing is
/// shown even when its own file cannot be read (the failing copy is named with the gate's mark).
fn governing_card(engine: &Engine, copies: &[usize]) -> Option<Card> {
    copies
        .iter()
        .find_map(|j| engine.card(&engine.entries[*j].file))
}

fn rule_score(text: &str, terms: &[QueryTerm]) -> f64 {
    let words = search::content_words(text);
    let mut s = 0.0;
    for t in terms {
        if words.iter().any(|w| *w == t.word) {
            s += t.weight;
        }
    }
    s
}

pub fn find(engine: &Engine, question: &str, n: usize) -> Vec<FindHit> {
    find_with(engine, &Families::build(engine), question, n)
}

/// `find`, with the families already built (the reach proof asks 4,528 questions of one engine).
pub fn find_with(engine: &Engine, fams: &Families, question: &str, n: usize) -> Vec<FindHit> {
    let terms = search::query_terms(question);
    let mut out: Vec<FindHit> = Vec::new();
    fams.each_match(engine, question, |m| {
        if out.len() >= n {
            return false;
        }
        // one result per ISSUE. The printing SHOWN is the issue's latest revision — the governing
        // printing — whichever printing the question matched; every other printing is listed
        // under "earlier issues (archive)", never merged into it and never hidden.
        let prints = printings(engine, fams, &m.family);
        let copies = match prints.first() {
            Some(c) if !c.is_empty() => c.clone(),
            _ => return true,
        };
        // the copy shown: the Management Series one, or the first copy the index did not mark
        // (still the same printing, still the latest revision — the marked copy is listed too)
        let show = copies
            .iter()
            .copied()
            .find(|j| engine.entries[*j].status_is_ok())
            .unwrap_or(copies[0]);
        let e = &engine.entries[show];
        let card = engine.card(&e.file);
        let places = places_of(engine, &copies, show);
        let archive = archive_of(engine, &prints);
        let mark = e.mark();
        let mut rules: Vec<RuleHit> = Vec::new();
        if let Some(card) = &card {
            let mut scored: Vec<(f64, &crate::card::Rule)> = card
                .rules
                .iter()
                .map(|r| (rule_score(&r.text, &terms), r))
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            for (s, r) in &scored {
                if rules.len() >= 3 {
                    break;
                }
                if *s > 0.0 {
                    rules.push(RuleHit {
                        text: r.text.clone(),
                        page: r.page,
                    });
                }
            }
            if rules.is_empty() {
                for r in card.rules.iter().take(3) {
                    rules.push(RuleHit {
                        text: r.text.clone(),
                        page: r.page,
                    });
                }
            }
        }
        out.push(FindHit {
            issue: e.issue_line(),
            one_line: card.map(|c| c.one_line).unwrap_or_default(),
            file: e.file.clone(),
            rules,
            places,
            archive,
            mark,
        });
        true
    });
    out
}

/// Does an issue GOVERN the question: are the question's words its subject (its title, its one
/// line, what it applies to, a rule's "when")? A word that only turns up inside a quoted line is
/// a FIND hit, not a governing issue.
fn governs(card: &Card, question: &str, synonyms: &[String]) -> bool {
    let words: Vec<String> = question
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|w| w.len() >= 3)
        .map(|w| w.to_string())
        .collect();
    let mut subject = format!(
        "{} {} {}",
        card.issue.title,
        card.one_line,
        card.applies_to.join(" ")
    )
    .to_lowercase();
    for r in &card.rules {
        subject.push(' ');
        subject.push_str(&r.when_.to_lowercase());
    }
    let is_word = |w: &str| subject.split(|ch: char| !ch.is_alphanumeric()).any(|t| t == w);
    const STOP: [&str; 14] = [
        "the", "and", "for", "with", "what", "how", "when", "who", "send", "make", "get", "does",
        "about", "this",
    ];
    let terms: Vec<String> = words
        .iter()
        .filter(|w| !STOP.contains(&w.as_str()))
        .cloned()
        .chain(synonyms.iter().map(|x| x.to_lowercase()))
        .collect();
    !terms.is_empty() && terms.iter().any(|w| is_word(w))
}

pub fn for_action(engine: &Engine, question: &str) -> ForResult {
    for_with(engine, &Families::build(engine), question)
}

fn for_with(engine: &Engine, fams: &Families, question: &str) -> ForResult {
    let synonyms = search::synonyms_used(question);

    // the governing card of an issue is its LATEST printing, whichever printing the words matched
    let mut cards: Vec<(Card, String)> = Vec::new();
    let mut looked_at = 0usize;
    for m in fams.matched(engine, question) {
        if cards.len() >= 5 || looked_at >= 24 {
            break;
        }
        looked_at += 1;
        let copies = match governing(engine, fams, &m.family) {
            Some(c) if !c.is_empty() => c,
            _ => continue,
        };
        if let Some(c) = governing_card(engine, &copies) {
            if governs(&c, question, &synonyms) {
                cards.push((c, m.family));
            }
        }
    }
    let hits: Vec<ForHit> = cards
        .iter()
        .map(|(c, fam)| {
            let prints = printings(engine, fams, fam);
            let archive = archive_of(engine, &prints);
            let places = prints
                .first()
                .map(|g| places_of(engine, g, g[0]))
                .unwrap_or_default();
            ForHit {
                issue: c.issue.line(),
                one_line: c.one_line.clone(),
                file: c.file.clone(),
                mark: mark_of(engine, &c.file),
                places,
                archive,
            }
        })
        .collect();

    let mut steps: Vec<StepOut> = Vec::new();
    let mut steps_from: Option<String> = None;
    let mut products: Vec<String> = Vec::new();
    let mut out_policy: Vec<RuleHit> = Vec::new();
    if let Some((top, _fam)) = cards.iter().find(|(c, _)| !c.procedures.is_empty()) {
        steps_from = Some(top.issue.line());
        for p in &top.procedures {
            for s in &p.steps {
                if steps.len() >= 30 {
                    break;
                }
                steps.push(StepOut {
                    procedure: p.name.clone(),
                    n: s.n,
                    text: s.text.clone(),
                    page: s.page,
                });
            }
        }
        for p in top.products.iter().take(4) {
            let mut line = format!("{} \u{2014} {}", p.post, p.product);
            if let Some(st) = &p.stat {
                if !st.is_empty() {
                    line.push_str(&format!("; stat: {}", st));
                }
            }
            if p.page > 0 {
                line.push_str(&format!(" (p. {})", p.page));
            }
            products.push(line);
        }
        for p in top.penalties.iter().take(4) {
            out_policy.push(RuleHit {
                text: p.text.clone(),
                page: p.page,
            });
        }
    }
    ForResult {
        question: question.to_string(),
        hits,
        steps,
        steps_from,
        products,
        out_policy,
        synonyms,
    }
}

pub fn check(engine: &Engine, who: &str, act: &str) -> CheckResult {
    check_with(engine, &Families::build(engine), who, act)
}

fn check_with(engine: &Engine, fams: &Families, who: &str, act: &str) -> CheckResult {
    let synonyms = search::synonyms_used(act);

    let act_words = search::content_words(act);
    // the first four issues the act matches, each shown as its LATEST printing (never a superseded
    // original as the governing issue); the one with steps governs
    let mut cards: Vec<(Card, String)> = Vec::new();
    for m in fams.matched(engine, act) {
        if cards.len() >= 4 {
            break;
        }
        let copies = match governing(engine, fams, &m.family) {
            Some(c) if !c.is_empty() => c,
            _ => continue,
        };
        if let Some(c) = governing_card(engine, &copies) {
            cards.push((c, m.family));
        }
    }
    let picked = cards
        .iter()
        .find(|(c, _)| !c.procedures.is_empty())
        .or_else(|| cards.first());
    let mut steps: Vec<CheckStep> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    let mut places: Vec<Place> = Vec::new();
    let mut archive: Vec<Place> = Vec::new();
    let mut issue = None;
    let mut file = None;
    let mut mark = String::new();
    if let Some((g, fam)) = picked {
        issue = Some(g.issue.line());
        file = Some(g.file.clone());
        mark = mark_of(engine, &g.file);
        let prints = printings(engine, fams, fam);
        if let Some(first) = prints.first() {
            places = places_of(engine, first, first[0]);
        }
        archive = archive_of(engine, &prints);
        'outer: for p in &g.procedures {
            for s in &p.steps {
                let (matched, total) = search::covered(&s.text, &act_words);
                let met = total == 0 || matched * 2 >= total;
                steps.push(CheckStep {
                    met,
                    n: s.n,
                    text: s.text.clone(),
                    page: s.page,
                    matched,
                    total,
                });
                if steps.len() >= 24 {
                    break 'outer;
                }
            }
        }
        // other ISSUES: a second printing of the issue already answered is not "also governing".
        // Each is named as its LATEST printing, with its own archive left to `find`.
        for m in fams.matched(engine, act) {
            if others.len() >= 3 {
                break;
            }
            if &m.family == fam {
                continue;
            }
            let show = match fams.show_of(&m.family) {
                Some(i) => i,
                None => continue,
            };
            let e = &engine.entries[show];
            if e.title.is_empty() {
                continue;
            }
            others.push(if e.mark().is_empty() {
                e.issue_line()
            } else {
                format!("{} \u{2014} MARKED {}", e.issue_line(), e.mark())
            });
        }
    }
    CheckResult {
        who: who.to_string(),
        act: act.to_string(),
        issue,
        file,
        mark,
        steps,
        places,
        archive,
        others,
        synonyms,
    }
}

/// The Management Series page a Vol and a printed page name, as every earlier command meant it.
pub fn page(engine: &Engine, vol: i64, printed: i64) -> Result<String, String> {
    page_in(engine, None, vol, printed)
}

/// One printed page of ONE book. `book` is the library's name for it, or the short citation
/// ("OEC Vol 1"); None means the Management Series, as the command always did.
pub fn page_in(engine: &Engine, book: Option<&str>, vol: i64, printed: i64) -> Result<String, String> {
    page_in_db(engine, &db::library_path(), book, vol, printed)
}

/// The same, with the library's path given: the tests read a fixture library and never the live
/// one, and no test has to set an environment variable another test also sets.
pub fn page_in_db(
    engine: &Engine,
    lib: &std::path::Path,
    book: Option<&str>,
    vol: i64,
    printed: i64,
) -> Result<String, String> {
    let book_name = match book {
        Some(b) => books::name_for_cite(b).map(|s| s.to_string()).unwrap_or_else(|| b.to_string()),
        None => db::book_name(),
    };
    let cite = match book {
        None => format!("Vol {}", vol),
        Some(b) => books::cite_for_book(&book_name)
            .map(|s| s.to_string())
            .unwrap_or_else(|| b.to_string()),
    };
    // The offset from a printed page to the library's page, from a card of that book. The card
    // whose printed range is the NARROWEST is the one that owns the page: a card covering 48
    // pages has a range that swallows others and its own first-pair offset is often not the
    // offset of the page asked for (a wide card's own first offset can disagree on one page).
    let mapped = engine
        .entries
        .iter()
        .filter(|e| {
            // a bare `page <Vol> <page>` means that Vol; with a book named, the book decides
            // (several Management Series vols share one library book, each numbering from 1)
            e.book == book_name
                && (book.is_some() || e.vol == vol)
                && e.pp0 > 0
                && printed >= e.pp0
                && printed <= e.pp1
                && e.lp0 > 0
        })
        .min_by_key(|e| (e.pp1 - e.pp0, e.lp0 - e.pp0, e.file.clone()))
        .or_else(|| {
            engine.entries.iter().find(|e| {
                e.book == book_name && e.pp0 > 0 && e.vol == vol && e.lp0 > 0
            })
        });
    if let Some(e) = mapped {
        let offset = e.lp0 - e.pp0;
        let lib_page = printed + offset;
        match db::page_text(lib, &book_name, lib_page) {
            Ok(text) => {
                return Ok(format!(
                    "{} printed p. {} (library page {}) \u{2014} {}\n\n{}",
                    cite,
                    printed,
                    lib_page,
                    book_name,
                    text.trim_end()
                ))
            }
            Err(cause) => {
                crate::fails::note("page", &cause);
            }
        }
    }
    match db::page_by_printed(lib, &book_name, printed) {
        Ok((lib_page, text)) => Ok(format!(
            "{} printed p. {} (library page {}, found by its printed number) \u{2014} {}\n\n{}",
            cite,
            printed,
            lib_page,
            book_name,
            text.trim_end()
        )),
        Err(cause) => {
            crate::fails::note("page", &cause);
            Err(cause)
        }
    }
}

// ---------- text ----------

pub fn find_text(question: &str, hits: &[FindHit]) -> String {
    let mut out = format!(
        "policy-engine find \"{}\" \u{2014} {} issue(s); every quote is the card's verbatim line with its printed page.\n",
        question,
        hits.len()
    );
    for (i, h) in hits.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n", i + 1, h.issue));
        if !h.one_line.is_empty() {
            out.push_str(&format!("   one line (ours): {}\n", h.one_line));
        }
        for r in &h.rules {
            out.push_str(&format!("   \u{2022} \"{}\" (p. {})\n", r.text, r.page));
        }
        out.push_str(&format!("   card: {}\n", h.file));
        if !h.mark.is_empty() {
            out.push_str(&format!(
                "   MARKED {} \u{2014} kept in the index, not cited as the issue's own words until it is corrected\n",
                h.mark
            ));
        }
        if h.places.len() > 1 {
            for p in h.places.iter().skip(1) {
                out.push_str(&format!("   {}\n", p.line()));
            }
        }
        if !h.archive.is_empty() {
            out.push_str(
                "   the printing shown is the latest printing of this issue (ours: chosen by the card's own date and revision, not by which printing the words matched)\n",
            );
            out.push_str(&archive_text(&h.archive, "   "));
        }
    }
    if hits.is_empty() {
        out.push_str("\nNo card matched those words. Try the words the issue itself uses.\n");
    }
    out
}

pub fn for_text(r: &ForResult) -> String {
    let mut out = format!(
        "policy-engine for \"{}\" \u{2014} what policy governs it; the issues, the steps, the product and what is out-policy.\n",
        r.question
    );
    if !r.synonyms.is_empty() {
        out.push_str(&format!(
            "synonym table used (ours): {}\n",
            r.synonyms.join(", ")
        ));
    }
    if r.hits.is_empty() {
        out.push_str("\nNo issue in the engine governs this: none of its 723 Management Series issues has it as its subject. Use FIND to see every line that only mentions the word, or SIR to search the whole library.\n");
        return out;
    }
    out.push_str("\ngoverning issues:\n");
    for (i, h) in r.hits.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, h.issue));
        if !h.one_line.is_empty() {
            out.push_str(&format!("   one line (ours): {}\n", h.one_line));
        }
        out.push_str(&format!("   card: {}\n", h.file));
        if !h.mark.is_empty() {
            out.push_str(&format!(
                "   MARKED {} \u{2014} kept in the index; do not cite it as the issue's own words until it is corrected\n",
                h.mark
            ));
        }
        if h.places.len() > 1 {
            for p in h.places.iter().skip(1) {
                out.push_str(&format!("   {}\n", p.line()));
            }
        }
        if !h.archive.is_empty() {
            out.push_str(
                "   the printing shown is the latest printing of this issue (ours: chosen by the card's own date and revision)\n",
            );
            out.push_str(&archive_text(&h.archive, "   "));
        }
    }
    if let Some(from) = &r.steps_from {
        out.push_str(&format!("\nsteps (verbatim, in order) from {}:\n", from));
        let mut last = String::new();
        for s in &r.steps {
            if s.procedure != last {
                out.push_str(&format!("  {}\n", s.procedure));
                last = s.procedure.clone();
            }
            out.push_str(&format!("    {}. \"{}\" (p. {})\n", s.n, s.text, s.page));
        }
    } else {
        out.push_str("\nNo steps: the matching cards name none.\n");
    }
    if !r.products.is_empty() {
        out.push_str("\nproduct/stat it names:\n");
        for p in &r.products {
            out.push_str(&format!("  {}\n", p));
        }
    }
    if !r.out_policy.is_empty() {
        out.push_str("\nout-policy (the card's penalties_or_ethics):\n");
        for p in &r.out_policy {
            out.push_str(&format!("  \"{}\" (p. {})\n", p.text, p.page));
        }
    }
    out.push_str(&format!("\n{}\n", SETTLE));
    out
}

pub fn check_text(r: &CheckResult) -> String {
    let mut out = format!("policy-engine check \u{2014} who: {}\nACT: {}\n", r.who, r.act);
    if !r.synonyms.is_empty() {
        out.push_str(&format!(
            "synonym table used (ours): {}\n",
            r.synonyms.join(", ")
        ));
    }
    match &r.issue {
        Some(issue) => {
            out.push_str(&format!("GOVERNING: {}\n", issue));
            if !r.mark.is_empty() {
                out.push_str(&format!(
                    "  MARKED {} \u{2014} kept in the index; do not cite it as the issue's own words until it is corrected\n",
                    r.mark
                ));
            }
            if r.places.len() > 1 {
                for p in r.places.iter().skip(1) {
                    out.push_str(&format!("  {}\n", p.line()));
                }
            }
            if !r.archive.is_empty() {
                out.push_str(
                    "  the printing shown is the latest printing of this issue (ours: chosen by the card's own date and revision)\n",
                );
                out.push_str(&archive_text(&r.archive, "  "));
            }
            if r.steps.is_empty() {
                out.push_str("  The matching cards name no steps for this act.\n");
            }
            for s in &r.steps {
                out.push_str(&format!(
                    "  [{}] {}. \"{}\" (p. {})  {} of {} of its words in the act\n",
                    if s.met { "MET" } else { "OPEN" },
                    s.n,
                    s.text,
                    s.page,
                    s.matched,
                    s.total
                ));
            }
        }
        None => out.push_str("GOVERNING: no card matched this act.\n"),
    }
    if !r.others.is_empty() {
        out.push_str("\nalso governing (settle any question on these pages):\n");
        for o in &r.others {
            out.push_str(&format!("  {}\n", o));
        }
    }
    out.push_str(&format!("\n{}\n", SETTLE));
    out
}

pub fn card_text(c: &Card) -> String {
    let mut out = format!("{}\nfile: {}\n", c.issue.line(), c.file);
    if !c.issue.series.is_empty() {
        out.push_str(&format!("series: {}\n", c.issue.series.join("; ")));
    }
    if let Some(r) = &c.issue.revised {
        out.push_str(&format!("revised: {}\n", r));
    }
    if !c.one_line.is_empty() {
        out.push_str(&format!("one line (ours): {}\n", c.one_line));
    }
    if !c.applies_to.is_empty() {
        out.push_str(&format!("applies to: {}\n", c.applies_to.join("; ")));
    }
    if !c.definitions.is_empty() {
        out.push_str("\ndefinitions:\n");
        for d in &c.definitions {
            out.push_str(&format!("  {} \u{2014} \"{}\" (p. {})\n", d.term, d.text, d.page));
        }
    }
    if !c.rules.is_empty() {
        out.push_str("\nrules:\n");
        for r in &c.rules {
            out.push_str(&format!(
                "  {} [when: {} | who: {} | must: {}] \"{}\" (p. {})\n",
                r.id, r.when_, r.who, r.must, r.text, r.page
            ));
        }
    }
    if !c.procedures.is_empty() {
        out.push_str("\nprocedures:\n");
        for p in &c.procedures {
            out.push_str(&format!("  {}\n", p.name));
            for s in &p.steps {
                out.push_str(&format!("    {}. \"{}\" (p. {})\n", s.n, s.text, s.page));
            }
            if let Some(e) = &p.end {
                out.push_str(&format!("    end: \"{}\"\n", e));
            }
        }
    }
    if !c.products.is_empty() {
        out.push_str("\nproducts and stats:\n");
        for p in &c.products {
            out.push_str(&format!(
                "  {} \u{2014} {}{} (p. {})\n",
                p.post,
                p.product,
                p.stat
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .map(|s| format!("; stat: {}", s))
                    .unwrap_or_default(),
                p.page
            ));
        }
    }
    if !c.penalties.is_empty() {
        out.push_str("\npenalties or ethics:\n");
        for p in &c.penalties {
            out.push_str(&format!("  \"{}\" (p. {})\n", p.text, p.page));
        }
    }
    if !c.program_ideas.is_empty() {
        out.push_str("\nprogram ideas:\n");
        for p in &c.program_ideas {
            out.push_str(&format!("  {}: {} -> {}\n", p.name, p.input, p.output));
        }
    }
    out
}

// ---------- json (for ?json=1) ----------

pub fn find_json(question: &str, hits: &[FindHit]) -> String {
    let issues: Vec<String> = hits
        .iter()
        .map(|h| {
            let rules: Vec<String> = h
                .rules
                .iter()
                .map(|r| format!("{{\"text\":{},\"page\":{}}}", q(&r.text), r.page))
                .collect();
            let places: Vec<String> = h
                .places
                .iter()
                .map(|p| format!("{{\"issue\":{},\"file\":{},\"mark\":{}}}", q(&p.issue), q(&p.file), q(&p.mark)))
                .collect();
            let archive: Vec<String> = h
                .archive
                .iter()
                .map(|p| {
                    format!(
                        "{{\"issue\":{},\"file\":{},\"mark\":{},\"also\":{},\"tied\":{}}}",
                        q(&p.issue),
                        q(&p.file),
                        q(&p.mark),
                        p.also,
                        p.tied
                    )
                })
                .collect();
            format!(
                "{{\"issue\":{},\"one_line\":{},\"file\":{},\"mark\":{},\"governing_is_latest_printing\":true,\"rules\":[{}],\"places\":[{}],\"earlier_issues_archive\":[{}]}}",
                q(&h.issue),
                q(&h.one_line),
                q(&h.file),
                q(&h.mark),
                rules.join(","),
                places.join(","),
                archive.join(",")
            )
        })
        .collect();
    format!(
        "{{\"q\":{},\"count\":{},\"issues\":[{}]}}",
        q(question),
        hits.len(),
        issues.join(",")
    )
}

pub fn for_json(r: &ForResult) -> String {
    let issues: Vec<String> = r
        .hits
        .iter()
        .map(|h| {
            let places: Vec<String> = h
                .places
                .iter()
                .map(|p| format!("{{\"issue\":{},\"file\":{},\"mark\":{}}}", q(&p.issue), q(&p.file), q(&p.mark)))
                .collect();
            let archive: Vec<String> = h
                .archive
                .iter()
                .map(|p| {
                    format!(
                        "{{\"issue\":{},\"file\":{},\"mark\":{},\"also\":{},\"tied\":{}}}",
                        q(&p.issue),
                        q(&p.file),
                        q(&p.mark),
                        p.also,
                        p.tied
                    )
                })
                .collect();
            format!(
                "{{\"issue\":{},\"one_line\":{},\"file\":{},\"mark\":{},\"places\":[{}],\"earlier_issues_archive\":[{}]}}",
                q(&h.issue),
                q(&h.one_line),
                q(&h.file),
                q(&h.mark),
                places.join(","),
                archive.join(",")
            )
        })
        .collect();
    let steps: Vec<String> = r
        .steps
        .iter()
        .map(|s| {
            format!(
                "{{\"procedure\":{},\"n\":{},\"text\":{},\"page\":{}}}",
                q(&s.procedure),
                s.n,
                q(&s.text),
                s.page
            )
        })
        .collect();
    let products: Vec<String> = r.products.iter().map(|p| q(p)).collect();
    let out_policy: Vec<String> = r
        .out_policy
        .iter()
        .map(|p| format!("{{\"text\":{},\"page\":{}}}", q(&p.text), p.page))
        .collect();
    let syn: Vec<String> = r.synonyms.iter().map(|s| q(s)).collect();
    format!(
        "{{\"q\":{},\"issues\":[{}],\"steps_from\":{},\"steps\":[{}],\"products\":[{}],\"out_policy\":[{}],\"synonyms\":[{}]}}",
        q(&r.question),
        issues.join(","),
        r.steps_from.as_ref().map(|s| q(s)).unwrap_or_else(|| "null".to_string()),
        steps.join(","),
        products.join(","),
        out_policy.join(","),
        syn.join(",")
    )
}

pub fn check_json(r: &CheckResult) -> String {
    let steps: Vec<String> = r
        .steps
        .iter()
        .map(|s| {
            format!(
                "{{\"met\":{},\"n\":{},\"text\":{},\"page\":{},\"matched\":{},\"total\":{}}}",
                s.met,
                s.n,
                q(&s.text),
                s.page,
                s.matched,
                s.total
            )
        })
        .collect();
    let others: Vec<String> = r.others.iter().map(|o| q(o)).collect();
    let archive: Vec<String> = r
        .archive
        .iter()
        .map(|p| {
            format!(
                "{{\"issue\":{},\"file\":{},\"mark\":{},\"also\":{},\"tied\":{}}}",
                q(&p.issue),
                q(&p.file),
                q(&p.mark),
                p.also,
                p.tied
            )
        })
        .collect();
    let syn: Vec<String> = r.synonyms.iter().map(|s| q(s)).collect();
    format!(
        "{{\"who\":{},\"act\":{},\"issue\":{},\"file\":{},\"mark\":{},\"governing_is_latest_printing\":true,\"steps\":[{}],\"earlier_issues_archive\":[{}],\"others\":[{}],\"synonyms\":[{}],\"settle\":{}}}",
        q(&r.who),
        q(&r.act),
        r.issue.as_ref().map(|s| q(s)).unwrap_or_else(|| "null".to_string()),
        r.file.as_ref().map(|s| q(s)).unwrap_or_else(|| "null".to_string()),
        q(&r.mark),
        steps.join(","),
        archive.join(","),
        others.join(","),
        syn.join(","),
        q(SETTLE)
    )
}

pub fn card_json(c: &Card) -> String {
    let rules: Vec<String> = c
        .rules
        .iter()
        .map(|r| {
            format!(
                "{{\"id\":{},\"when\":{},\"who\":{},\"must\":{},\"text\":{},\"page\":{}}}",
                q(&r.id),
                q(&r.when_),
                q(&r.who),
                q(&r.must),
                q(&r.text),
                r.page
            )
        })
        .collect();
    let defs: Vec<String> = c
        .definitions
        .iter()
        .map(|d| {
            format!(
                "{{\"term\":{},\"text\":{},\"page\":{}}}",
                q(&d.term),
                q(&d.text),
                d.page
            )
        })
        .collect();
    let procs: Vec<String> = c
        .procedures
        .iter()
        .map(|p| {
            let steps: Vec<String> = p
                .steps
                .iter()
                .map(|s| {
                    format!(
                        "{{\"n\":{},\"text\":{},\"page\":{}}}",
                        s.n,
                        q(&s.text),
                        s.page
                    )
                })
                .collect();
            format!(
                "{{\"name\":{},\"steps\":[{}]}}",
                q(&p.name),
                steps.join(",")
            )
        })
        .collect();
    let pens: Vec<String> = c
        .penalties
        .iter()
        .map(|p| format!("{{\"text\":{},\"page\":{}}}", q(&p.text), p.page))
        .collect();
    let applies: Vec<String> = c.applies_to.iter().map(|a| q(a)).collect();
    format!(
        "{{\"file\":{},\"issue\":{},\"vol\":{},\"printed_pages\":[{}],\"one_line\":{},\"applies_to\":[{}],\"definitions\":[{}],\"rules\":[{}],\"procedures\":[{}],\"penalties_or_ethics\":[{}]}}",
        q(&c.file),
        q(&c.issue.line()),
        c.issue.vol,
        c.issue
            .printed_pages
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<String>>()
            .join(","),
        q(&c.one_line),
        applies.join(","),
        defs.join(","),
        rules.join(","),
        procs.join(","),
        pens.join(",")
    )
}

pub fn page_json(vol: i64, printed: i64, text: &str) -> String {
    format!(
        "{{\"vol\":{},\"printed\":{},\"text\":{}}}",
        vol,
        printed,
        q(text)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_label_is_on_every_answer() {
        assert!(SETTLE.contains("(ours)"));
    }
}
