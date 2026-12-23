#!/usr/bin/env bash
# Installs the web app's packages when they are missing or the list of them has changed.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/../web"
cmp -s package-lock.json node_modules/.installed && exit 0
npm ci --silent
cp package-lock.json node_modules/.installed
