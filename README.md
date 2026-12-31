# Amiscara Pinboard

Kanban-Board und Notizzettel auf einer großen Tafel. Zettel hängen frei oder stecken in Spalten, und jeder Zettel kann selbst wieder ein Board sein. Läuft als ein Docker-Container auf dem eigenen Server. Alles, was mit der Maus geht, geht auch per Command Line und MCP.

![Board mit drei Spalten, freien Zetteln und einem Unterboard](docs/bilder/board-hell.png)

**Stand:** Version 0.4.3. Was noch kommt, steht im [Umsetzungsplan](docs/umsetzungsplan.md).

## Was es kann

- Zettel mit Markdown, Checklisten, Bildern, Farbe und Fälligkeitsdatum
- Anordnung pro Board: gemischt, nur Spalten oder nur frei
- Icon oder Titelbild für jeden Zettel
- Zettel in ein Board verwandeln; der Zettel zeigt dann „n von y erledigt“
- Erledigt-Haken an jedem Zettel. Gibt es eine Spalte für Erledigtes, wandert er dorthin
- Mehrere Personen gleichzeitig auf einer Tafel, mit Mauszeigern und Schutz vor gegenseitigem Überschreiben
- Boards mit Personen und Gruppen teilen, Rechte pro Board: Lesen, Bearbeiten, Verwalten
- [Nextcloud](docs/verbindungen.md#nextcloud): Zettel als Aufgabe oder Termin, in beide Richtungen
- [GitHub](docs/verbindungen.md#github): Zettel als Issue, oder ein ganzes Board mit einem Repo, in beide Richtungen
- Anmeldung mit Passwort oder wahlweise über [Keycloak](docs/keycloak.md)
- Eigene Zugänge für KI und Skripte, mit Token und eigenen Rechten
- Zettel per Diktat: Taste `D` drücken, Titel sagen, fertig. Im offenen Zettel schreibt `D` den Text mit. `N` legt einen Zettel getippt an
- Verlauf mit Rückgängig für jede Änderung, egal woher sie kam
- Tafel in alle Richtungen verschieben, Zoom von 25 bis 200 Prozent, Vollbild
- Hell und dunkel, Akzentfarbe, Untergrund und Muster wählbar

| Dunkel | Ein Zettel mit Verknüpfungen |
|---|---|
| ![Dasselbe Board im Dunkelmodus](docs/bilder/board-dunkel.png) | ![Geöffneter Zettel mit Checkliste, Aufgabe und Termin](docs/bilder/zettel.png) |

## Diktieren

![Geöffneter Zettel, dessen Text gerade diktiert wird](docs/bilder/diktat.png)

Auf dem Board öffnet `D` die Schnelleingabe: Titel sagen, nach der Pause ist der Zettel angelegt. Im offenen Zettel schreibt `D` oder „Text diktieren“ den Text mit, bis das Diktat beendet wird. „Neue Zeile“, „neuer Absatz“, „Punkt“, „Komma“, „Fragezeichen“, „Ausrufezeichen“ und „Doppelpunkt“ werden zu Zeichen. In einer Checkliste beginnt „neue Zeile“ den nächsten Punkt.

Das Diktat nutzt die Spracherkennung des Browsers und braucht `https://` oder `localhost`. Chrome und Edge können sie auf dem Gerät ausführen, wenn das deutsche Sprachpaket geladen ist, das Pinboard bietet das an. Sonst kann der Browser die Aufnahme an seinen Hersteller schicken. Der Server des Pinboards bekommt nur den fertigen Text. Browser ohne Spracherkennung, etwa Firefox, zeigen das Mikrofon nicht.

## Einrichten

Es gibt noch kein fertiges Image zum Herunterladen, der Container wird selbst gebaut:

```sh
git clone https://github.com/toolwerk/amiscara-pinboard
cd amiscara-pinboard
scripts/toolwerk-dist.sh     # holt die Oberflächen-Bausteine, braucht Zugriff auf toolwerk/toolwerk-ui
cp .env.example .env         # Adresse und Port anpassen
docker compose up -d --build
```

Danach `http://localhost:8080` öffnen und das erste Konto anlegen. Das am besten sofort erledigen: Bis dahin kann es jeder tun, der die Adresse erreicht.

Hinter einem Reverse Proxy mit HTTPS `PINBOARD_PUBLIC_URL` auf die öffentliche Adresse setzen.

| Variable | Bedeutung | Vorgabe im Container |
|---|---|---|
| `PINBOARD_PUBLIC_URL` | Öffentliche Adresse | leer |
| `PINBOARD_LISTEN` | Adresse und Port im Container | `0.0.0.0:8080` |
| `PINBOARD_DATA` | Ordner für die Daten | `/data` |
| `PINBOARD_LOG`, `PINBOARD_LOG_FORMAT` | Ausführlichkeit, `text` oder `json` | `info`, `text` |

**Neue Version einspielen:** `git pull`, `scripts/toolwerk-dist.sh`, dann `docker compose up -d --build`. Die Daten bleiben, die Datenbank wird beim Start angepasst.

**Sicherung:** Alle Daten liegen im Volume unter `/data`, auch der Schlüssel `pinboard.key` für die Verbindungen. Container anhalten, Volume kopieren, wieder starten.

**Passwort vergessen:** `docker compose exec -T pinboard pinboard reset-password name@example.org`, das neue Passwort kommt über die Standardeingabe.

## Command Line

Das Programm im Container ist zugleich die Command Line. Ein Token gibt es unter Einstellungen, Mein Zugang. Die Command Line arbeitet mit dem Konto, zu dem das Token gehört.

```sh
export PINBOARD_URL=https://pinboard.example.org PINBOARD_TOKEN=pin_…
pinboard whoami
pinboard boards
pinboard add "Lampe tauschen" --board Dorfkino --due 2027-01-08
pinboard move 48 --column "In Arbeit"
pinboard done 48
pinboard undo Dorfkino
```

`pinboard ops` listet alle Vorgänge, `pinboard call` ruft jeden davon mit JSON auf.

## MCP

Für eine KI unter Einstellungen, Dienste einen Dienst mit Token anlegen und ihn auf den gewünschten Boards freigeben. Dann zum Beispiel:

```sh
claude mcp add --transport http pinboard https://pinboard.example.org/mcp --header "Authorization: Bearer pin_…"
```

Konten, Token, Passwörter und Verbindungen lassen sich über MCP bewusst nicht anlegen.

## Entwickeln

```sh
scripts/toolwerk-dist.sh
cargo test
cargo run -p pinboard-app -- serve
```

Ohne Zugriff auf Toolwerk UI laufen die Tests mit `PINBOARD_WITHOUT_TOOLWERK=1`. Die Oberfläche hat dann kein Aussehen.

- [Konzept](docs/konzept.md)
- [Architektur](docs/architektur.md)
- [Umsetzungsplan](docs/umsetzungsplan.md)
- [Keycloak](docs/keycloak.md)
- [Nextcloud und GitHub](docs/verbindungen.md)
- [Mockups](docs/mockups/README.md)
- [Logo](docs/logo/README.md)

## Lizenz

[AGPL-3.0](LICENSE)
