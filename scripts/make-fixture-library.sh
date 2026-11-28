#!/bin/bash
# make-fixture-library.sh — make a tiny, SYNTHETIC library.db for the demo, using /usr/bin/sqlite3.
#
# It holds invented placeholder text only ("Sample issue, sample line") on the library pages the
# example cards cite. There is no policy text here. Use it to try the engine before you point it
# at your own library.
#
#   ./scripts/make-fixture-library.sh [output.db]     (default: examples/library.db)

set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="${1:-$here/../examples/library.db}"
rm -f "$out"

sqlite3 "$out" <<'SQL'
create table lib(book text, page int, section text, content text);
-- printed page 383 == library page 415 (the Management Series runs 32 pages behind in this demo)
insert into lib values('Management Series',415,'','383' || char(10) || 'Sample issue, sample line.' || char(10) || 'a produced sample');
-- printed page 384 == library page 416: the rule and the four steps the alpha card quotes
insert into lib values('Management Series',416,'','384' || char(10) || 'Sample rule line one.' || char(10) || 'Locate the sample record.' || char(10) || 'Sign the sample register.' || char(10) || 'File the sample copy.' || char(10) || 'Send the sample notice.');
-- the beta card: printed 380/381/382 == library 412/413/414
insert into lib values('Management Series',412,'','380' || char(10) || 'Sample finance step.');
insert into lib values('Management Series',413,'','381' || char(10) || 'Sample finance rule.');
insert into lib values('Management Series',414,'','382' || char(10) || 'Sample penalty line.');
SQL

echo "wrote $out (synthetic fixture; invented text only)"
