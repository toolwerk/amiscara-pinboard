# Changelog

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

## [0.1.4] - 2026-12-31

### Hinzugefügt

- Vollbild: nur die Tafel, ohne Menü und Kopfleiste

## [0.1.3] - 2026-12-31

### Hinzugefügt

- Tafel am Hintergrund anfassen und in alle Richtungen verschieben. Zettel und Spalten können auch links und oberhalb des bisherigen Randes liegen

### Geändert

- Das Muster des Untergrunds bewegt sich mit der Tafel
- „Alles zeigen“ rückt die Zettel in die Mitte

## [0.1.2] - 2026-12-31

### Hinzugefügt

- Zoom der Tafel von 25 bis 200 Prozent, mit „Alles zeigen“ und Strg oder Cmd plus Mausrad

### Geändert

- Endgültiges Logo: drei Spalten mit einem angehefteten Zettel

### Behoben

- Schräge Zettel wanderten bei jedem Verschieben um einen Pixel

## [0.1.1] - 2026-12-31

### Hinzugefügt

- Icon und Titelbild für jeden Zettel. Das Icon erscheint bei Boards auch im Menü
- Anmeldung über Keycloak oder einen anderen Dienst mit OpenID Connect, wahlweise
- Logo, vorläufig

### Behoben

- Zettel blieben nach einer schnellen Bewegung an der Maus hängen und verloren ihre Position

## [0.1.0] - 2026-12-31

### Hinzugefügt

- Boards, Zettel, Spalten und Unterboards mit Fortschritt „n von y erledigt“
- Anordnung pro Board: gemischt, nur Spalten, nur frei
- Erledigt-Haken mit automatischem Umzug in die Spalte für Erledigtes
- Konten, Dienste, Token und Rechte pro Board
- Verlauf und Rückgängig
- Web-Oberfläche, Command Line, REST-API und MCP über dieselben Vorgänge
- Docker-Image ohne Root, ein Volume, Einrichtung im Browser
