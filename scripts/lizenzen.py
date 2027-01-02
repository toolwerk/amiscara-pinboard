#!/usr/bin/env python3
"""Sammelt die Lizenztexte von allem, was im fertigen Programm steckt.

  scripts/lizenzen.py ZIELORDNER

Läuft beim Bauen des Images. Liest die Abhängigkeiten aus cargo metadata, dazu
Schrift, Symbole und CSS aus Toolwerk UI.
"""
import json, platform, shutil, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAMES = ("LICEN", "COPYING", "NOTICE", "UNLICENSE")


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    target = f"{platform.machine()}-unknown-linux-gnu"
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], cwd=ROOT))
    parts, seen = [], {}
    for p in sorted((p for p in meta["packages"] if p["source"]), key=lambda p: p["name"]):
        home = Path(p["manifest_path"]).parent
        texts = [f.read_text(errors="replace").strip() for f in sorted(home.iterdir()) if f.is_file() and f.name.upper().startswith(NAMES)]
        head = f"{p['name']} {p['version']}\nLizenz: {p['license']}\nQuelle: {p['repository'] or 'https://crates.io/crates/' + p['name']}"
        if p["authors"]: head += "\nVon: " + ", ".join(p["authors"])
        for t in texts:
            # Derselbe Text steht nur einmal da.
            head += f"\n\n(Text wie bei {seen[t]})" if t in seen else "\n\n" + t
            seen.setdefault(t, p["name"])
        parts.append(head)
    (out / "abhaengigkeiten.txt").write_text(("\n\n" + "=" * 78 + "\n\n").join(parts) + "\n")
    shutil.copy(ROOT / "LICENSE", out / "amiscara-pinboard.txt")
    dist = ROOT / ".toolwerk/dist"
    shutil.copy(dist / "fonts/ibm-plex-sans/OFL.txt", out / "ibm-plex-sans.txt")
    shutil.copy(dist / "LICENSE-lucide.txt", out / "lucide.txt")
    print(f"{len(parts)} Abhängigkeiten, Texte in {out}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
