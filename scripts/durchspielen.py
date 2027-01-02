#!/usr/bin/env python3
"""Spielt die Oberfläche in echten Browsern durch: Chromium, Firefox und WebKit.

  cargo build
  scripts/durchspielen.py                 # alle drei
  scripts/durchspielen.py firefox         # nur einer
  scripts/durchspielen.py --bilder ORDNER # legt je Schritt ein Bild ab

Braucht: pip install playwright, playwright install chromium firefox webkit.
WebKit ist der Unterbau von Safari, ersetzt aber keinen Test auf einem Mac.
Jeder Schritt prüft, was danach wirklich auf dem Board steht. Auch ein Fehler
in der Konsole des Browsers gilt als Fehler.
"""
import argparse, datetime, os, re, sqlite3, subprocess, sys, tempfile, time, traceback
from pathlib import Path

from playwright.sync_api import sync_playwright

import nachbau

ROOT = Path(__file__).resolve().parent.parent
B, PW = "http://localhost:8095", "ein-langes-passwort"
STEPS = []


def step(f):
    STEPS.append(f)
    return f


def day(plus): return (datetime.date.today() + datetime.timedelta(plus)).isoformat()


class Play:
    def __init__(self, browser, name, pictures):
        self.b, self.name, self.pictures, self.problems = browser, name, pictures, []
        self.c = self.context()
        self.g = self.page(self.c)

    def context(self, **k):
        return self.b.new_context(**{"viewport": {"width": 1400, "height": 860}, "locale": "de-DE", "reduced_motion": "reduce", **k})

    def page(self, c):
        g = c.new_page()
        g.set_default_timeout(8000)
        # Was beim Verlassen der Seite abbricht, ist kein Fehler. WebKit nennt es
        # „access control checks“.
        say = lambda text: "/api/live" in text or ("access control checks" in text and "/api/" in text) or self.problems.append(text)
        g.on("console", lambda m: m.type == "error" and say(m.text))
        g.on("pageerror", lambda e: say(str(e)))
        return g

    def api(self, op, who=None, lang="de", **a):
        r = (who or self.c).request.post(f"{B}/api/v1/{op}", data=a, headers={"Origin": B, "Accept-Language": lang})
        assert r.ok, (op, r.text())
        return r.json()

    def board(self, title, **k): return self.api("board_create", title=title, **k)["id"]
    def note(self, board, title, **k): return self.api("note_create", board=board, title=title, **k)["id"]
    def see(self, note): return self.api("note_get", note=note)

    def open(self, board, wait=".pb-note"):
        self.g.goto(f"{B}/board/{board}")
        self.g.wait_for_selector(wait, state="attached")
        self.g.evaluate("document.fonts.ready.then(()=>1)")
        self.g.wait_for_timeout(250)

    def el(self, title): return self.g.locator(".pb-note", has=self.g.locator("h3", has_text=title)).first

    def drag(self, start, end, steps=6, page=None):
        m = (page or self.g).mouse
        m.move(*start); m.down(); m.move((start[0] + end[0]) / 2, (start[1] + end[1]) / 2, steps=steps); m.move(*end, steps=steps); m.up()

    def middle(self, locator, dx=.5, dy=.5):
        r = locator.bounding_box()
        return r["x"] + r["width"] * dx, r["y"] + r["height"] * dy

    def until(self, check, what, seconds=5):
        end = time.time() + seconds
        while not check():
            assert time.time() < end, what
            self.g.wait_for_timeout(80)

    def options(self, name):
        self.g.get_by_label("Board-Optionen").click()
        self.g.locator(".pb-menu").get_by_role("menuitem", name=name).first.click()


@step
def einrichten(p):
    g = p.g
    g.goto(B); g.wait_for_selector("#name")
    g.fill("#name", "Alex Beispiel"); g.fill("#email", "alex@example.org"); g.fill("#password", PW); g.keyboard.press("Enter")
    g.wait_for_selector(".pb-surface")
    p.api("account_create", kind="person", name="Berta Beispiel", email="berta@example.org", password=PW)


@step
def zettel_anlegen_und_bearbeiten(p):
    g, b = p.g, p.board("Zettel")
    p.open(b, ".pb-surface")
    g.locator(".pb-surface").dblclick(position={"x": 900, "y": 500})
    g.wait_for_selector(".pb-title"); g.fill(".pb-title", "Dachpappe besorgen"); g.keyboard.press("Tab")
    p.until(lambda: p.api("board_get", board=b)["notes"][0]["title"] == "Dachpappe besorgen", "Titel nicht gespeichert")
    g.get_by_role("button", name="Text").first.click(); g.fill(".pb-area", "- [ ] eins\n- [x] zwei"); g.get_by_role("button", name="Speichern", exact=True).click()
    g.locator(".pb-body input[type=checkbox]").first.click()
    n = p.api("board_get", board=b)["notes"][0]["id"]
    p.until(lambda: p.see(n)["checklist"] == {"done": 2, "total": 2}, "Häkchen im Text nicht gespeichert")
    g.keyboard.press("Escape"); g.wait_for_selector("dialog[open]", state="detached")


@step
def zettel_ziehen(p):
    b = p.board("Ziehen")
    a, k = p.note(b, "Frei", x=900, y=80), p.note(b, "Spalte", column="Offen")
    p.note(b, "Zweiter", column="Offen")
    p.open(b)
    s = p.middle(p.el("Frei"), .3, .2); p.drag(s, (s[0] - 60, s[1] + 260))
    p.until(lambda: p.see(a)["x"] != 900, "nicht verschoben")
    n = p.see(a); assert abs(n["x"] - 840) < 4 and abs(n["y"] - 340) < 4, ("falscher Platz", n["x"], n["y"])
    p.g.wait_for_timeout(200)
    p.drag(p.middle(p.el("Frei"), .3, .2), p.middle(p.el("Spalte"), .5, .2))
    col = p.see(k)["column_id"]
    p.until(lambda: p.see(a)["column_id"] == col, "nicht in der Spalte")
    assert [n["title"] for n in p.api("board_get", board=b)["notes"] if n["column_id"] == col] == ["Frei", "Spalte", "Zweiter"]
    # Schnell und weit, bevor das erste Ereignis beim Zettel ist.
    p.g.wait_for_timeout(200); m = p.g.mouse
    m.move(*p.middle(p.el("Frei"), .3, .2)); m.down(); m.move(1150, 620); m.up()
    p.until(lambda: p.see(a)["column_id"] is None, "schnelles Ziehen verloren")
    p.until(lambda: p.g.locator(".is-drag").count() == 0, "Zettel hängt an der Maus"); assert p.g.locator("dialog[open]").count() == 0, "Ziehen öffnet den Zettel"
    p.g.get_by_role("button", name="Rückgängig").last.click()
    p.until(lambda: p.see(a)["column_id"] == col, "nicht zurückgenommen")


@step
def tafel_schieben_und_zoomen(p):
    g, b = p.g, p.board("Zoom")
    p.note(b, "Anker", x=900, y=200); p.open(b)
    at = lambda: p.middle(p.el("Anker"))
    x = at(); p.drag((1000, 650), (900, 560)); y = at()
    assert abs(y[0] - x[0] + 100) < 4 and abs(y[1] - x[1] + 90) < 4, ("Tafel folgt der Maus nicht", x, y)
    x = at(); g.mouse.move(*x); g.keyboard.down("Control"); g.mouse.wheel(0, -60); g.keyboard.up("Control"); g.wait_for_timeout(300); y = at()
    percent = int(g.locator(".pb-zoom").inner_text().split()[0])
    assert percent > 105, ("kein Zoom", percent)
    assert abs(x[0] - y[0]) < 6 and abs(x[1] - y[1]) < 6, ("Zettel unter der Maus wandert", x, y)
    g.get_by_label("Zoom wählen").click(); g.get_by_role("menuitem", name="Alles zeigen").click(); g.wait_for_timeout(200)
    g.get_by_label("Zoom wählen").click(); g.locator(".pb-menu button", has_text="100 %").first.click()


@step
def pfeile_und_bereiche(p):
    g, b = p.g, p.board("Pfeile", arrangement="free")
    a, z = p.note(b, "Von", x=60, y=120), p.note(b, "Nach", x=520, y=300)
    p.open(b)
    p.el("Von").hover(); g.wait_for_timeout(250)
    p.drag(p.middle(p.el("Von").locator(".pb-port")), p.middle(p.el("Nach")))
    p.until(lambda: len(p.api("board_get", board=b)["arrows"]) == 1, "kein Pfeil")
    g.wait_for_selector(".pb-line", state="attached")
    d = g.locator(".pb-line").get_attribute("d"); p.drag(p.middle(p.el("Nach"), .3, .3), (700, 600)); g.wait_for_timeout(500)
    assert g.locator(".pb-line").get_attribute("d") != d, "Pfeil folgt nicht"
    g.locator(".pb-arrow").click(force=True); g.get_by_role("menuitem", name="Beschriften").click(); g.fill("#ask", "danach"); g.keyboard.press("Enter"); g.wait_for_selector(".pb-arrow:has-text('danach')")
    p.api("area_create", board=b, title="Feld", x=20, y=60, w=340, h=260); g.wait_for_selector(".pb-zone")
    g.wait_for_timeout(300); s = p.middle(g.locator(".pb-zone-head"), .5, .5); p.drag(s, (s[0] + 60, s[1] + 40))
    p.until(lambda: abs(p.see(a)["x"] - 120) < 4, "Inhalt des Bereichs bleibt zurück")
    w = p.api("board_get", board=b)["areas"][0]["w"]; g.wait_for_timeout(300); s = p.middle(g.locator(".pb-zone-grip")); p.drag(s, (s[0] + 50, s[1] + 50))
    p.until(lambda: p.api("board_get", board=b)["areas"][0]["w"] > w + 40, "Bereich wird nicht größer")


@step
def auswaehlen_und_filtern(p):
    g, b = p.g, p.board("Viele")
    for i in range(6): p.note(b, f"Zettel {i}", column="Offen", tags=["Außen"] if i % 2 else [])
    p.open(b)
    for i in (0, 1, 2): p.el(f"Zettel {i}").click(modifiers=["Control"])
    g.wait_for_selector(".pb-pick-bar"); assert g.locator(".pb-note.is-picked").count() == 3
    g.keyboard.press("Escape"); g.wait_for_selector(".pb-pick-bar", state="detached")
    g.get_by_role("button", name="Filtern").click(); g.locator(".pb-filter-row", has_text="Außen").locator("input").check(); g.keyboard.press("Escape"); g.wait_for_timeout(150)
    assert g.locator(".pb-note").count() == 3
    g.get_by_title("Filter aufheben").click(); assert g.locator(".pb-note").count() == 6
    r = g.locator(".pb-col").first.bounding_box(); g.keyboard.down("Shift"); p.drag((r["x"] + 1000, r["y"] + 500), (r["x"] - 5, r["y"] + 60)); g.keyboard.up("Shift"); g.wait_for_timeout(200)
    assert g.locator(".pb-note.is-picked").count() >= 3, "Rahmen wählt nichts aus"
    g.keyboard.press("Escape")


@step
def tasten_und_suchfeld(p):
    g, b = p.g, p.board("Tasten")
    p.note(b, "Lampe tauschen", column="Offen"); p.open(b)
    g.keyboard.press("Control+k"); g.keyboard.type("neu Popcorn kaufen morgen #Technik"); g.wait_for_selector("#results [aria-selected=true]"); g.keyboard.press("Enter")
    def made(): return next((n for n in p.api("board_get", board=b)["notes"] if n["title"] == "Popcorn kaufen"), None)
    p.until(made, "Suchfeld legt nichts an"); assert made()["due"] == day(1) and made()["tags"] == ["Technik"]
    g.keyboard.press("Escape"); g.keyboard.press("Escape"); g.evaluate("document.activeElement?.blur()")
    g.keyboard.press("n"); g.wait_for_timeout(200); g.keyboard.type("Mit der Taste"); g.keyboard.press("Enter")
    p.until(lambda: any(n["title"] == "Mit der Taste" for n in p.api("board_get", board=b)["notes"]), "Taste N legt nichts an")


@step
def dialoge(p):
    g, b = p.g, p.board("Dialoge")
    p.note(b, "Holz", column="Offen"); p.open(b)
    p.options("Regeln"); g.get_by_role("button", name="Regel anlegen").click(); g.select_option("#rule-when", "created"); g.fill("#rule-add", "Neu"); g.locator("dialog button[type=submit]").click(); g.wait_for_selector(".pb-rule"); g.keyboard.press("Escape")
    assert p.see(p.note(b, "Nagel", column="Offen"))["tags"] == ["Neu"]
    g.wait_for_timeout(200); g.get_by_role("button", name="Teilen").click(); g.select_option("[aria-label='Person oder Gruppe hinzufügen']", label="Berta Beispiel"); g.wait_for_selector("dialog .pb-row:has-text('Berta')"); g.keyboard.press("Escape")
    g.wait_for_timeout(200); g.get_by_role("button", name="Verlauf").last.click(); g.wait_for_selector(".pb-changes li"); g.keyboard.press("Escape")
    g.wait_for_timeout(200); p.options("Webhooks"); g.wait_for_selector("text=Noch keine Webhooks"); g.keyboard.press("Escape")
    g.wait_for_timeout(200); p.options("Abstimmen"); g.locator("dialog button[type=submit]").click(); g.wait_for_selector(".pb-votes"); g.locator("[data-more]").first.click(); g.wait_for_selector(".pb-votes-all")
    p.api("poll_end", board=b); p.api("poll_clear", board=b)


@step
def zettel_mit_board_loeschen(p):
    g, b = p.g, p.board("Eltern")
    p.board("Kind", parent=b); p.open(b)
    there = lambda: "Kind" in [x["title"] for x in p.api("board_list")["boards"]]
    def ask(button): p.el("Kind").locator(".pb-more").click(); g.get_by_role("menuitem", name="Löschen").click(); g.locator("dialog").get_by_role("button", name=button).click(); g.wait_for_selector(".pb-note", state="detached")
    def undo(): g.locator("#toasts").get_by_role("button", name="Rückgängig").click(); g.wait_for_selector(".pb-note"); g.wait_for_timeout(200)
    ask("Nur den Zettel"); assert there(); undo()
    ask("Mit Board löschen"); p.until(lambda: not there(), "Board bleibt stehen"); undo(); assert there()


@step
def praesentieren_und_drucken(p):
    g, b = p.g, p.board("Vorführen")
    for t, c in (("Eins", "Offen"), ("Zwei", "In Arbeit")): p.note(b, t, column=c)
    p.open(b)
    g.get_by_label("Präsentieren").click(); g.wait_for_selector(".pb-present"); g.keyboard.press("ArrowRight"); g.wait_for_timeout(300)
    assert "2 von 4" in g.locator(".pb-present").inner_text()
    r = g.locator(".pb-col").first.bounding_box(); assert r["height"] > 500, ("Spalte füllt das Bild nicht", r)
    g.keyboard.press("Escape"); g.wait_for_selector(".pb-present", state="detached"); g.wait_for_timeout(500)
    p.options("Drucken"); g.wait_for_selector(".pb-sheet .pb-note"); w, h = (g.locator(".pb-sheet").first.bounding_box()[k] for k in ("width", "height"))
    assert abs(w / h - 297 / 210) < .02, ("Blatt verzerrt", w, h)
    for kind, inside in (("cards", ".pb-cut article"), ("list", ".pb-item")): g.select_option("[data-key=kind]", kind); g.wait_for_selector(inside); assert g.locator(inside).count() == 2
    g.keyboard.press("Escape"); g.wait_for_selector(".pb-print", state="detached")


@step
def kalender(p):
    g, b = p.g, p.board("Termine")
    n = p.note(b, "Abgabe", due=day(0)); g.goto(B + "/kalender"); g.wait_for_selector(".pb-chip:has-text('Abgabe')"); g.wait_for_timeout(200)
    to = day(1) if g.locator(f"[data-day='{day(1)}']").count() else day(-1)
    p.drag(p.middle(g.locator(".pb-chip", has_text="Abgabe")), p.middle(g.locator(f"[data-day='{to}']"), .5, .6))
    p.until(lambda: p.see(n)["due"] == to, "Ziehen im Kalender ändert das Datum nicht")


@step
def uhrzeit_und_erinnerung(p):
    g, b = p.g, p.board("Uhrzeit")
    n = p.note(b, "Abholen", x=300, y=100); p.open(b); p.el("Abholen").click(); g.wait_for_selector(".pb-note-box")
    g.fill("input[aria-label=Fällig]", day(1)); g.locator("input[aria-label=Fällig]").dispatch_event("change"); g.wait_for_selector("[aria-label=Uhrzeit]")
    g.fill("[aria-label=Uhrzeit]", "15:30"); g.locator("[aria-label=Uhrzeit]").dispatch_event("change"); g.wait_for_selector("[aria-label=Erinnern]")
    g.select_option("[aria-label=Erinnern]", "30"); p.until(lambda: p.see(n)["remind"] == 30, "Erinnerung kommt nicht an")
    now = p.see(n); assert (now["due"], now["due_time"]) == (day(1), "15:30"), now
    g.keyboard.press("Escape"); g.wait_for_selector(".pb-meta:has-text('Morgen, 15:30')")
    g.keyboard.press("Control+k"); g.keyboard.type(f"{n} übermorgen um 9"); g.wait_for_selector("#results [aria-selected=true]:has-text('09:00')"); g.keyboard.press("Enter")
    p.until(lambda: (p.see(n)["due"], p.see(n)["due_time"]) == (day(2), "09:00"), "Suchfeld versteht die Uhrzeit nicht")
    # Was vor einer Minute fällig war, ist heute schon zu spät.
    p.api("note_update", note=n, due=day(0), time="00:00"); g.wait_for_selector(".pb-meta .is-late:has-text('überfällig, Heute, 00:00')")


@step
def verblassen(p):
    g, b = p.g, p.board("Liegt")
    for i, (title, k) in enumerate((("frisch", {}), ("alt", {}), ("uralt", {}), ("kommt noch", {"due": day(3)}))): p.note(b, title, x=80 + 280 * i, y=100, **k)
    db = sqlite3.connect(p.data / "pinboard.sqlite", timeout=5)
    for title, days in (("alt", 20), ("uralt", 200), ("kommt noch", 200)): db.execute("UPDATE notes SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?) WHERE title = ?", (f"-{days} days", title))
    db.commit(); db.close()
    p.open(b); assert g.locator("[data-age]").count() == 0
    g.click("[aria-label='Board-Optionen']"); g.click(".pb-menu button:has-text('Verblassen')"); g.select_option("[aria-label=Verblassen]", "14"); g.wait_for_selector("[data-age]"); g.keyboard.press("Escape")
    ages = [p.el(t).get_attribute("data-age") for t in ("frisch", "alt", "kommt noch")] + [g.locator(".pb-note", has_text="uralt").get_attribute("data-age")]
    assert ages == [None, "1", None, "3"], ages
    p.api("comment_add", note=next(n["id"] for n in p.api("board_get", board=b)["notes"] if n["title"] == "uralt"), body="lebt noch")
    p.until(lambda: g.locator("[data-age]").count() == 1, "Ein Kommentar frischt nicht auf")


@step
def kalender_abonnieren(p):
    g, b = p.g, p.board("Abo")
    p.note(b, "Zahnarzt", due=day(1) + " 10:15"); g.goto(B + "/kalender"); g.click("button:has-text('Abonnieren')")
    g.select_option("[aria-label='Was soll in den Kalender?']", b); g.click("button:has-text('Abo anlegen')"); g.wait_for_selector(".pb-secret")
    address = g.locator(".pb-secret").inner_text(); r = p.b.new_context().request.get(address)
    assert r.ok and "SUMMARY:Zahnarzt" in r.text() and r.headers["content-type"].startswith("text/calendar"), (address, r.status)
    g.click("[aria-label='Abo „Abo“ löschen']"); g.click(".btn-error"); g.wait_for_selector(".pb-feed", state="detached")
    assert p.b.new_context().request.get(address).status == 404, "Gelöschtes Abo gilt noch"


@step
def von_aussen_teilen(p):
    g, b = p.g, p.board("Ablage")
    png = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63f8cfc0000003010100c9fe92ef0000000049454e44ae426082")
    r = p.c.request.post(B + "/teilen", multipart={"title": "", "text": "Rezept für Sonntag\nhttps://example.org/suppe", "dateien": {"name": "suppe.png", "mimeType": "image/png", "buffer": png}}, max_redirects=0)
    assert r.status == 303, r.status
    g.goto(B + r.headers["location"]); g.wait_for_selector(".pb-shared"); assert g.input_value("#in-title") == "Rezept für Sonntag" and g.input_value("#in-body") == "https://example.org/suppe"
    g.select_option("#in-board", b); g.click("button:has-text('Zettel anlegen')"); g.wait_for_selector(".pb-note:has-text('Rezept')")
    p.until(lambda: p.api("board_get", board=b)["notes"][0]["cover"], "Das Bild fehlt")
    g.goto(f"{B}/teilen?url=https%3A%2F%2Fwww.example.org%2Fx&title=Ein%20Fund"); g.wait_for_selector("#in-title"); assert (g.input_value("#in-title"), g.input_value("#in-body"), g.input_value("#in-board")) == ("Ein Fund", "https://www.example.org/x", b)
    assert p.b.new_context().request.post(B + "/teilen", multipart={"title": "x"}, max_redirects=0).headers["location"] == "/anmelden"


@step
def mitmachen(p):
    g, b = p.g, p.board("Wunschbaum")
    p.api("area_create", board=b, title="Wünsche", x=900, y=40, w=560, h=420); p.open(b, ".pb-zone")
    g.click("button:has-text('Teilen')"); g.click("button:has-text('Mitmach-Link anlegen')"); g.fill("#el-title", "Was fehlt im Dorf?"); g.select_option("#el-where", label="Wünsche"); g.click("dialog button[type=submit]"); g.wait_for_selector(".pb-secret")
    address = g.locator(".pb-secret").inner_text(); g.keyboard.press("Escape"); g.wait_for_timeout(200); g.keyboard.press("Escape")
    c = p.context(viewport={"width": 390, "height": 760}, has_touch=True); m = p.page(c); m.goto(address)
    for text, name in (("Eine Bank\nam Weiher", "Maxi"), ("Quatsch", "")):
        m.fill("#text", text); m.fill("#name", name); m.click("button:has-text('Absenden')"); m.wait_for_selector("text=Danke, ist angekommen"); m.click("button:has-text('Noch einen')")
    assert m.evaluate("document.documentElement.scrollWidth") <= 390, "Seite breiter als das Handy"
    g.click("button:has-text('2 Beiträge warten')"); g.locator(".pb-entry", has_text="Eine Bank").locator("button:has-text('Freigeben')").click()
    p.until(lambda: len(p.api("board_get", board=b)["notes"]) == 1, "Freigeben legt keinen Zettel an"); n = p.api("board_get", board=b)["notes"][0]; assert n["title"] == "Eine Bank" and "Von Maxi" in n["body"] and 900 <= n["x"] < 1460, n
    g.locator(".pb-entry", has_text="Quatsch").locator("button:has-text('Ablehnen')").click(); g.wait_for_selector("text=Gerade wartet nichts"); g.keyboard.press("Escape"); g.wait_for_selector(".pb-waiting", state="detached")
    m.goto(address + "/aushang"); m.wait_for_selector(".pb-qr path"); c.close()


@step
def zeichnen(p):
    g, b = p.g, p.board("Skizze", arrangement="free")
    n = p.note(b, "Wichtig", x=300, y=150); p.api("area_create", board=b, title="Feld", x=40, y=300, w=260, h=240); p.open(b)
    strokes = lambda: p.api("board_get", board=b)["strokes"]
    g.keyboard.press("z"); g.wait_for_selector(".pb-ink-bar"); g.click(".pb-ink-color[data-ink=red]")
    r = p.el("Wichtig").bounding_box(); x, y, w, h = r["x"] - 15, r["y"] - 15, r["width"] + 30, r["height"] + 30
    g.mouse.move(x, y); g.mouse.down()
    for q in ((x + w, y), (x + w, y + h), (x, y + h), (x, y)): g.mouse.move(*q, steps=8)
    g.mouse.up(); p.until(lambda: len(strokes()) == 1, "Strich kommt nicht an"); s = strokes()[0]; assert s["color"] == "red" and len(s["points"]) < 40 and p.see(n)["x"] == 300, s
    g.wait_for_timeout(400); f = g.locator(".pb-zone").bounding_box(); p.drag((f["x"] + 60, f["y"] + 120), (f["x"] + 160, f["y"] + 150)); p.until(lambda: len(strokes()) == 2, "Zweiter Strich")
    g.click(".pb-ink-bar [aria-label=Rückgängig]"); p.until(lambda: len(strokes()) == 1, "Rückgängig beim Zeichnen")
    p.drag((f["x"] + 60, f["y"] + 120), (f["x"] + 160, f["y"] + 150)); p.until(lambda: len(strokes()) == 2, "Dritter Strich")
    g.click("button:has-text('Fertig')"); g.wait_for_selector(".pb-ink-bar", state="detached")
    was = next(s["x"] for s in strokes() if s["y"] > 320)
    g.wait_for_timeout(300); head = g.locator(".pb-zone-head").bounding_box(); p.drag((head["x"] + 60, head["y"] + 12), (head["x"] + 160, head["y"] + 12)); p.until(lambda: any(abs(s["x"] - was - 100) < 3 for s in strokes()), "Der Strich geht nicht mit dem Bereich")
    g.keyboard.press("z"); g.click("button:has-text('Radierer')"); p.drag((x + w / 2, y - 30), (x + w / 2, y + 30)); p.until(lambda: len(strokes()) == 1, "Radierer"); g.keyboard.press("Escape"); g.wait_for_selector(".pb-ink-bar", state="detached")
    p.el("Wichtig").click(); g.wait_for_selector(".pb-note-box"); g.keyboard.press("Escape")


@step
def zu_zweit(p):
    g, b = p.g, p.board("Gemeinsam")
    n = p.note(b, "Plan", x=900, y=100); p.api("member_set", board=b, account="Berta Beispiel", role="edit")
    c = p.context(); assert c.request.post(f"{B}/api/login", data={"email": "berta@example.org", "password": PW}, headers={"Origin": B}).ok
    q = p.page(c); q.goto(f"{B}/board/{b}"); q.wait_for_selector(".pb-note"); p.open(b); g.wait_for_timeout(600)
    q.mouse.move(700, 500); q.mouse.move(760, 540, steps=4); g.wait_for_selector(".pb-cursor:has-text('Berta')")
    p.api("note_update", who=c, note=n, title="Plan von Berta"); g.wait_for_selector("h3:has-text('Plan von Berta')")
    c.close(); g.wait_for_selector(".pb-cursor", state="detached")


@step
def dunkel_und_handy(p):
    g, b = p.g, p.board("Handy")
    n = p.note(b, "Unterwegs", column="Offen"); p.open(b)
    color = lambda: p.el("Unterwegs").evaluate("e => getComputedStyle(e).backgroundColor")
    light = color(); g.evaluate("window.pinboardLook.set({theme:'dark'})"); g.wait_for_timeout(150); assert color() != light, "Dunkel sieht aus wie hell"; g.evaluate("window.pinboardLook.set({theme:'light'})")
    c = p.context(viewport={"width": 390, "height": 800}, has_touch=True, storage_state=p.c.storage_state()); m = p.page(c)
    m.goto(f"{B}/board/{b}"); m.wait_for_selector(".is-narrow .pb-note"); m.locator(".pb-check").first.tap(); p.until(lambda: p.see(n)["done"], "Haken am Handy")
    wide = m.evaluate("document.documentElement.scrollWidth"); assert wide <= 390, ("Seite breiter als das Handy", wide)
    c.close()


@step
def ki_am_board(p):
    g, b = p.g, p.board("KI")
    n = p.note(b, "Zelt", body="Muss bis Mai stehen", x=300, y=200); p.open(b)
    g.goto(f"{B}/einstellungen/ki"); g.select_option("#ai-kind", "openai"); g.fill("#ai-url", "http://127.0.0.1:8392/v1"); g.fill("#ai-model", "klein"); g.click("button:has-text('Speichern')")
    g.click("button:has-text('Probe')"); g.wait_for_selector("text=Die KI antwortet.")
    p.open(b); assert not g.evaluate("document.body.innerText.includes('In Aufgaben zerlegen')")
    p.options("KI"); g.click("text=KI auf diesem Board erlauben"); p.until(lambda: p.api("board_get", board=b)["ai"]["on"], "KI nicht erlaubt"); g.wait_for_selector("dialog[open]", state="detached")
    p.el("Zelt").click(); g.click("button:has-text('In Aufgaben zerlegen')"); g.click("button:has-text('Vorschlag holen')"); g.wait_for_selector(".pb-ai-row")
    assert len(p.api("board_get", board=b)["notes"]) == 1, "Ein Vorschlag hängt schon am Board"
    g.locator(".pb-ai-row input[type=checkbox]").nth(1).uncheck(); g.locator(".pb-ai-row textarea").first.fill("Zelt mieten"); g.click("button:has-text('3 Zettel anlegen')")
    p.until(lambda: len(p.api("board_get", board=b)["notes"]) == 4, "Vorschläge nicht angelegt"); g.wait_for_selector("h3:has-text('Zelt mieten')")
    g.click("#toasts button:has-text('Rückgängig')"); p.until(lambda: len(p.api("board_get", board=b)["notes"]) == 1, "Ein Schritt zurück nimmt nicht alle")
    g.wait_for_timeout(300); p.el("Zelt").click(); g.click("button:has-text('In Aufgaben zerlegen')"); g.click("button:has-text('Vorschlag holen')"); g.click("button:has-text('Als Checkliste')"); p.until(lambda: p.see(n)["checklist"] == {"done": 0, "total": 4}, "Checkliste"); g.wait_for_selector("dialog[open]", state="detached")
    p.options("KI"); g.click("button:has-text('Aus einem Text')"); g.fill("#ai-text", "Protokoll vom Montag"); g.click("button:has-text('Vorschlag holen')"); g.select_option("#ai-where", label="Offen"); g.click("button:has-text('3 Zettel anlegen')")
    p.until(lambda: any("Werbung" in x["tags"] and x["column_id"] for x in p.api("board_get", board=b)["notes"]), "Zettel aus Text"); g.wait_for_selector("dialog[open]", state="detached")
    p.options("KI"); g.click("button:has-text('Board zusammenfassen')"); g.wait_for_selector("dialog strong:has-text('Dorffest')"); g.keyboard.press("Escape")


@step
def mail_ans_board(p):
    g, b = p.g, p.board("Post"); p.open(b, ".pb-surface")
    g.click("button:has-text('Teilen')"); g.click("button:has-text('Adresse anlegen')"); address = g.locator(".pb-secret:has-text('pinboard+')").inner_text(); g.keyboard.press("Escape")
    first = nachbau.Postfach.put(address, "alex@example.org", "WG: Angebot", "Zelt für 300 Euro"); p.api("mail_fetch"); g.wait_for_selector("h3:has-text('Angebot')")
    nachbau.Postfach.put(address, "alex@example.org", "AW: Angebot", "Nehmen wir", more=f"In-Reply-To: {first}\r\n"); nachbau.Postfach.put(address, "fremd@example.net", "Werbung", "Kauft!"); p.api("mail_fetch")
    n = p.api("board_get", board=b)["notes"][0]["id"]; p.until(lambda: p.see(n)["comment_list"], "Antwort wird kein Kommentar"); assert len(p.api("board_get", board=b)["notes"]) == 1
    p.until(lambda: p.api("mail_refused_list")["refused"], "Nichts abgewiesen"); g.goto(f"{B}/einstellungen/postfach"); g.wait_for_selector("text=Zu diesem Absender gibt es kein Konto")


@step
def aufraeumen(p):
    g, b = p.g, p.board("Unordnung", arrangement="free")
    ids = [p.note(b, f"Zettel {i}", x=200 + i * 31, y=120 + i * 23, color=["yellow", "pink"][i % 2]) for i in range(6)]; p.open(b)
    def apart():
        r = [p.el(f"Zettel {i}").bounding_box() for i in range(6)]
        return all(a["x"] + a["width"] <= c["x"] + 4 or c["x"] + c["width"] <= a["x"] + 4 or a["y"] + a["height"] <= c["y"] + 4 or c["y"] + c["height"] <= a["y"] + 4 for i, a in enumerate(r) for c in r[:i])
    assert not apart(); g.get_by_label("Aufräumen").click(); g.click(".pb-menu >> text=Nach Farbe"); p.until(apart, "Zettel liegen noch übereinander")
    x = {c: {p.see(n)["x"] for n in ids if p.see(n)["color"] == c} for c in ("yellow", "pink")}; assert not x["yellow"] & x["pink"], x
    g.click("#toasts button:has-text('Rückgängig')"); p.until(lambda: p.see(ids[5])["x"] == 355, "Ein Schritt zurück nimmt nicht alle")


@step
def zettel_auf_zwei_boards(p):
    g, a, b = p.g, p.board("Projekt"), p.board("Wochenplan")
    n = p.note(a, "Geteilt", column="Offen"); p.open(a); p.el("Geteilt").click(); g.click("button:has-text('Auf ein weiteres Board')")
    g.get_by_role("button", name="Hierhin: Wochenplan").click()
    p.until(lambda: p.see(n)["also"], "Hängt nicht auf dem anderen Board"); w = p.see(n)["also"][0]["note"]
    p.api("note_update", note=w, body="Von drüben"); g.keyboard.press("Escape"); p.open(a); p.el("Geteilt").click(); g.wait_for_selector(".pb-note-box :text('Von drüben')"); g.keyboard.press("Escape")
    p.open(b); p.el("Geteilt").locator(".pb-check").click(); p.until(lambda: p.see(n)["done"], "Haken kommt nicht an")


@step
def eigene_felder(p):
    g, b = p.g, p.board("Kosten"); n = p.note(b, "Miete", column="Offen"); p.open(b)
    p.options("Felder"); g.click("button:has-text('Feld anlegen')"); g.fill("#fd-name", "Betrag"); g.fill("#fd-unit", "€"); g.click("dialog button[type=submit]"); g.wait_for_selector("dialog .pb-row:has-text('Betrag')"); g.keyboard.press("Escape")
    g.wait_for_selector("dialog[open]", state="detached"); p.el("Miete").click(); g.fill(".pb-note-box [aria-label=Betrag]", "1.250,50"); g.keyboard.press("Tab")
    p.until(lambda: list(p.see(n)["fields"].values()) == [1250.5], "Betrag nicht gespeichert"); g.keyboard.press("Escape"); g.wait_for_selector(".pb-sums:has-text('1.250,50 €')"); g.wait_for_selector(".pb-sum:has-text('1.250,50 €')")


@step
def runde_mit_verdeckten_zetteln(p):
    g, b = p.g, p.board("Runde", arrangement="free"); p.api("member_set", board=b, account="Berta Beispiel", role="edit")
    c = p.context(); assert c.request.post(f"{B}/api/login", data={"email": "berta@example.org", "password": PW}, headers={"Origin": B}).ok
    q = p.page(c); p.open(b, ".pb-surface"); q.goto(f"{B}/board/{b}"); q.wait_for_selector(".pb-surface")
    p.options("Runde mit Uhr"); g.fill("#ws-title", "Ideen"); g.check("[name=covert]"); g.click("dialog button[type=submit]"); q.wait_for_selector(".pb-clock:has-text('4:')")
    p.api("note_create", who=c, board=b, title="Bertas Idee", x=300, y=200); g.wait_for_selector(".pb-note.is-other"); q.wait_for_selector("h3:has-text('Bertas Idee')")
    assert "Bertas" not in g.content(); g.click("button:has-text('Beenden und aufdecken')"); g.wait_for_selector("h3:has-text('Bertas Idee')"); g.wait_for_selector(".pb-round", state="detached"); q.wait_for_selector(".pb-round", state="detached"); c.close()


# Woran ein deutscher Text auf einer englischen Seite auffällt
GERMAN = re.compile(r"[äöüÄÖÜß„]|\b(der|die|das|dem|den|ein|eine|einen|kein|keine|nicht|ist|wird|und|oder|mit|von|zu|nach|auf|aus|im|es|gibt|noch|Zettel|Spalte|Bereich|Tafel|Heute|Morgen|Alle|Neue|Neuer|Uhr|Gruppe|Tage|Woche|erledigt)\b")
TEXTS = """() => { const all = new Set([document.title]), w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (w.nextNode()) if (!w.currentNode.parentElement.closest('script, [lang=de]')) all.add(w.currentNode.textContent.trim());
  document.querySelectorAll('*').forEach((e) => { for (const a of ['aria-label', 'title', 'placeholder', 'alt', 'label']) if (e.getAttribute(a) && !e.closest('[lang=de]')) all.add(e.getAttribute(a)); });
  return [...all]; }"""


@step
def englisch(p):
    p.api("account_create", kind="person", name="Emma Example", email="emma@example.org", password=PW)
    c = p.context(locale="en-GB"); g = p.page(c)
    clean = lambda where: [t for t in g.evaluate(TEXTS) if GERMAN.search(t)] == [] or (_ for _ in ()).throw(AssertionError((where, [t for t in g.evaluate(TEXTS) if GERMAN.search(t)][:5])))
    g.goto(f"{B}/anmelden"); g.wait_for_selector("h1:has-text('Sign in')"); clean("Anmelden")
    g.fill("#email", "emma@example.org"); g.fill("#password", "falsch-falsch"); g.click("button[type=submit]"); g.wait_for_selector("#error:has-text('Email address or password is wrong.')")
    p.problems.clear()  # Die Antwort 422 steht in der Konsole.
    g.fill("#password", PW); g.click("button[type=submit]"); g.wait_for_selector("#stage > *"); g.wait_for_load_state("networkidle" if p.name != "webkit" else "load"); g.wait_for_timeout(300)
    new = lambda op, **a: p.api(op, who=c, lang="en", **a)
    b = new("board_create", title="Village fair")["id"]; n = new("note_create", board=b, title="Buy lamps", column="To do", due=day(1), tags=["Tech"])["id"]
    new("note_done", note=n); g.goto(f"{B}/board/{b}"); g.wait_for_selector(".pb-note"); g.wait_for_selector("text=1 of 1 done"); clean("Board")
    g.get_by_role("button", name="History").click(); g.wait_for_selector("text=“Buy lamps” done"); clean("Verlauf"); g.keyboard.press("Escape")
    g.get_by_label("Board options").click(); clean("Menü"); g.keyboard.press("Escape")
    g.locator(".pb-note").click(); g.wait_for_selector(".pb-note-box"); clean("Zettel"); g.keyboard.press("Escape")
    g.fill("#gsearch input", "new Call Bert on Friday at 3 pm @me"); g.locator("#results [role=option]:has-text('Create “Call Bert”')").click()
    p.until(lambda: any(x["title"] == "Call Bert" and x["due_time"] == "15:00" for x in new("board_get", board=b)["notes"]), "Nicht angelegt")
    for page in ["", "meine", "faellig", "kalender", "rueckblick", "teilen", *(f"einstellungen/{x}" for x in ("darstellung", "zugaenge", "benachrichtigungen", "verbindungen", "papierkorb"))]:
        g.goto(f"{B}/{page}"); g.wait_for_selector("#stage > *"); g.wait_for_timeout(200); clean(page)
    # Die Wahl in den Einstellungen gilt vor dem, was der Browser möchte.
    g.goto(f"{B}/einstellungen/darstellung"); g.get_by_label("Deutsch").click(force=True); g.wait_for_selector("html[lang=de]"); g.wait_for_selector("text=Hell und Dunkel")
    g.get_by_label("Wie der Browser").click(force=True); g.wait_for_selector("html[lang=en]"); c.close()


def main():
    a = argparse.ArgumentParser(); a.add_argument("browser", nargs="*", default=["chromium", "firefox", "webkit"]); a.add_argument("--bilder"); a = a.parse_args()
    bad, more = 0, nachbau.start(8392, 8393)
    with sync_playwright() as pw:
        for name in a.browser:
            with tempfile.TemporaryDirectory() as data:
                server = subprocess.Popen([ROOT / "target/debug/pinboard", "serve"], env={**os.environ, **more, "PINBOARD_DATA": data, "PINBOARD_LISTEN": "127.0.0.1:8095", "PINBOARD_LOG": "error", "PINBOARD_PUBLIC_URL": ""})
                try:
                    time.sleep(1.5)
                    b = getattr(pw, name).launch(); print(f"{name} {b.version}")
                    p = Play(b, name, a.bilder); p.data = Path(data)
                    for f in STEPS:
                        p.problems.clear(); error = None
                        try: f(p)
                        except Exception as e: error = e if isinstance(e, AssertionError) else str(e).split("\n")[0] + " | " + traceback.extract_tb(e.__traceback__)[1].line[:160]
                        if error is None and p.problems: error = p.problems[:3]
                        # Erst danach: Für ein Bild fügt Playwright in WebKit eigene Stile ein.
                        if a.bilder: Path(a.bilder).mkdir(parents=True, exist_ok=True); p.g.screenshot(path=f"{a.bilder}/{name}-{f.__name__}.png")
                        bad += error is not None
                        print("  " + ("gut    " if error is None else "FEHLER ") + f.__name__ + ("" if error is None else f": {error}"), flush=True)
                        if error is not None:
                            # Der nächste Schritt soll nicht an offenen Dialogen scheitern.
                            p.g.close(); p.g = p.page(p.c)
                    b.close()
                finally:
                    server.terminate(); server.wait()
    sys.exit(bad > 0)


if __name__ == "__main__":
    main()
