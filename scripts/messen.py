#!/usr/bin/env python3
"""Misst, wie sich das Pinboard mit vielen Zetteln anfühlt.

  cargo build --release
  scripts/messen.py 500 2000 5000

Braucht: pip install playwright, playwright install chromium. Legt alles in
einem Ordner an, der danach verschwindet. Die Zeiten gelten für Chromium ohne
Grafikkarte, zum Vergleichen vor und nach einer Änderung auf demselben Rechner.
"""
import os, random, subprocess, sys, tempfile, time
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
B, PW = "http://127.0.0.1:8096", "ein-langes-passwort"
FRAME = "()=>new Promise(r=>requestAnimationFrame(()=>setTimeout(r)))"
# Zählt, wie lange die Seite nicht reagiert, und misst einzelne Bilder.
WATCH = """window.slow=[];new PerformanceObserver(l=>l.getEntries().forEach(e=>slow.push(e.duration))).observe({type:'longtask',buffered:true});
window.frames1=async(f,n)=>{const v=[];let t=performance.now();for(let i=0;i<n;i++){f(i);await new Promise(r=>requestAnimationFrame(()=>setTimeout(r)));const u=performance.now();v.push(u-t);t=u}return Math.round(v.sort((a,b)=>a-b)[n>>1])}"""
SEEN = "()=>{for(const e of document.querySelectorAll('.pb-note')){const r=e.getBoundingClientRect();if(r.top>100&&r.top<650&&r.left>300&&r.right<1350)return [r.left+60,r.top+12]}}"


def api(c, op, **a):
    r = c.request.post(f"{B}/api/v1/{op}", data=a, headers={"Origin": B})
    assert r.ok, (op, r.text())
    return r.json()


def fill(c, many):
    random.seed(1)
    board = api(c, "board_create", title="Groß")["id"]
    columns, loose = [x["title"] for x in api(c, "board_get", board=board)["columns"]], []
    for i in range(many):
        k = {"column": columns[i % 3]} if i % 2 else {"x": 900 + i // 2 % 50 * 260, "y": 60 + i // 100 * 210}
        if i % 5 == 0: k["due"] = f"2027-02-{1 + i % 28:02}"
        if i % 6 == 0: k["assignee"] = "ich"
        n = api(c, "note_create", board=board, title=f"Zettel Nummer {i}", color=random.choice(["yellow", "blue", "green", "pink", "white"]), tags=random.sample(["Einkauf", "Außen", "Technik", "Eilig"], i % 3),
                body="Ein paar Worte zum Vorgang. " * random.randint(0, 12) + ("\n\n- [x] eins\n- [ ] zwei" if i % 4 == 0 else ""), **k)["id"]
        if not i % 2: loose.append(n)
    for a, b in zip(loose, loose[1:min(300, many // 10) + 1]): api(c, "arrow_create", **{"from": a, "to": b})
    return board


def measure(b, many):
    with tempfile.TemporaryDirectory() as data:
        server = subprocess.Popen([ROOT / "target/release/pinboard", "serve"], env={**os.environ, "PINBOARD_DATA": data, "PINBOARD_LISTEN": "127.0.0.1:8096", "PINBOARD_LOG": "error", "PINBOARD_PUBLIC_URL": ""})
        try:
            time.sleep(1.5)
            c = b.new_context(viewport={"width": 1360, "height": 850}, locale="de-DE")
            assert c.request.post(f"{B}/api/setup", data={"name": "Alex Beispiel", "email": "alex@example.org", "password": PW}, headers={"Origin": B}).ok
            board, out = fill(c, many), {}
            times = []
            for _ in range(5): t = time.time(); full = api(c, "board_get", board=board); times.append(time.time() - t)
            out["Antwort des Servers"] = round(sorted(times)[2] * 1000)
            g = c.new_page(); g.add_init_script(WATCH)
            sizes = []; g.on("response", lambda r: "board_get" in r.url and sizes.append(int(r.header_value("content-length") or 0)))

            def busy(wait=2500):
                g.wait_for_timeout(wait)
                return round(g.evaluate("()=>slow.splice(0).reduce((a,b)=>a+b,0)"))
            t = time.time(); g.goto(f"{B}/board/{board}"); g.wait_for_selector(".pb-note", timeout=120_000); g.evaluate(FRAME)
            out["Öffnen"] = round((time.time() - t) * 1000); busy()
            out["Verschieben je Bild"] = g.evaluate("()=>{const s=document.querySelector('.pb-surface');return frames1(i=>s.scrollBy(40,12),40)}")
            out["Zoomen je Bild"] = g.evaluate("()=>{const s=document.querySelector('.pb-surface');return frames1(i=>s.dispatchEvent(new WheelEvent('wheel',{deltaY:i<8?20:-20,ctrlKey:true,bubbles:true,cancelable:true,clientX:600,clientY:400})),16)}")
            g.evaluate("localStorage.setItem('pinboard.zoom',100)"); g.reload(); g.wait_for_selector(".pb-note", timeout=120_000); busy()
            x, y = g.evaluate(SEEN)
            g.mouse.move(x, y); g.mouse.down(); g.mouse.move(x + 20, y + 10); g.evaluate(FRAME)
            t = time.time()
            for i in range(30): g.mouse.move(x + 20 + i * 4, y + 10 + i * 2)
            out["Zettel ziehen je Schritt"] = round((time.time() - t) * 1000 / 30); busy(500)
            g.mouse.up(); out["Loslassen"] = busy()
            g.get_by_role("button", name="Filtern").click(); g.locator(".pb-filter-row", has_text="Eilig").locator("input").click(); out["Filtern"] = busy()
            g.locator(".pb-filter-row", has_text="Eilig").locator("input").click(); g.keyboard.press("Escape"); busy()
            api(c, "note_update", note=full["notes"][3]["id"], title="Neuer Titel"); out["Änderung von anderen"] = busy()
            out["Übertragen in KB"] = round(sizes[0] / 1000)
            return out
        finally:
            server.terminate(); server.wait()


if __name__ == "__main__":
    with sync_playwright() as p:
        b = p.chromium.launch()
        table = {n: measure(b, n) for n in map(int, sys.argv[1:] or ["500", "2000", "5000"])}
    print(f"{'Zeiten in ms':<28}" + "".join(f"{n:>8}" for n in table))
    for row in next(iter(table.values())): print(f"{row:<28}" + "".join(f"{v[row]:>8}" for v in table.values()))
