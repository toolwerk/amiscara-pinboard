#!/usr/bin/env python3
"""Draws the logo drafts as SVG: python3 docs/logo/generate.py"""
from pathlib import Path

HERE = Path(__file__).parent
THEMES = {
    "dunkel": dict(bg=("#13294F", "#070F22"), back="#3F7BE0", mid="#4F8CF0", front="#2F6FE0", ink="#F4F8FF", soft=(.26, .42, .95), pin="#FF9F0A", line="#F4F8FF"),
    "hell": dict(bg=("#F2F7FF", "#C9DCF8"), back="#3F7BE0", mid="#3F7BE0", front="#2260CC", ink="#FFFFFF", soft=(.26, .46, .96), pin="#F28C00", line="#FFFFFF"),
}


def tile(t, body):
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{t['bg'][0]}"/><stop offset="1" stop-color="{t['bg'][1]}"/></linearGradient></defs>
  <rect x="32" y="32" width="960" height="960" rx="216" fill="url(#bg)"/>
{body}
</svg>
"""


def pin(t, x, y, r=54):
    return f'  <circle cx="{x}" cy="{y}" r="{r}" fill="{t["pin"]}"/>\n  <circle cx="{x - r * .3:.0f}" cy="{y - r * .3:.0f}" r="{r * .28:.0f}" fill="#FFFFFF" fill-opacity="0.55"/>'


def a(t):
    """Notes in a stack, the front one pinned and done."""
    s = t["soft"]
    return tile(t, f"""  <rect x="296" y="236" width="500" height="500" rx="64" fill="{t['back']}" fill-opacity="{s[0]}" transform="rotate(14 546 486)"/>
  <rect x="272" y="262" width="500" height="500" rx="64" fill="{t['mid']}" fill-opacity="{s[1]}" transform="rotate(5 522 512)"/>
  <rect x="240" y="288" width="520" height="520" rx="64" fill="{t['front']}" fill-opacity="{s[2]}" transform="rotate(-4 500 548)"/>
  <path d="M384 566 L470 652 L630 474" fill="none" stroke="{t['ink']}" stroke-width="58" stroke-linecap="round" stroke-linejoin="round"/>
{pin(t, 482, 300)}""")


def b(t):
    """Three columns, one loose note pinned across them."""
    s = t["soft"]
    return tile(t, f"""  <rect x="176" y="236" width="200" height="552" rx="52" fill="{t['back']}" fill-opacity="{s[0]}"/>
  <rect x="412" y="236" width="200" height="552" rx="52" fill="{t['back']}" fill-opacity="{s[0]}"/>
  <rect x="648" y="236" width="200" height="552" rx="52" fill="{t['back']}" fill-opacity="{s[0]}"/>
  <rect x="206" y="268" width="140" height="128" rx="28" fill="{t['mid']}" fill-opacity="{s[1] + .2:.2f}"/>
  <rect x="206" y="424" width="140" height="128" rx="28" fill="{t['mid']}" fill-opacity="{s[1] + .2:.2f}"/>
  <rect x="678" y="268" width="140" height="128" rx="28" fill="{t['mid']}" fill-opacity="{s[1] + .2:.2f}"/>
  <g transform="rotate(-7 540 560)">
    <rect x="386" y="406" width="308" height="308" rx="48" fill="{t['front']}"/>
    <rect x="446" y="540" width="188" height="36" rx="18" fill="{t['ink']}"/>
    <rect x="446" y="612" width="118" height="36" rx="18" fill="{t['ink']}" fill-opacity="0.7"/>
  </g>
{pin(t, 522, 424, 50)}""")


def c(t):
    """A note that is a board: columns inside, a folded corner."""
    s = t["soft"]
    return tile(t, f"""  <rect x="300" y="226" width="520" height="520" rx="64" fill="{t['back']}" fill-opacity="{s[1]}" transform="rotate(9 560 486)"/>
  <path d="M288 264 H720 A64 64 0 0 1 784 328 V640 L632 792 H288 A64 64 0 0 1 224 728 V328 A64 64 0 0 1 288 264 Z" fill="{t['front']}"/>
  <path d="M784 640 H696 A64 64 0 0 0 632 704 V792 Z" fill="{t['ink']}" fill-opacity="0.45"/>
  <rect x="308" y="424" width="104" height="268" rx="34" fill="{t['ink']}"/>
  <rect x="452" y="424" width="104" height="180" rx="34" fill="{t['ink']}"/>
  <rect x="596" y="424" width="104" height="104" rx="34" fill="{t['ink']}"/>
{pin(t, 504, 288)}""")


for name, draw in (("a-angeheftet", a), ("b-spalten", b), ("c-zettel-ist-board", c)):
    for theme, t in THEMES.items():
        (HERE / f"{name}-{theme}.svg").write_text(draw(t))
