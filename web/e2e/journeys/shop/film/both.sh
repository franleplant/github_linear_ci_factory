# The same scenes, on the shop as it is on the main branch and as this version makes it.
set -e
npm ci --silent --no-audit --no-fund
git fetch -q origin main
rm -rf /tmp/before out/film
git worktree prune
git worktree add -q --detach /tmp/before "${BEFORE:-FETCH_HEAD}"
node film/film.js /tmp/before before out/film
node film/film.js . after out/film
