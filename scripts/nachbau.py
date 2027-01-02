"""Gerade so viel KI und Postfach, wie durchspielen.py und bilder.py brauchen.

Die KI antwortet wie ein Dienst mit der Schnittstelle von OpenAI, das Postfach
spricht IMAP ohne Verschlüsselung. Beide hören nur auf diesem Rechner.
"""
import json, re, socketserver, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

TASKS = [("Zelt beim Verleih reservieren", "Größe klären: Reichen 120 Plätze?"), ("Stromanschluss mit dem Bauhof klären", ""), ("Helfer für den Aufbau finden", "Mindestens sechs, am Freitag ab 16 Uhr"), ("Untergrund prüfen und Heringe besorgen", "")]
NOTES = [("Plakate bis 15. Februar drucken lassen", "Entwurf kommt von Berta.", ["Werbung"]), ("Getränke: Angebot der Brauerei einholen", "", []), ("Musikverein fragt nach einer Bühne", "Mindestens 6 mal 4 Meter.", [])]
SUMMARY = """Das Board sammelt alles für das **Dorffest**. Die Planung läuft, das meiste ist noch offen.

**Überfällig oder hängt**

- „Bühne aufbauen“ hat noch niemanden, der sich kümmert

**Als Nächstes**

- Strom legen und Bänke holen"""


class Ki(BaseHTTPRequestHandler):
    asked = []

    def log_message(self, *_): pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        Ki.asked.append(body)
        form = body["response_format"]["json_schema"]["schema"]["required"][0]
        answer = {"tasks": {"tasks": [{"title": t, "body": b} for t, b in TASKS]}, "notes": {"notes": [{"title": t, "body": b, "tags": g} for t, b, g in NOTES]}, "text": {"text": SUMMARY}}[form]
        out = json.dumps({"choices": [{"finish_reason": "stop", "message": {"content": json.dumps(answer)}}]}).encode()
        self.send_response(200); self.send_header("content-length", str(len(out))); self.end_headers(); self.wfile.write(out)


class Postfach(socketserver.StreamRequestHandler):
    mails, away, folders, lock = {}, [], [], threading.Lock()

    @classmethod
    def put(cls, to, sender, subject, text, proof="dmarc=pass", more="", name="Alex Beispiel"):
        with cls.lock:
            n = max([*cls.mails, *(u for u, _ in cls.away), 0]) + 1
            head = f"Authentication-Results: mx.example.org; {proof}\r\nFrom: {name} <{sender}>\r\nTo: {to}\r\nSubject: {subject}\r\nMessage-ID: <{n}@example.org>\r\nMIME-Version: 1.0\r\n"
            cls.mails[n] = (head + (more or "Content-Type: text/plain; charset=utf-8\r\n") + "\r\n" + text).encode()
            return f"<{n}@example.org>"

    def handle(self):
        say = lambda t: self.wfile.write(t.encode() + b"\r\n")
        say("* OK bereit")
        for line in self.rfile:
            tag, command = line.decode().rstrip("\r\n").split(" ", 1)
            uid = int(m[1]) if (m := re.match(r"UID (?:FETCH|MOVE) (\d+)", command)) else 0
            with self.lock:
                if command == "CAPABILITY": say("* CAPABILITY IMAP4rev1 MOVE")
                elif command.startswith("LIST"): [say(f'* LIST () "/" "{f}"') for f in ["INBOX", *self.folders]]
                elif command.startswith("CREATE"): self.folders.append(command.split('"')[1])
                elif command.startswith("SELECT"): say("* OK [UIDVALIDITY 1] gut")
                elif command.startswith("UID SEARCH"): say("* SEARCH " + " ".join(map(str, self.mails)))
                elif "RFC822.SIZE" in command: say(f"* 1 FETCH (RFC822.SIZE {len(self.mails[uid])})")
                elif "BODY.PEEK" in command: self.wfile.write(f"* 1 FETCH (BODY[] {{{len(self.mails[uid])}}}\r\n".encode() + self.mails[uid] + b")\r\n")
                elif command.startswith("UID MOVE"): self.mails.pop(uid); self.away.append((uid, command.split('"')[1]))
            say(f"{tag} OK fertig")


class _Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True


def start(ki, imap):
    """Startet beide und gibt zurück, was der Server dafür an Variablen braucht."""
    for s in (ThreadingHTTPServer(("127.0.0.1", ki), Ki), _Server(("127.0.0.1", imap), Postfach)):
        threading.Thread(target=s.serve_forever, daemon=True).start()
    return {"PINBOARD_IMAP_HOST": "127.0.0.1", "PINBOARD_IMAP_PORT": str(imap), "PINBOARD_IMAP_SECURITY": "none", "PINBOARD_IMAP_USER": "pinboard", "PINBOARD_IMAP_PASSWORD": "geheim",
            "PINBOARD_MAIL_ADDRESS": "pinboard@example.org", "PINBOARD_MAIL_AUTHSERV": "mx.example.org"}
