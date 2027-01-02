# Amiscara Pinboard

Öffentliches Repo. Keine Namen von Kunden oder Personen, keine Verweise auf private Repos oder Notizen, keine Zugangsdaten.

- Konzept, Architektur und Plan: `docs/`
- Neue Funktion: zuerst ein Vorgang in `pinboard-core/src/ops`, dann Command Line und Web-Oberfläche. MCP und API entstehen von selbst. Rechte und Regeln gehören nur in den Kern.
- Jeder schreibende Vorgang steht im Verlauf und lässt sich zurücknehmen. Ausnahme: Punkte einer Abstimmung, sonst stünde dort, wer wofür gestimmt hat.
- Texte stehen im Code auf Deutsch, Kommentare auf Englisch. Jeder Text bekommt seine englische Fassung: in der Oberfläche T`…` und `assets/en.js`, am Server `pinboard-core/src/en.txt`, in den Seiten `[[…]]`. Tests nennen, was fehlt. Nichts in `T` packen, was Leute geschrieben haben.
- Oberfläche mit Toolwerk UI, Fassung in `toolwerk-ui.lock.json`. `.toolwerk/` nie einchecken. Nichts abschneiden, Kontrollkästchen statt Schalter, immer hell und dunkel ansehen.
- Keine Stile oder Skripte im HTML, die Inhaltsrichtlinie verbietet sie. Text immer über `h()`, nie über `innerHTML`.
- Vor dem Commit: `cargo clippy --all-targets -- -D warnings` und `cargo test`. Nach Änderungen an der Oberfläche auch `scripts/durchspielen.py`, neue Abläufe bekommen dort einen Schritt. Die CI kann das nicht, ihr fehlt Toolwerk UI.
- Zu jeder sichtbaren Änderung gehören: die passende Seite im Handbuch (`docs/`, Übersicht in `docs/README.md`), das README und neue Bilder. Eine neue Funktion bekommt eine ausführliche Beschreibung, bei Bedarf eine eigene Seite. Bilder nur mit `scripts/bilder.py`, damit alle denselben Stand zeigen. Dasselbe auf Englisch: `README.en.md`, `docs/en/` mit gleichen Dateinamen, Bilder mit `scripts/bilder_en.py` (Beispieltexte in `bilder_en.txt`).
- Änderungen im `CHANGELOG.md` unter „Unreleased“ eintragen.
