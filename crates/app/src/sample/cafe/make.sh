#!/usr/bin/env bash
# Runs the tests of the café as the sample's pull request has it, and keeps what they said. That is
# what the sample hands in as evidence, so run this again whenever the café changes.
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -r before/. "$work"
cp -r after/. "$work"
(cd "$work" && node --test --test-reporter=junit) | sed -E "s#$work/##g; s# time=\"[0-9.]+\"##g; s# hostname=\"[^\"]*\"##g; /duration_ms/d" >tests.xml
echo "Kept in tests.xml: $(grep -c '<testcase' tests.xml) tests."
