#!/bin/sh
# Render every design-canvas artboard in headless Chrome and report clipped text, colliding text
# and unfilled {{holes}}. Usage: sh run.sh <folder with *.dc.html and the canvas runtime as support.js>
# Get the files with the claude-artifacts tools: list_files / read_file on the canvas, saving
# artifact-type/dc-runtime.js as support.js next to the artboards.

SRC=$(cd "$1" && (pwd -W 2>/dev/null || pwd)); HERE=$(cd "$(dirname "$0")" && pwd)
CHROME=${CHROME:-"/c/Program Files/Google/Chrome/Application/chrome.exe"}
OUT="$SRC/.check"; rm -rf "$OUT"; mkdir -p "$OUT"; cp "$SRC/support.js" "$HERE/check.js" "$OUT/"
for f in "$SRC"/*.dc.html; do sed 's#</body>#<script src="./check.js"></script></body>#' "$f" > "$OUT/$(basename "$f")"; done
one() {
  prof="$OUT/profile-$$-$1"
  timeout 120 "$CHROME" --headless=new --disable-gpu --no-first-run --user-data-dir="$prof" --allow-file-access-from-files \
    --window-size=1700,1400 --virtual-time-budget=9000 --dump-dom "file:///$OUT/$1" 2>/dev/null \
    | grep -o '<pre id="__layout">.*</pre>' | sed 's/<[^>]*>//g; s/&lt;/</g; s/&gt;/>/g; s/&amp;/\&/g; s/&quot;/"/g' | sed "s|^|$1 |"
  rm -rf "$prof"
}
cd "$OUT"; n=0
for f in *.dc.html; do one "$f" >> "$OUT/report.txt" & n=$((n+1)); [ $((n % 6)) -eq 0 ] && wait; done; wait
grep -v '"clipped":\[\],"overlap":\[\],"truncated":\[\],"holes":\[\]' "$OUT/report.txt" || echo "No layout problems found."
echo "Checked $(wc -l < "$OUT/report.txt") artboards."
