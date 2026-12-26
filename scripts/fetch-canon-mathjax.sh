#!/usr/bin/env bash
# Installs the pinned MathJax version for the canon comparison into
# corpus/canon/mathjax-env. Re-runs replace the environment wholesale.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node -e 'console.log(require("./corpus/canon/mathjax.json").version)')
dest=corpus/canon/mathjax-env
rm -rf "$dest"
mkdir -p "$dest"
cd "$dest"
npm init --yes >/dev/null
npm install --no-audit --no-fund --save-exact "mathjax@$version" >/dev/null
installed=$(node -e 'console.log(require("mathjax/package.json").version)')
[ "$installed" = "$version" ] || { echo "installed $installed, pinned $version"; exit 1; }
# The STIX Two Math font package, for the same-font conformance comparison
# (render-canon-mathjax.mjs --font mathjax-stix2).
npm install --no-audit --no-fund --save-exact "@mathjax/mathjax-stix2-font@$version" >/dev/null
fontinstalled=$(node -e 'console.log(require("@mathjax/mathjax-stix2-font/package.json").version)')
[ "$fontinstalled" = "$version" ] || { echo "installed font $fontinstalled, pinned $version"; exit 1; }
echo "mathjax $installed installed (fonts: mathjax-newcm, mathjax-stix2 $fontinstalled)"
