#!/bin/sh
# Makes mission-editor.pdf from the design page: Markdown to HTML with the docs' own
# Python packages, HTML to PDF with a headless Chrome.
set -eu
cd "$(dirname "$0")/../../docs/specification/design"
tmp=$(mktemp -d)
../../../.venv/bin/python - "$tmp/p.html" "file://$PWD/" <<'P'
import sys, re, markdown
s = open("mission-editor.md").read()
# Links to other pages of the site lead nowhere in a PDF: their words stay.
s = re.sub(r"(?<!!)\[([^\]]+)\]\((?!#)[^)]*\)", r"\1", s).replace("](mission-editor/", "](" + sys.argv[2] + "mission-editor/")
body = markdown.markdown(s, extensions=["tables", "admonition", "fenced_code", "attr_list", "toc"], extension_configs={"toc": {"toc_depth": "2-3"}})
css = """@page{size:A4;margin:17mm 15mm 18mm;@bottom-right{content:counter(page);font:9pt Helvetica}@bottom-left{content:"OpenInterceptor - Mission editor - design";font:8pt Helvetica;color:#777}}
body{font:10pt/1.45 Helvetica,Arial,sans-serif;color:#1a1c28}h1{font-size:25pt;border-bottom:3px solid #b98d2c;padding-bottom:6px}h2{font-size:16pt;margin-top:26px;color:#7a1f18;break-after:avoid}h3{font-size:12pt;break-after:avoid}
img{width:100%;margin:4px 0;display:block}p:has(img){break-inside:avoid}table{border-collapse:collapse;width:100%;font-size:8.6pt;margin:8px 0}th{background:#1c2140;color:#fff;text-align:left}td,th{border:1px solid #c9c4b4;padding:3px 6px;vertical-align:top}
p:has(>strong:only-child){break-after:avoid}tr{break-inside:avoid}thead{display:table-header-group}code{font:8.2pt Menlo,monospace;background:#f3efe4;overflow-wrap:anywhere}td:first-child code{overflow-wrap:break-word}pre{background:#f3efe4;padding:9px;break-inside:avoid;white-space:pre-wrap}pre code{background:none}
.admonition{border-left:4px solid #b98d2c;background:#fbf6e8;padding:4px 12px}.admonition-title{font-weight:bold}"""
open(sys.argv[1], "w").write(f'<!doctype html><html lang="en"><meta charset="utf-8"><title>Mission editor - design</title><style>{css}</style><body>{body}</body></html>')
P
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless --disable-gpu --user-data-dir="$tmp/u" --allow-file-access-from-files --no-pdf-header-footer --print-to-pdf="$PWD/mission-editor.pdf" "file://$tmp/p.html" 2>/dev/null
rm -rf "$tmp"
