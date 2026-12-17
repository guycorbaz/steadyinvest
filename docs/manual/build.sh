#!/usr/bin/env bash
# Builds the manuals into docs/manual/build and checks them.
#   docs/manual/build.sh <version> [date, as 2027-03-14]
# On Debian or Ubuntu: apt-get install latexmk texlive-xetex texlive-latex-extra \
#   texlive-fonts-recommended fonts-texgyre poppler-utils
set -euo pipefail
cd "$(dirname "$0")"
version=${1:?version}
day=${2:-$(date -u +%F)}
fail() { echo "FAILED: $1" >&2; exit 1; }
rm -rf build && mkdir build
printf '\\newcommand{\\siVersion}{%s}\n\\newcommand{\\siReleaseDate}{%s}\n' "$version" "$day" >build/version.tex
for manual in administrator-manual user-manual; do
  # TEXINPUTS: version.tex is in the build folder.
  TEXINPUTS=.:build: latexmk -xelatex -interaction=nonstopmode -halt-on-error -outdir=build \
    "$manual.tex" >"build/$manual.out.txt" 2>&1 || { tail -40 "build/$manual.out.txt"; fail "$manual"; }
  log=$(cat "build/$manual.log")
  [[ $log != *"Missing character"* ]] || fail "$manual: $(grep -m3 'Missing character' "build/$manual.log")"
  [[ $log != *undefined* ]] || fail "$manual: $(grep -m3 undefined "build/$manual.log")"
  text=$(pdftotext -layout "build/$manual.pdf" -)
  [[ $text == *"$version"* ]] || fail "$manual does not state its version"
  [[ ${text,,} != *kesh* ]] || fail "$manual names another product"
  mv "build/$manual.pdf" "build/steadyinvest-$version-$manual.pdf"
done
ls build/*.pdf
