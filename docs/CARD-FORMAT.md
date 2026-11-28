# POLICY CARD: one file per LRH issue, written from the page
Path: <cards>/vol<N>/<first printed page, 4 digits>-<kebab title, max 60 chars>.json (`<cards>` is the folder set by `POLICY_CARDS`, default `./cards`)
Valid JSON, UTF-8. Every quote is VERBATIM from the user's own library.db (the reader copies it from the query output, never from memory), with its printed page. If a thing is not on the page it is not in the card.
{
 "issue": {"kind": "HCO PL | LRH ED | other as printed", "date": "as printed", "issue_no": "I/II/... or null", "revised": "as printed or null",
           "title": "as printed", "series": ["as printed, e.g. ADMIN KNOW-HOW SERIES 38"], "vol": 0, "printed_pages": [246, 256], "library_pages": [1014, 1024],
           "refs": ["issues it names as references, as printed"]},
 "one_line": "OUR words, max 25 words: what this issue is for",
 "applies_to": ["posts or situations it governs, in the issue's own words where it gives them"],
 "definitions": [{"term": "...", "text": "verbatim", "page": 247}],
 "rules": [{"id": "r1", "when": "the situation, OUR words, concrete", "who": "the post or person, as the issue names it", "must": "do | never | always",
            "text": "verbatim line", "page": 248}],
 "procedures": [{"name": "as printed or our short name", "steps": [{"n": 1, "text": "verbatim", "page": 390}], "end": "verbatim end condition or null"}],
 "products_and_stats": [{"post": "...", "product": "verbatim", "stat": "verbatim or null", "page": 247}],
 "penalties_or_ethics": [{"text": "verbatim", "page": 0}],
 "program_ideas": [{"name": "kebab-case from the issue's own title", "input": "what a plain program would be given", "output": "what it would answer or do",
                    "check": "the yes/no test a program can run with no AI, or null if none"}]
}
Rules for the reader: every numbered formula, checklist and list of steps on the pages becomes a procedure, complete, no step dropped. A rule is a line that tells someone to do or not do something. Keep "when" concrete (a thing that happens in an org). Do not interpret, soften or merge lines. Skip nothing because it looks dated. Page images with no text: note them in the reader's report, do not guess.
