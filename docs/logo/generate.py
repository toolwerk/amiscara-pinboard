#!/usr/bin/env python3
"""Draws the logo as SVG: python3 docs/logo/generate.py"""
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


def small(t):
    """The same picture for 32 pixels and less: fewer, larger parts."""
    s = t["soft"]
    return tile(t, f"""  <rect x="130" y="196" width="220" height="632" rx="56" fill="{t['back']}" fill-opacity="{s[0] + .3:.2f}"/>
  <rect x="402" y="196" width="220" height="632" rx="56" fill="{t['back']}" fill-opacity="{s[0] + .3:.2f}"/>
  <rect x="674" y="196" width="220" height="632" rx="56" fill="{t['back']}" fill-opacity="{s[0] + .3:.2f}"/>
  <rect x="294" y="366" width="436" height="436" rx="64" fill="{t['front']}" stroke="{t['ink']}" stroke-width="44" transform="rotate(-7 512 584)"/>
{pin(t, 490, 380, 96)}""")


for name, draw in (("logo", b), ("logo-klein", small)):
    for theme, t in THEMES.items():
        (HERE / f"{name}-{theme}.svg").write_text(draw(t))
