#!/usr/bin/env python3
"""Macht alle Bilder unter docs/bilder neu, mit einem eigenen Server und Beispieldaten.

Braucht: cargo build, pip install playwright pillow, playwright install chromium.
Für die Bilder mit Nextcloud eine leere Nextcloud zum Ausprobieren:
  docker run -d -p 8280:80 -e SQLITE_DATABASE=nc -e NEXTCLOUD_ADMIN_USER=test \\
    -e NEXTCLOUD_ADMIN_PASSWORD=test-passwort-1 -e NEXTCLOUD_TRUSTED_DOMAINS=127.0.0.1 nextcloud:32-apache
Ohne sie bleiben diese Bilder, wie sie sind.

Einzelne Bilder: scripts/bilder.py kommentare glocke
"""
import atexit, base64, datetime, hashlib, hmac, io, json, math, os, re, sqlite3, struct, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

import nachbau

ROOT = Path(__file__).resolve().parent.parent
OUT, B = ROOT / "docs/bilder", "http://localhost:8097"
CLOUD, PW = "http://127.0.0.1:8280", "ein-langes-passwort"
ONLY = set(sys.argv[1:])
problems = []

# Ein Diktat ohne Mikrofon: say() spricht.
SPEECH = """class R{start(){window.R1=this}abort(){setTimeout(()=>this.onend?.(),0)}stop(){setTimeout(()=>this.onend?.(),0)}}
R.prototype.processLocally=undefined;R.available=async()=>'available';
window.SpeechRecognition=R;window.say=(t)=>R1.onresult({results:[Object.assign([{transcript:t}],{isFinal:false})]})"""


class Hub(BaseHTTPRequestHandler):
    """Gerade so viel GitHub, wie ein Bild braucht."""
    now = staticmethod(lambda: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()))
    issues, words = [], []

    def log_message(self, *_): pass

    def out(self, v, code=200):
        b = json.dumps(v).encode()
        self.send_response(code); self.send_header("content-length", str(len(b))); self.end_headers(); self.wfile.write(b)

    def body(self): return json.loads(self.rfile.read(int(self.headers.get("content-length", 0))) or "{}")

    @classmethod
    def add(cls, title, body):
        n = len(cls.issues) + 1
        cls.issues.append({"number": n, "title": title, "body": body, "state": "open", "updated_at": cls.now(), "html_url": f"https://github.example/verein/webseite/issues/{n}"})
        return cls.issues[-1]

    @classmethod
    def say(cls, n, who, text):
        cls.words.append({"id": len(cls.words) + 1, "user": {"login": who}, "body": text, "created_at": cls.now(), "updated_at": cls.now(), "issue_url": f"https://x/issues/{n}"})
        return cls.words[-1]

    def do_GET(self):
        p = self.path
        first = "page=1&" in p or p.endswith("page=1")
        if p == "/user": return self.out({"login": "verein"})
        if p.startswith("/user/repos"): return self.out([{"full_name": f"verein/{n}", "private": False, "has_issues": True} for n in ("webseite", "plakate")])
        if m := re.match(r"/repos/[^/]+/[^/]+/issues/(\d+)/comments", p): return self.out([w for w in self.words if w["issue_url"].endswith("/" + m[1])] if first else [])
        if "/issues/comments" in p: return self.out(self.words if first else [])
        if m := re.search(r"/issues/(\d+)$", p): return self.out(self.issues[int(m[1]) - 1])
        if "/issues?" in p: return self.out(self.issues if first else [])
        self.out({}, 404)

    def do_POST(self):
        b = self.body()
        if self.path == "/meldung": return self.out({})
        m = re.search(r"/issues/(\d+)/comments", self.path)
        self.out(self.say(m[1], "verein", b["body"]) if m else self.add(b["title"], b["body"]), 201)

    def do_PATCH(self):
        i = self.issues[int(self.path.rsplit("/", 1)[1]) - 1]
        i.update(self.body(), updated_at=self.now())
        self.out(i)


def api(c, op, **a):
    r = c.request.post(f"{B}/api/v1/{op}", data=a, headers={"Origin": B})
    assert r.ok, (op, r.text())
    return r.json()


def save(name, png):
    OUT.mkdir(parents=True, exist_ok=True)
    (png if isinstance(png, Image.Image) else Image.open(io.BytesIO(png))).convert("RGB").quantize(256, dither=Image.Dither.NONE).save(OUT / f"{name}.png", optimize=True)
    print(name)


def day(plus): return (datetime.date.today() + datetime.timedelta(plus)).isoformat()


def main():
    data = tempfile.mkdtemp()
    env = {**os.environ, **nachbau.start(8394, 8395), "PINBOARD_DATA": data, "PINBOARD_LISTEN": "127.0.0.1:8097", "PINBOARD_LOG": "error", "PINBOARD_PUBLIC_URL": "", "PINBOARD_WEBHOOK_HOSTS": "127.0.0.1",
           "PINBOARD_SMTP_HOST": "127.0.0.1", "PINBOARD_SMTP_FROM": "pinboard@example.org", "PINBOARD_BACKUP_DIR": f"{data}/sicherungen"}
    server = subprocess.Popen([ROOT / "target/debug/pinboard", "serve"], env=env)
    atexit.register(server.terminate)
    threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", 8381), Hub).serve_forever, daemon=True).start()
    time.sleep(1.5)
    with sync_playwright() as p:
        b = p.chromium.launch(env={**os.environ, "LANGUAGE": "de_DE", "LANG": "de_DE.UTF-8"}, args=["--lang=de-DE"])
        size = {"viewport": {"width": 1440, "height": 860}, "locale": "de-DE", "extra_http_headers": {"Accept-Language": "de-DE"}}
        c = b.new_context(**size)
        c.add_init_script(SPEECH)
        c.grant_permissions(["notifications"], origin=B)
        g = c.new_page()

        def watch(page):
            page.on("console", lambda m: m.type == "error" and problems.append(m.text))
            page.on("pageerror", lambda e: problems.append(str(e)))
        watch(g)

        def shot(name, page=None, clip=None):
            page = page or g
            if not ONLY or name in ONLY:
                page.wait_for_timeout(350)
                save(name, clip.screenshot() if clip else page.screenshot())

        def at(path, wait, page=None):
            (page or g).goto(B + path)
            (page or g).wait_for_selector(wait)

        def note_of(title, page=None): return (page or g).locator(".pb-note", has=(page or g).locator("h3", has_text=title)).first

        def close(page=None):
            (page or g).keyboard.press("Escape")
            (page or g).wait_for_timeout(250)

        # ---- Menschen und Boards
        g.goto(B); g.wait_for_selector("form"); shot("einrichten")
        r = c.request.post(f"{B}/api/setup", data={"name": "Alex Beispiel", "email": "alex@example.org", "password": PW}, headers={"Origin": B}); assert r.ok
        for name in ("Berta Beispiel", "Carl Muster"):
            api(c, "account_create", kind="person", name=name, email=f"{name.split()[0].lower()}@example.org", password=PW)
        api(c, "account_create", kind="service", name="KI")
        for group, who in (("Bauteam", ("Berta Beispiel", "Carl Muster")), ("Vorstand", ("Alex Beispiel", "Berta Beispiel"))):
            api(c, "group_create", name=group)
            for w in who: api(c, "group_member_add", group=group, account=w)
        top = api(c, "board_list")["boards"][0]["id"]
        board = lambda title, parent=top, **k: api(c, "board_create", title=title, parent=parent, **k)["id"]
        note = lambda where, title, **k: api(c, "note_create", board=where, title=title, **k)["id"]
        bau, kino, ideen = board("Gartenhaus"), board("Dorfkino", arrangement="columns"), board("Ideen", arrangement="free")
        board("Technik", kino)
        for who in ("Berta Beispiel", "KI"): api(c, "member_set", board=bau, account=who, role="edit")
        api(c, "member_set", board=bau, group="Bauteam", role="edit")
        holz = note(bau, "Holz bestellen", column="Offen", body="Zuschnitt vorher **ausmessen**.\n\n- [x] Maße aufschreiben\n- [ ] Angebot einholen\n- [ ] Anhänger leihen", due=day(4), icon="hammer", assignee="Berta Beispiel", tags=["Einkauf"])
        farbe = note(bau, "Farbe aussuchen", column="Offen", color="pink", icon="paintbrush", body="Zum Zaun passend.", tags=["Einkauf", "Außen"])
        note(bau, "Fundament", column="In Arbeit", color="blue", body="- [x] Fläche abstecken\n- [x] Aushub\n- [ ] Kies verteilen", assignee="ich", due=day(1), tags=["Außen"])
        api(c, "note_done", note=note(bau, "Skizze zeichnen", column="Offen", color="green"))
        note(bau, "Rasen mähen", column="Offen", color="green", due=day(8), repeat="2 week", tags=["Außen"])
        note(bau, "Idee: Regenrinne", x=884, y=40, color="white", body="Wasser in die Tonne leiten")
        fest = api(c, "board_create", title="Einweihung", parent=bau)["id"]
        for t in ("Einladung", "Grill", "Musik"): last = note(fest, t, column="Offen")
        api(c, "note_done", note=last)
        api(c, "note_move", note=next(n["id"] for n in api(c, "board_get", board=bau)["notes"] if n["title"] == "Einweihung"), x=884, y=230)
        for t, col, k in (("Programm Februar", "Offen", {"assignee": "ich", "due": day(6), "color": "yellow"}), ("Plakat drucken", "Offen", {"color": "pink", "due": day(-2), "assignee": "ich"}), ("Popcorn einkaufen", "In Arbeit", {"color": "green"}), ("Leinwand prüfen", "Erledigt", {"color": "blue"})):
            note(kino, t, column=col, **k)
        for i, (t, col) in enumerate((("Lesekreis", "yellow"), ("Repair-Café im Frühjahr", "blue"), ("Bücherschrank am Bahnhof", "green"), ("Spieleabend", "pink"), ("Kleidertausch", "white"))):
            note(ideen, t, color=col, x=60 + (i % 3) * 300, y=50 + (i // 3) * 190 + (i % 2) * 40, assignee="ich" if i == 0 else None) if i == 0 else note(ideen, t, color=col, x=60 + (i % 3) * 300, y=50 + (i // 3) * 190 + (i % 2) * 40)

        markt = board("Sommerfest", arrangement="free")
        m = {t: note(markt, t, x=x, y=y, **k) for t, x, y, k in (("Platz anfragen", 60, 90, {"color": "blue"}), ("Strom und Wasser", 60, 250, {}), ("Programm festlegen", 400, 90, {"icon": "music"}), ("Plakat gestalten", 760, 90, {"color": "pink", "icon": "paintbrush"}), ("Plakat drucken", 760, 290, {"color": "pink"}), ("Kuchenliste", 400, 250, {"color": "green"}))}
        for a, z, t in (("Platz anfragen", "Programm festlegen", "nach Zusage"), ("Platz anfragen", "Strom und Wasser", ""), ("Programm festlegen", "Plakat gestalten", ""), ("Plakat gestalten", "Plakat drucken", "bis 1. Mai")):
            api(c, "arrow_create", **{"from": m[a], "to": m[z], "label": t})
        api(c, "area_create", board=markt, title="Vorbereitung", x=36, y=30, w=620, h=340)
        api(c, "area_create", board=markt, title="Werbung", x=736, y=30, w=290, h=380, color="pink")
        for name, text in (("Lageplan.pdf", b"%PDF-1.4 " + b" " * 184_000), ("Nutzungsvertrag.docx", b"PK" + b" " * 42_000)):
            api(c, "file_add", note=m["Platz anfragen"], name=name, content_base64=base64.b64encode(text).decode())

        c2 = b.new_context(**size)
        assert c2.request.post(f"{B}/api/login", data={"email": "berta@example.org", "password": PW}, headers={"Origin": B}).ok
        q = c2.new_page(); watch(q)

        # ---- die Tafel
        at(f"/board/{bau}", ".pb-note", q)
        at(f"/board/{bau}", ".pb-note"); g.wait_for_timeout(600)
        box = note_of("Regenrinne", q).bounding_box()
        q.mouse.move(box["x"] + 100, box["y"] + 130); q.mouse.move(box["x"] + 110, box["y"] + 140, steps=3)
        shot("board-hell")
        g.emulate_media(color_scheme="dark"); shot("board-dunkel"); g.emulate_media(color_scheme="light")
        q.goto("about:blank")
        note_of("Farbe").locator(".pb-more").click(); shot("zettelmenue"); close()
        g.get_by_label("Board-Optionen").click(); shot("board-optionen"); close()
        note_of("Einweihung").locator(".pb-more").click(); g.get_by_role("menuitem", name="Löschen").click(); shot("board-loeschen"); close()
        link = api(c, "read_link_create", board=bau, name="Nachbarn")["path"]
        g.get_by_role("button", name="Teilen").click(); g.wait_for_selector(".pb-open-links .pb-row"); shot("teilen")
        g.get_by_role("button", name="Lese-Link anlegen").click(); g.fill("#rl-name", "Bauausschuss"); g.wait_for_timeout(300); shot("lese-link"); close(); close()
        guest = b.new_context(**size).new_page(); watch(guest)
        at(link, ".pb-note", guest); shot("gast", guest); guest.close()
        g.get_by_role("button", name="Verlauf").last.click(); g.wait_for_selector("dialog .pb-changes li"); shot("verlauf"); close()
        g.locator("input[type=search]").first.fill("holz"); g.wait_for_selector(".pb-results a"); shot("suche"); g.locator("input[type=search]").first.fill("")
        g.keyboard.press("Escape"); g.locator(".pb-surface").click(position={"x": 900, "y": 560})
        g.keyboard.press("Control+k"); g.keyboard.type("neu Popcorn kaufen in Dorfkino morgen #Technik"); g.wait_for_selector("#results [aria-selected=true]"); g.wait_for_timeout(500); shot("befehlsleiste"); g.keyboard.press("Escape"); g.keyboard.press("Escape")
        g.keyboard.press("d"); g.wait_for_timeout(400); g.evaluate("say('dachpappe besorgen')"); shot("diktat-titel"); close()
        for t in ("Holz", "Farbe", "Fundament"): note_of(t).click(modifiers=["Control"])
        g.wait_for_selector(".pb-pick-bar"); shot("auswahl"); close()
        g.get_by_role("button", name="Filtern").click(); g.locator(".pb-filter-row", has_text="Außen").click(); shot("filter"); close(); g.get_by_title("Filter aufheben").click()
        at(f"/board/{kino}", ".pb-note"); shot("anordnung-spalten")
        at(f"/board/{ideen}", ".pb-note"); shot("anordnung-frei")
        at(f"/board/{fest}", ".pb-note"); shot("unterboard")
        at(f"/board/{markt}", ".pb-arrow"); shot("pfeile")
        g.locator(".pb-arrow", has_text="nach Zusage").click(); shot("pfeil-menue"); close()
        at(f"/board/{markt}?zettel={m['Platz anfragen']}", ".pb-files .pb-row"); shot("anhaenge"); close()

        # ---- Uhrzeit, Abo, Verblassen, Teilen
        termin = note(markt, "Zelt abholen", x=60, y=420, due=day(1) + " 15:30", remind=60, assignee="ich")
        at(f"/board/{markt}?zettel={termin}", "[aria-label=Erinnern]"); shot("uhrzeit"); close()
        api(c, "note_delete", note=termin)
        alt = board("Ideen fürs Dorf", arrangement="free")
        for i, (t, col, days) in enumerate((("Bank am Weiher", "yellow", 0), ("Bücherzelle", "blue", 3), ("Flohmarkt im Mai", "pink", 17), ("Obstbäume schneiden", "green", 20), ("Chronik digital", "blue", 33), ("Wegweiser erneuern", "yellow", 36), ("Backofen mauern", "pink", 70), ("Boule-Bahn", "green", 90))):
            n = note(alt, t, color=col, body="Wer kümmert sich?", x=60 + i % 4 * 270, y=70 + i // 4 * 170)
            with sqlite3.connect(Path(data) / "pinboard.sqlite", timeout=5) as db: db.execute("UPDATE notes SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?) WHERE id = ?", (f"-{days} days", n))
        api(c, "board_update", board=alt, fade_after=14)
        at(f"/board/{alt}", "[data-age]"); shot("verblassen"); api(c, "board_delete", board=alt)
        at("/kalender", ".pb-chip"); g.get_by_role("button", name="Abonnieren").click(); g.get_by_role("button", name="Abo anlegen").click(); g.wait_for_selector(".pb-secret"); g.evaluate("document.querySelector('.pb-secret').textContent = 'https://pinboard.example.org/kalender/3f9c1e7ab2d84c60.ics'"); shot("kalender-abo"); close()
        for f in api(c, "feed_list")["feeds"]: api(c, "feed_delete", feed=f["id"])
        photo = io.BytesIO(); note_picture().save(photo, "PNG")
        r = c.request.post(B + "/teilen", multipart={"title": "Repair-Café: so fängt man an", "url": "https://example.org/repair-cafe", "dateien": {"name": "Werkbank.png", "mimeType": "image/png", "buffer": photo.getvalue()}}, max_redirects=0)
        phone = b.new_context(viewport={"width": 390, "height": 800}, device_scale_factor=2, locale="de-DE", storage_state=c.storage_state()).new_page(); watch(phone)
        at(r.headers["location"], ".pb-shared", phone); phone.select_option("#in-board", ideen); shot("teilen-vom-handy", phone); phone.close()

        at(f"/board/{markt}", ".pb-zone"); g.get_by_label("Präsentieren").click(); g.keyboard.press("ArrowRight"); g.wait_for_timeout(900); shot("praesentieren"); g.keyboard.press("Escape"); g.wait_for_timeout(300)

        # ---- Zeichnen und Mitmachen
        dorf = board("Dorffest", arrangement="free")
        for i, (t, col) in enumerate((("Bühne aufbauen", "yellow"), ("Strom legen", "blue"), ("Bänke holen", "green"))): note(dorf, t, color=col, body="Wer kann helfen?", x=80 + i * 300, y=90)
        api(c, "area_create", board=dorf, title="Wünsche", x=60, y=300, w=800, h=320, color="blue")
        ring = [v for k in range(41) for v in (196 + 150 * math.cos(k / 40 * 6.5), 135 + 80 * math.sin(k / 40 * 6.5))]
        for points, k in ((ring, {"color": "red", "width": 5}), ([385, 116, 440, 112, 510, 114], {"color": "orange", "width": 18, "marker": True}), ([700, 190, 722, 250, 700, 290, 690, 268, 700, 291, 728, 284], {"width": 2.5})): api(c, "stroke_create", board=dorf, points=points, **k)
        at(f"/board/{dorf}", ".pb-stroke"); g.keyboard.press("z"); g.wait_for_selector(".pb-ink-bar"); shot("zeichnen"); g.keyboard.press("Escape")
        offen = api(c, "entry_link_create", board=dorf, title="Was fehlt euch beim Dorffest?", intro="Essen, Musik, Spiele: Schreibt auf, was euch einfällt.", area="Wünsche", show_board=True)["path"]
        for t, who in (("Mehr Sitzplätze im Schatten", "Maxi"), ("Eine Hüpfburg für die Kleinen", ""), ("Kann die Band dieses Jahr früher anfangen? Mit Kindern ist es um neun schon spät.", "Familie Beispiel")): assert c.request.post(f"{B}{offen}/beitrag", data={"text": t, "name": who}).ok
        g.wait_for_selector(".pb-waiting"); g.click(".pb-waiting"); g.wait_for_selector(".pb-entry"); shot("eingang"); close()
        g.get_by_role("button", name="Teilen").click(); g.get_by_role("button", name="Mitmach-Link anlegen").click(); g.fill("#el-title", "Was fehlt euch beim Dorffest?"); g.fill("#el-intro", "Essen, Musik, Spiele: Schreibt auf, was euch einfällt."); g.select_option("#el-where", label="Wünsche"); shot("mitmach-link"); close(); close()
        if not ONLY or "mitmachen" in ONLY:
            views = []
            for path, wait, (w, h_) in ((offen, "#text", (390, 800)), (offen + "/aushang", ".pb-qr", (1040, 800))):
                m_ = b.new_context(viewport={"width": w, "height": h_}, locale="de-DE"); s = m_.new_page(); watch(s); at(path, wait, s)
                if path == offen: s.fill("#text", "Ein Flohmarkt für Kinder, gleich neben der Bühne"); s.fill("#name", "Kim")
                else: s.evaluate("document.querySelector('.pb-poster-address').textContent = 'https://pinboard.example.org/mitmachen/3f9c1e7ab2d84c60'")
                s.wait_for_timeout(400); views.append(Image.open(io.BytesIO(s.screenshot())).convert("RGB")); m_.close()
            strip = Image.new("RGB", (390 + 40 + 1040, 800), "#D9D9DE"); strip.paste(views[0], (0, 0)); strip.paste(views[1], (430, 0)); save("mitmachen", strip)
        api(c, "board_delete", board=dorf)

        # ---- Felder, Runde, Aufräumen, mehrere Boards
        woche = board("Meine Woche"); sommer = board("Dorffest")
        for f in ({"name": "Betrag", "kind": "number", "unit": "€"}, {"name": "Stunden", "kind": "number"}, {"name": "Ort", "kind": "choice", "options": ["Halle", "Festplatz"]}): api(c, "field_create", board=sommer, **f)
        teuer = {}
        for t, col, color, v in (("Zelt leihen", "Offen", "yellow", {"Betrag": 380, "Ort": "Festplatz"}), ("Musik", "Offen", "pink", {"Betrag": 1250.5, "Stunden": 4}), ("Plakate drucken", "In Arbeit", "blue", {"Betrag": 89.9}), ("Genehmigung", "Erledigt", "green", {"Betrag": 40, "Stunden": 2})):
            teuer[t] = note(sommer, t, column=col, color=color); api(c, "note_fields", note=teuer[t], fields=v)
        api(c, "note_also", note=teuer["Zelt leihen"], board=woche, column="Offen")
        at(f"/board/{sommer}", ".pb-sums"); shot("felder")
        g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="Felder").click(); g.wait_for_selector("dialog .pb-row"); shot("felder-anlegen"); close()
        api(c, "comment_add", note=teuer["Zelt leihen"], body="Der Verleih hält es bis Freitag frei."); at(f"/board/{sommer}?zettel={teuer['Zelt leihen']}", ".pb-note-box"); g.locator("h2:has-text('Hängt auch auf')").scroll_into_view_if_needed(); shot("mehrere-boards"); close()
        kreuz = board("Ideensammlung", arrangement="free")
        for t, col, x, y in (("Waffeln", "yellow", 150, 110), ("Grillstand", "pink", 300, 180), ("Kinderchor", "blue", 520, 90), ("Tombola", "green", 430, 260), ("Hüpfburg", "blue", 210, 330), ("Band", "pink", 620, 340), ("Flohmarkt", "blue", 760, 200), ("Kuchen", "yellow", 690, 120)): note(kreuz, t, color=col, body="Wer kann helfen?", x=x, y=y)
        at(f"/board/{kreuz}", ".pb-note"); g.get_by_label("Aufräumen").click(); g.click(".pb-menu >> text=Nach Farbe"); g.wait_for_timeout(700); g.evaluate("document.getElementById('toasts').replaceChildren()"); g.get_by_label("Aufräumen").click(); shot("aufraeumen"); g.keyboard.press("Escape")
        runde = board("Rückschau", arrangement="free"); api(c, "member_set", board=runde, account="Berta Beispiel", role="edit")
        at(f"/board/{runde}", ".pb-surface"); g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="Runde mit Uhr").click(); g.fill("#ws-title", "Was lief gut?"); g.check("[name=covert]"); g.wait_for_timeout(300); shot("runde-beginnen"); g.click("dialog button[type=submit]")
        bert = b.new_context(); assert bert.request.post(f"{B}/api/login", data={"email": "berta@example.org", "password": PW}, headers={"Origin": B}).ok
        for i, col in enumerate(("yellow", "blue", "green", "pink")): api(bert, "note_create", board=runde, title="Idee", color=col, x=80 + i % 3 * 280, y=60 + i // 3 * 170)
        note(runde, "Das Wetter hat gepasst", body="Und die Stimmung auch", x=360, y=230); bert.close()
        at(f"/board/{runde}", ".pb-note.is-other"); shot("runde"); api(c, "workshop_end", board=runde)
        for x in (woche, sommer, kreuz, runde): api(c, "board_delete", board=x)

        # ---- KI und Mail
        api(c, "ai_set", kind="openai", url="http://127.0.0.1:8394/v1", model="qwen3")
        fest2 = board("Dorffest"); zelt = note(fest2, "Zelt organisieren", column="Offen", body="Muss am Freitag stehen, mit Strom und Platz für alle."); note(fest2, "Bühne aufbauen", column="Offen", color="blue"); note(fest2, "Genehmigung", column="In Arbeit", color="green", assignee="ich")
        api(c, "board_update", board=fest2, ai=True)
        named = lambda: g.evaluate("for (const t of document.querySelectorAll('dialog small, dialog .pb-ai-where span')) t.textContent = t.textContent.replace('127.0.0.1', 'ollama')")
        def ki(): g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="KI").first.click()
        at(f"/board/{fest2}", ".pb-note"); ki(); named(); shot("ki")
        g.click("button:has-text('Board zusammenfassen')"); g.wait_for_selector("dialog strong"); shot("ki-zusammenfassung"); close()
        at(f"/board/{fest2}?zettel={zelt}", ".pb-note-box"); g.click("button:has-text('In Aufgaben zerlegen')"); g.click("button:has-text('Vorschlag holen')"); g.wait_for_selector(".pb-ai-row"); shot("ki-aufgaben"); close()
        at("/einstellungen/ki", "#ai-kind"); g.select_option("#ai-kind", "anthropic"); g.fill("#ai-model", ""); shot("ki-einrichten")
        address = api(c, "mail_address_set", board=fest2)["address"]
        nachbau.Postfach.put(address, "alex@example.org", "WG: Angebot Zeltverleih", "Guten Tag,\n\n120 Plätze kosten 380 Euro, Aufbau inklusive."); nachbau.Postfach.put(address, "gewinn@example.net", "Sie haben gewonnen", "Jetzt zugreifen", name="Glück"); api(c, "mail_fetch")
        until(lambda: api(c, "mail_refused_list")["refused"])
        at(f"/board/{fest2}", "h3:has-text('Angebot Zeltverleih')"); g.get_by_role("button", name="Teilen").click(); g.wait_for_selector(".pb-secret"); g.evaluate("document.querySelector('.pb-secret').textContent = 'pinboard+k7m2x9qd4hfe@example.org'; document.querySelector('dialog .modal-box').scrollTop = 9999"); shot("mail-ans-board"); close()
        at("/einstellungen/postfach", ".pb-row"); shot("postfach")
        api(c, "mail_address_remove", board=fest2); api(c, "board_delete", board=fest2); api(c, "ai_set", kind="off")

        # ---- Regeln
        ablauf = board("Reparaturen")
        for r in ({"when": "column", "column": "In Arbeit", "then": {"assign": "actor", "color": "blue"}}, {"when": "tag", "tag": "Eilig", "then": {"color": "pink", "due_in": 1, "overwrite": True}}, {"when": "overdue", "days": 3, "then": {"color": "pink", "add_helpers": ["ich"]}}, {"when": "created", "then": {"add_tags": ["Neu"]}}):
            last = api(c, "rule_create", board=ablauf, rule=r)["id"]
        api(c, "rule_update", id=last, enabled=False)
        note(ablauf, "Dachrinne tropft", column="Offen", tags=["Eilig"]); api(c, "note_move", note=note(ablauf, "Schloss klemmt", column="Offen"), column="In Arbeit")
        at(f"/board/{ablauf}", ".pb-note"); g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="Regeln").click(); g.wait_for_selector(".pb-rule"); shot("regeln")
        g.get_by_label("Regel ändern").first.click(); g.wait_for_selector("#rule-when"); shot("regel-anlegen"); close()
        api(c, "board_delete", board=ablauf)

        # ---- Drucken
        at(f"/board/{bau}", ".pb-note"); g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="Drucken").click(); g.wait_for_selector(".pb-sheet"); shot("drucken-tafel")
        g.select_option("[data-key=kind]", "cards"); shot("drucken-zettel"); g.select_option("[data-key=kind]", "list"); shot("drucken-liste"); close()

        # ---- Webhooks
        hooks = {n: api(c, "hook_create", board=bau, name=n, url="http://127.0.0.1:8381/meldung", events=e)["id"] for n, e in (("n8n", []), ("Lampe im Flur", ["note.done"]))}
        for i in hooks.values(): api(c, "hook_test", hook=i)
        until(lambda: all(h["deliveries"] and h["deliveries"][0]["state"] == "ok" for h in api(c, "hook_list", board=bau)["hooks"]))
        def hosts(r):
            v = r.fetch().json()
            for h in v["hooks"]: h["host"] = "n8n.example.org" if h["name"] == "n8n" else "nodered.lan"
            r.fulfill(json=v)
        c.route("**/api/v1/hook_list", hosts)
        g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="Webhooks").click(); g.wait_for_selector(".pb-hook summary"); g.locator(".pb-hook summary").first.click(); shot("webhooks")
        g.get_by_role("button", name="Webhook anlegen").click(); g.fill("#hook-name", "n8n"); g.fill("#hook-url", "https://n8n.example.org/webhook/pinboard"); shot("webhook-anlegen"); close()
        for i in hooks.values(): api(c, "hook_delete", hook=i)

        # ---- Helfer und Höchstzahl
        team = board("Aufbau")
        for who in ("Berta Beispiel", "Carl Muster"): api(c, "member_set", board=team, account=who, role="edit")
        cols = api(c, "board_get", board=team)["columns"]; api(c, "column_update", column=cols[1]["id"], max_notes=2)
        zelt = note(team, "Zelt aufbauen", column="In Arbeit", assignee="ich", helpers=["Berta Beispiel", "Carl Muster"], due=day(3))
        for t, k in (("Kabel verlegen", {"assignee": "Carl Muster", "color": "blue"}), ("Bänke holen", {"helpers": ["Berta Beispiel"], "color": "green"})): note(team, t, column="In Arbeit", **k)
        note(team, "Getränke kühlen", column="Offen", color="pink")
        at(f"/board/{team}", ".pb-count.is-over"); shot("hoechstzahl")
        at(f"/board/{team}?zettel={zelt}", ".pb-note-side"); shot("helfer"); close()
        api(c, "board_delete", board=team)

        # ---- Abstimmen und Importieren
        probe = board("Was wir anschaffen")
        api(c, "member_set", board=probe, account="Berta Beispiel", role="read")
        wish = {t: note(probe, t, **k) for t, k in (("Beamer", {"column": "Offen"}), ("Bierbänke", {"column": "Offen", "color": "green"}), ("Kaffeemaschine", {"column": "Offen", "color": "pink"}), ("Lastenrad", {"column": "Offen", "color": "blue"}))}
        api(c, "poll_start", board=probe, title="Was kaufen wir zuerst?", dots=3)
        for who, votes in ((c, {"Kaffeemaschine": 1, "Lastenrad": 1}), (c2, {"Lastenrad": 2, "Bierbänke": 1})):
            for t, n in votes.items(): api(who, "poll_vote", note=wish[t], dots=n)
        at(f"/board/{probe}", ".pb-dots"); shot("abstimmen")
        api(c, "poll_end", board=probe); api(c, "poll_sort", board=probe)
        at(f"/board/{probe}", ".pb-votes"); shot("abstimmen-ergebnis")
        api(c, "board_delete", board=probe)
        g.goto(f"{B}/board/{bau}"); g.wait_for_selector(".pb-note"); g.get_by_role("button", name="Board anlegen").first.click(); g.get_by_role("button", name="Aus Datei importieren").click(); g.wait_for_selector("#import-file"); shot("import"); close()

        # ---- Zettel, Kommentare, Glocke
        first = api(c, "comment_add", note=holz, body="@Berta Beispiel, reicht uns der kleine Anhänger?")
        api(c2, "comment_add", note=holz, body="Für die Bretter ja, für die **Balken** nicht. Ich frage beim Nachbarn.")
        at(f"/board/{bau}?zettel={holz}", ".pb-comment")
        g.click(".pb-say"); g.keyboard.type("Danke! Dann gebe ich @b"); g.wait_for_selector(".pb-names button"); shot("kommentare"); g.keyboard.press("Enter"); g.fill(".pb-say", "")
        cloud = ready()
        if cloud:
            task_list()
            api(c, "connection_create", kind="nextcloud", url=CLOUD, username="test", secret="test-passwort-1")
        api(c, "connection_create", kind="github", url="http://127.0.0.1:8381", secret="beispiel")
        until(lambda: all(x["state"] == "ok" for x in api(c, "connection_list")["connections"]))
        if cloud:
            mine = next(x for x in api(c, "connection_list")["connections"] if x["kind"] == "nextcloud")["id"]
            def has_tasks():
                api(c, "connection_check", connection=mine); time.sleep(2)
                return any(x["id"] == mine and any(t["tasks"] for t in x["targets"]) for x in api(c, "connection_list")["connections"])
            until(has_tasks)
            for kind in ("task", "event"): api(c, "link_create", note=holz, kind=kind)
            until(lambda: all(x["state"] == "ok" for x in api(c, "note_get", note=holz)["links"]))
            at(f"/board/{bau}?zettel={holz}", ".pb-comment"); shot("zettel")
            g.get_by_role("button", name="Text diktieren").click(); g.wait_for_timeout(300)
            g.evaluate("say('die Bretter liegen beim Händler bereit Punkt neue Zeile abholen am Samstag Komma mit Anhänger')"); shot("diktat"); close()
        at(f"/board/{bau}?zettel={farbe}", ".pb-writer"); g.locator("dialog .pb-row", has_text="Icon oder Bild").locator("button").click(); g.wait_for_selector(".pb-icons button"); shot("icons"); close(); close()

        # Zwei am selben Text
        at(f"/board/{bau}?zettel={farbe}", ".pb-writer"); g.get_by_role("button", name="Text bearbeiten").click(); g.fill(".pb-area", "Zum Zaun passend. Am liebsten Grün.")
        api(c2, "note_update", note=farbe, body="Zum Zaun passend. Der Nachbar hat noch Rot übrig.")
        g.get_by_role("button", name="Speichern", exact=True).click(); g.wait_for_selector(".pb-conflict"); shot("konflikt")
        g.get_by_role("button", name="Beide untereinander").click(); g.get_by_role("button", name="Speichern", exact=True).click(); close()

        api(c2, "note_update", note=farbe, assignee="Alex Beispiel")
        api(c2, "comment_add", note=farbe, body="@Alex Beispiel, entscheidest du?")
        at(f"/board/{kino}", ".pb-bell-count"); g.click("#bell"); g.wait_for_selector(".pb-inbox button"); shot("glocke"); close()
        at("/meine", ".pb-row-link"); shot("meine-zettel")
        at("/faellig", ".pb-row"); shot("faellig")
        at("/kalender", ".pb-chip"); shot("kalender")
        at("/rueckblick?woche=" + day(0), ".pb-numbers"); shot("rueckblick")

        # ---- GitHub
        Hub.add("Öffnungszeiten stimmen nicht", "Im Winter schließen wir früher."); Hub.add("Dunkelmodus für die Startseite", "")
        web = board("Webseite")
        api(c, "board_repo_set", board=web, repo="verein/webseite", comments=True)
        until(lambda: len(api(c, "board_get", board=web)["notes"]) == 2)
        zeiten = next(n["id"] for n in api(c, "board_get", board=web)["notes"] if n["title"].startswith("Öffnung"))
        Hub.say(1, "octo-gast", "Mir ist das auch aufgefallen, im Dezember stand ich vor der Tür."); api(c, "sync_now")
        until(lambda: api(c, "note_get", note=zeiten)["comments"] == 1)
        api(c, "comment_add", note=zeiten, body="Danke für den Hinweis, ich ändere es heute.")
        at(f"/board/{web}?zettel={zeiten}", ".pb-comment >> nth=1"); shot("github-issue"); close()
        g.get_by_label("Board-Optionen").click(); g.get_by_role("menuitem", name="GitHub-Repo").click(); g.wait_for_selector("#repo"); shot("github-repo"); close()

        # ---- Archiv, Wiederholung, Vorlagen
        for i, t in enumerate(("Fläche vermessen", "Genehmigung geprüft", "Nachbarn gefragt")): api(c, "note_done", note=note(bau, t, column="Offen", tags=["Planung"] if i else []))
        api(c, "board_archive", board=bau)
        at(f"/board/{bau}", ".pb-note"); g.get_by_role("button", name="im Archiv").click(); g.wait_for_selector("dialog .pb-link"); shot("archiv"); close()
        note_of("Rasen").click(); g.wait_for_selector(".pb-tag-editor"); shot("wiederholen"); close()
        api(c, "board_update", board=fest, template=True)
        at(f"/board/{ideen}", ".pb-note"); g.locator(".pb-tools").get_by_role("button", name="Board").click(); g.fill("#nb-title", "Einweihung Spielplatz"); g.select_option("#nb-from", label="Einweihung"); shot("vorlage"); close()

        # ---- Einstellungen
        pages = {"darstellung": ("darstellung", ".pb-preview"), "zugaenge": ("zugang", ".admin-card"), "benachrichtigungen": ("benachrichtigungen", "#ntfy"),
                 "personen": ("personen", ".admin-card"), "gruppen": ("gruppen", ".admin-card"), "dienste": ("dienste", ".admin-card")}
        def names(r):
            v = r.fetch().json()
            for x in v["connections"]: x["name"], x["username"] = ("cloud.example.org", "alex") if x["kind"] == "nextcloud" else ("GitHub", None)
            r.fulfill(json=v)
        c.route("**/api/v1/connection_list", names)
        if cloud: pages["verbindungen"] = ("verbindungen", ".pb-row")
        api(c, "token_create", name="Laptop"); api(c, "token_create", name="Abendroutine", account="KI")
        # Ein Gerät für Passkeys, das es nur im Browser gibt.
        cdp = c.new_cdp_session(g); cdp.send("WebAuthn.enable")
        cdp.send("WebAuthn.addVirtualAuthenticator", {"options": {"protocol": "ctap2", "transport": "internal", "hasResidentKey": True, "hasUserVerification": True, "isUserVerified": True, "automaticPresenceSimulation": True}})
        at("/einstellungen/zugaenge", ".admin-card"); g.get_by_role("button", name="Passkey anlegen").click(); g.fill("#name", "MacBook"); g.fill("#password", PW); g.get_by_role("button", name="Weiter").click(); g.wait_for_selector("text=MacBook"); g.wait_for_timeout(4000)
        door = b.new_context(**size).new_page(); watch(door)
        at("/anmelden", "#passkey:visible", door); shot("anmelden", door); door.close()
        # Ein zweiter Faktor für Berta, damit Alex ohne bleibt.
        at("/einstellungen/zugaenge", ".admin-card", q); q.locator(".admin-card", has_text="Zweiter Faktor").get_by_role("button", name="Einrichten").click(); q.fill("#password", PW); q.keyboard.press("Enter"); q.wait_for_selector(".pb-qr"); shot("zweiter-faktor", q)
        q.fill("#code", totp(q.locator("dialog .pb-secret").text_content())); q.keyboard.press("Enter"); q.wait_for_selector(".pb-codes"); shot("notfallcodes", q); q.close()
        for path, (name, wait) in pages.items():
            at(f"/einstellungen/{path}", wait); shot(name)
        api(c, "backup_now"); until(lambda: not api(c, "backup_list")["running"])
        c.route("**/api/v1/backup_list", lambda r: r.fulfill(json={**r.fetch().json(), "folder": "/data/sicherungen", "files": [{"name": f"pinboard-{day(-i)}-030{i}17.sqlite", "size": 4_812_000 - i * 31_000} for i in range(5)]}))
        at("/einstellungen/sicherung", ".pb-row"); shot("sicherung")

        # ---- Handy, hell und dunkel nebeneinander
        if not ONLY or "handy" in ONLY:
            views = []
            for theme, path, wait in (("light", f"/board/{bau}", ".pb-note"), ("light", f"/board/{bau}?zettel={holz}", ".pb-comment"), ("dark", "/meine", ".pb-row-link")):
                m = b.new_context(viewport={"width": 390, "height": 800}, device_scale_factor=1.5, locale="de-DE", color_scheme=theme, storage_state=c.storage_state())
                m.add_init_script(SPEECH)
                s = m.new_page(); watch(s); at(path, wait, s); s.wait_for_timeout(500); views.append(Image.open(io.BytesIO(s.screenshot())).convert("RGB")); m.close()
            w, h_ = views[0].size
            strip = Image.new("RGB", (w * 3 + 80, h_), "#ffffff")
            for i, v in enumerate(views): strip.paste(v, (i * (w + 40), 0))
            save("handy", strip)
        print("Fehler in der Konsole:", problems or "keine")


def note_picture():
    """Ein kleines Bild von eigener Hand: Werkbank mit Werkzeug."""
    im = Image.new("RGB", (480, 300), "#F2D9A8"); d = ImageDraw.Draw(im)
    d.rectangle((0, 200, 480, 300), fill="#9B6A3C"); d.rectangle((0, 200, 480, 212), fill="#7C512B")
    for x, color in ((70, "#C0392B"), (150, "#2C6E9B"), (230, "#3D8B57")): d.rounded_rectangle((x, 60, x + 22, 130), 8, fill=color); d.rectangle((x + 7, 130, x + 15, 185), fill="#8A9099")
    d.ellipse((320, 90, 420, 190), fill="#8A9099"); d.ellipse((345, 115, 395, 165), fill="#F2D9A8")
    return im


def ready():
    try: return b'"installed":true' in urllib.request.urlopen(f"{CLOUD}/status.php", timeout=5).read()
    except OSError: print("Keine Nextcloud, ihre Bilder bleiben, wie sie sind."); return False


def task_list():
    """Eine frische Nextcloud hat noch keine Aufgabenliste."""
    body = """<c:mkcalendar xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:set><d:prop><d:displayname>Aufgaben</d:displayname>
      <c:supported-calendar-component-set><c:comp name="VTODO"/></c:supported-calendar-component-set></d:prop></d:set></c:mkcalendar>"""
    login = base64.b64encode(b"test:test-passwort-1").decode()
    ask = lambda method, path, data=None: urllib.request.urlopen(urllib.request.Request(f"{CLOUD}/remote.php/dav/calendars/test/{path}", data=data, method=method,
        headers={"Authorization": f"Basic {login}", "Content-Type": "application/xml"}), timeout=20)
    ask("PROPFIND", "")
    try: ask("MKCALENDAR", "aufgaben/", body.encode())
    except urllib.error.HTTPError as e: assert e.code == 405, e  # gibt es schon


def totp(secret):
    """Der Code, den eine App jetzt zeigen würde."""
    tag = hmac.new(base64.b32decode(secret.replace(" ", "")), struct.pack(">q", int(time.time()) // 30), hashlib.sha1).digest()
    at = tag[19] & 15
    return f"{(struct.unpack('>I', tag[at:at + 4])[0] & 0x7fffffff) % 10**6:06}"


def until(check, seconds=90):
    end = time.time() + seconds
    while not check():
        assert time.time() < end, "Das hat zu lange gedauert."
        time.sleep(0.3)


if __name__ == "__main__":
    main()
