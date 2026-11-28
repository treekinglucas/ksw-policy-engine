//! Words: taken out of a line, made small (stemmed), and weighed against the index.
//!
//! The synonym table is OURS (labelled so in every answer): it maps the everyday words a person
//! types to the words the issues themselves use. It changes nothing in a card and quotes nothing.

use crate::index::Entry;

/// Sorted, so the lookup is a binary search. The test below keeps it sorted.
pub const STOP: &[&str] = &[
    "a", "about", "above", "after", "again", "against", "all", "also", "am", "an", "and", "any",
    "are", "as", "at", "be", "because", "been", "before", "being", "below", "between", "both",
    "but", "by", "can", "could", "d", "did", "do", "does", "doing", "done", "down", "during",
    "each", "every", "few", "for", "from", "further", "had", "has", "have", "having", "he", "her",
    "here", "hers", "herself", "him", "himself", "his", "how", "i", "if", "in", "into", "is", "it",
    "its", "itself", "just", "less", "like", "ll", "m", "may", "me", "might", "more", "most",
    "must", "my", "myself", "no", "nor", "not", "now", "of", "off", "on", "once", "one", "only",
    "or", "other", "ought", "our", "ours", "ourselves", "out", "over", "own", "per", "re", "s",
    "same", "shall", "she", "should", "so", "some", "such", "t", "than", "that", "the", "their",
    "theirs", "them", "themselves", "then", "there", "these", "they", "this", "those", "through",
    "to", "too", "under", "until", "up", "upon", "us", "ve", "very", "was", "we", "were", "what",
    "when", "where", "whether", "which", "while", "who", "whom", "why", "will", "with", "would",
    "you", "your", "yours", "yourself", "yourselves",
];

pub fn is_stop(w: &str) -> bool {
    STOP.binary_search(&w).is_ok()
}

/// Lower-case alphanumeric runs. Every other character (a dash, a quote, a comma) separates.
pub fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A small, fixed stemmer: plurals, -ing, -ed, -ly, a last -e. Applied to the cards and to the
/// question alike, so both sides meet on the same word.
pub fn stem(word: &str) -> String {
    let mut s = word.to_string();
    if s.chars().count() <= 3 {
        return s;
    }
    if s.ends_with("ies") {
        s.truncate(s.len() - 3);
        s.push('y');
        return s;
    }
    if s.ends_with("sses") {
        s.truncate(s.len() - 2);
        return s;
    }
    if s.ends_with("ing") && s.len() > 5 {
        s.truncate(s.len() - 3);
        return trim_e(s);
    }
    if s.ends_with("ed") && s.len() > 4 {
        s.truncate(s.len() - 2);
        return trim_e(s);
    }
    if s.ends_with("ly") && s.len() > 5 {
        s.truncate(s.len() - 2);
        return s;
    }
    if s.ends_with('s') && !s.ends_with("ss") {
        s.truncate(s.len() - 1);
    }
    trim_e(s)
}

fn trim_e(mut s: String) -> String {
    if s.len() > 4 && s.ends_with('e') {
        s.pop();
    }
    s
}

/// The words of a passage that carry meaning, stemmed and deduplicated, in order of first use.
pub fn content_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for w in tokens(text) {
        if is_stop(&w) || w.chars().count() < 2 {
            continue;
        }
        let st = stem(&w);
        // the same order as before; the set keeps it from being a scan of the list every word
        if seen.insert(st.clone()) {
            out.push(st);
        }
    }
    out
}

/// OURS: everyday words -> the words the issues use. Listed in README.md.
pub fn synonyms(word: &str) -> &'static [&'static str] {
    match word {
        "invoice" | "invoices" | "invoicing" | "quote" | "quotes" | "estimate" | "estimates"
        | "receipt" | "receipts" | "payment" | "payments" | "pay" | "paid" | "billing" | "bill"
        | "bills" | "price" | "prices" | "pricing" | "refund" | "refunds" | "money" | "income"
        | "expense" | "expenses" | "account" | "accounts" | "finance" | "financial" => {
            &["finance", "accounts", "income", "invoice", "billing"]
        }
        "hire" | "hires" | "hiring" | "recruit" | "recruiting" | "recruitment" | "staffing"
        | "employee" | "employees" | "personnel" | "fire" | "firing" | "dismiss" | "dismissal"
        | "transfer" | "transfers" => &["personnel", "recruit", "staff", "post"],
        "junior" | "juniors" | "senior" | "seniors" | "order" | "orders" | "command" | "commands"
        | "terminal" | "terminals" => &["command", "channels", "orders", "junior"],
        "condition" | "conditions" | "formula" | "formulas" | "liability" | "doubt" | "enemy"
        | "treason" | "confusion" | "nonexistence" | "existence" => {
            &["conditions", "formula", "ethics", "condition"]
        }
        "stat" | "stats" | "statistic" | "statistics" | "trend" | "down" | "up" | "graphs" => {
            &["statistics", "stats", "stat"]
        }
        "csw" | "staffwork" | "memo" | "proposal" => &["completed", "staff", "work"],
        "study" | "studying" | "clearing" | "clear" | "misunderstood" | "misunderstoods" | "mu"
        | "mus" | "wordclearing" | "dictionary" => &["study", "clearing", "word", "dictionaries"],
        "thursday" | "week" | "weekly" | "2pm" => &["accounts", "week", "thursday"],
        "training" | "train" | "checksheet" | "checkout" | "checkouts" | "course" => {
            &["training", "checksheet", "course", "study"]
        }
        "justice" | "court" | "commev" | "ethics" | "report" | "reports" => {
            &["ethics", "justice", "report"]
        }
        "promo" | "marketing" | "dissemination" | "sales" | "lead" | "leads" | "advertising" => {
            &["marketing", "dissemination", "promotion", "public"]
        }
        "post" | "job" | "hat" | "hats" | "duty" | "duties" => &["post", "hat", "duty", "product"],
        "customer" | "customers" | "public" | "client" | "clients" => {
            &["public", "customer", "pcs", "pc"]
        }
        "product" | "products" | "production" | "output" => &["product", "production", "stats"],
        "punish" | "penalty" | "penalties" => &["ethics", "penalty", "penalties", "condition"],
        "database" | "computer" | "software" | "program" => &["computer", "data", "files"],
        "meeting" | "briefing" | "brief" => &["briefing", "meeting", "orders"],
        _ => &[],
    }
}

/// The synonym words the table added for a question, as the table spells them (for the answer's
/// "synonym table used (ours)" line). Stems are for matching; these are for reading.
pub fn synonyms_used(q: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in tokens(q) {
        for s in synonyms(&w) {
            if !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct QueryTerm {
    pub word: String,
    pub weight: f64,
    /// true when the word came only from the synonym table (ours)
    pub expanded: bool,
}

/// The question made into terms: its own words at full weight, and OURS synonyms lighter.
pub fn query_terms(q: &str) -> Vec<QueryTerm> {
    let mut out: Vec<QueryTerm> = Vec::new();
    let push = |w: String, weight: f64, expanded: bool, out: &mut Vec<QueryTerm>| {
        if let Some(t) = out.iter_mut().find(|t| t.word == w) {
            if weight > t.weight {
                t.weight = weight;
                t.expanded = expanded;
            }
        } else {
            out.push(QueryTerm {
                word: w,
                weight,
                expanded,
            });
        }
    };
    for w in tokens(q) {
        if is_stop(&w) || w.chars().count() < 2 {
            continue;
        }
        let st = stem(&w);
        push(st.clone(), 1.0, false, &mut out);
        for syn in synonyms(&w) {
            let s = stem(syn);
            push(s, 0.6, true, &mut out);
        }
    }
    out
}

fn tag_weight(tag: char) -> f64 {
    match tag {
        'T' => 6.0,
        'O' => 4.0,
        'A' => 3.0,
        'D' => 2.0,
        _ => 1.0,
    }
}

/// The entries scored against the question, the best first, without walking every entry's every
/// word for every question: built once from the entries, then a question touches only the entries
/// that carry one of its words. It scores exactly what `rank_plain` scores — same weights, added
/// in the same order — so the two can never disagree.
pub struct Ranker {
    /// word -> every entry that carries it: its field weights, and whether it is a title word
    postings: std::collections::HashMap<String, Vec<Posting>>,
}

/// The fields a word can be tagged with, in the order a card's words are walked.
const TAGS: [char; 5] = ['A', 'D', 'O', 'R', 'T'];

struct Posting {
    entry: u32,
    /// the weight this word carries by the field it was found in, per TAGS
    weights: [f64; 5],
    title_word: bool,
}

impl Ranker {
    pub fn new(entries: &[Entry]) -> Ranker {
        let mut postings: std::collections::HashMap<String, Vec<Posting>> =
            std::collections::HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            let mut per_word: std::collections::HashMap<&str, ([f64; 5], bool)> =
                std::collections::HashMap::new();
            for (tag, w) in &e.words {
                let at = TAGS.iter().position(|t| t == tag).unwrap_or(4);
                let slot = per_word.entry(w.as_str()).or_insert(([0.0; 5], false));
                slot.0[at] = tag_weight(*tag);
                if *tag == 'T' {
                    slot.1 = true;
                }
            }
            for (w, (weights, title_word)) in per_word {
                postings.entry(w.to_string()).or_default().push(Posting {
                    entry: i as u32,
                    weights,
                    title_word,
                });
            }
        }
        Ranker { postings }
    }

    pub fn rank(&self, q: &str) -> Vec<(f64, usize)> {
        let terms = query_terms(q);
        if terms.is_empty() {
            return Vec::new();
        }
        let mut scores: std::collections::HashMap<u32, f64> = std::collections::HashMap::new();
        for t in &terms {
            if let Some(list) = self.postings.get(&t.word) {
                for p in list {
                    let score = scores.entry(p.entry).or_insert(0.0);
                    // the same adds, in the same order, as walking the card's own words
                    for w in &p.weights {
                        if *w != 0.0 {
                            *score += *w * t.weight;
                        }
                    }
                }
            }
        }
        // the whole question found in the title is the strongest sign of the right issue
        let primary: Vec<&QueryTerm> = terms.iter().filter(|t| !t.expanded).collect();
        if !primary.is_empty() {
            let mut in_title: std::collections::HashMap<u32, usize> =
                std::collections::HashMap::new();
            for t in &primary {
                if let Some(list) = self.postings.get(&t.word) {
                    for p in list {
                        if p.title_word {
                            *in_title.entry(p.entry).or_insert(0) += 1;
                        }
                    }
                }
            }
            for (e, n) in in_title {
                if n == primary.len() {
                    if let Some(s) = scores.get_mut(&e) {
                        *s += 3.0;
                    }
                }
            }
        }
        let mut scored: Vec<(f64, usize)> = scores
            .into_iter()
            .filter(|(_, s)| *s > 0.0)
            .map(|(e, s)| (s, e as usize))
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        scored
    }
}

/// Every entry scored against the question; the best first. Ties keep file order.
pub fn rank(entries: &[Entry], q: &str) -> Vec<(f64, usize)> {
    Ranker::new(entries).rank(q)
}

/// The same scoring, walked entry by entry (the plain statement of the rule the Ranker must
/// reproduce; the tests hold the two together).
pub fn rank_plain(entries: &[Entry], q: &str) -> Vec<(f64, usize)> {
    let terms = query_terms(q);
    if terms.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(f64, usize)> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let mut score = 0.0f64;
        for t in &terms {
            for (tag, w) in &e.words {
                if *w == t.word {
                    score += tag_weight(*tag) * t.weight;
                }
            }
        }
        // the whole question found in the title is the strongest sign of the right issue
        let primary: Vec<&QueryTerm> = terms.iter().filter(|t| !t.expanded).collect();
        if !primary.is_empty()
            && primary.iter().all(|t| {
                e.words
                    .iter()
                    .any(|(tag, w)| *tag == 'T' && *w == t.word)
            })
        {
            score += 3.0;
        }
        if score > 0.0 {
            scored.push((score, i));
        }
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    scored
}

/// How many of a step's own words are in the act. Used by `check`.
pub fn covered(step_text: &str, act_words: &[String]) -> (usize, usize) {
    let key = content_words(step_text);
    let hit = key
        .iter()
        .filter(|k| act_words.iter().any(|a| a == *k || (a.len() >= 4 && k.len() >= 4 && (a.starts_with(k.as_str()) || k.starts_with(a.as_str())))))
        .count();
    (hit, key.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_meet() {
        assert_eq!(stem("conditions"), stem("condition"));
        assert_eq!(stem("policies"), "policy");
        assert_eq!(stem("formulas"), stem("formula"));
        assert_eq!(stem("organizing"), stem("organize"));
        assert_eq!(stem("invoices"), stem("invoice"));
    }

    #[test]
    fn stop_words_and_short_words_are_out() {
        let w = content_words("The comm line is for a new post");
        assert!(w.contains(&"comm".to_string()));
        assert!(w.contains(&"line".to_string()));
        assert!(!w.contains(&"the".to_string()));
        assert!(!w.contains(&"a".to_string()));
    }

    #[test]
    fn invoice_maps_through_the_table() {
        let t = query_terms("send invoice");
        assert!(t.iter().any(|x| x.word == stem("invoice") && !x.expanded));
        assert!(t.iter().any(|x| x.word == stem("finance") && x.expanded));
        assert!(t.iter().any(|x| x.word == stem("accounts") && x.expanded));
    }

    #[test]
    fn coverage_counts_step_words() {
        let act = content_words("sent the invoice to the customer and recorded it");
        let (hit, total) = covered("Send the invoice to the customer.", &act);
        assert_eq!(total, 3);
        // invoice and customer match; send/sent does not
        assert_eq!(hit, 2);
    }

    #[test]
    fn the_stop_list_is_sorted_for_lookup() {
        let mut s = STOP.to_vec();
        s.sort();
        assert_eq!(s, STOP);
    }
}
