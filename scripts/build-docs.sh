#!/usr/bin/env bash
set -euo pipefail

# Rebuild the ultrasound documentation bundle:
#   - run the UPV digital twin and write out/us-suite/* plus us-lab.html
#   - copy the standalone interactive lab to docs/us-lab.html
#   - render the HTML documents to PDF with WeasyPrint
#
# Usage:
#   ./scripts/build-docs.sh
#   WEASYPRINT=/path/to/weasyprint ./scripts/build-docs.sh
#
# Requires WeasyPrint (pip install weasyprint; system Pango/Cairo libraries).

cd "$(dirname "$0")/.."

echo "== ultrasound digital-twin suite =="
cargo run -q -p granite-sim --bin granite-twin -- us-suite --out out/us-suite
cp out/us-suite/us-lab.html docs/us-lab.html
cp out/us-suite/us-lab3d.html docs/us-lab3d.html

if [[ -n "${WEASYPRINT:-}" ]]; then
  WP="$WEASYPRINT"
elif command -v weasyprint >/dev/null 2>&1; then
  WP="weasyprint"
elif python3 -c 'import weasyprint' >/dev/null 2>&1; then
  WP="python3 -m weasyprint"
else
  echo "weasyprint not found: install it (pip install weasyprint) or set WEASYPRINT=/path/to/weasyprint" >&2
  exit 1
fi

echo "== PDFs =="
$WP --base-url docs docs/report-ultrasound.html docs/report-ultrasound.pdf
$WP --base-url docs docs/zapiska-ultrasound.html docs/zapiska-ultrasound.pdf

echo "built: docs/us-lab.html, docs/us-lab3d.html, docs/report-ultrasound.pdf, docs/zapiska-ultrasound.pdf"
