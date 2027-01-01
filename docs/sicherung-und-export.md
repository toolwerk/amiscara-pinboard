# Sicherung und Export

## Die nächtliche Sicherung

![Liste der Sicherungen mit Jetzt sichern](bilder/sicherung.png)

Jede Nacht ab 3 Uhr kopiert der Server seine Datenbank, während er weiterläuft. Die Kopie wird geprüft, bevor sie gilt. War der Server nachts aus, holt er es beim Start nach. Unter Einstellungen, Sicherung sieht die Verwaltung alle Kopien, einen möglichen Fehler und den Knopf „Jetzt sichern“.

| Variable | Bedeutung | Vorgabe |
|---|---|---|
| `PINBOARD_BACKUP_DIR` | Ordner für die Kopien | `/data/sicherungen` |
| `PINBOARD_BACKUP_KEEP` | So viele bleiben, `0` schaltet die nächtliche aus | `14` |
| `PINBOARD_TIMEZONE` | Wonach sich „nachts“ richtet | `Europe/Berlin` |

**Was drin ist:** alle Boards, Zettel, Bilder, Dateien, Kommentare, Konten und der Verlauf. Wer eine Sicherung hat, kann alles lesen.

**Was nicht drin ist:** die Datei `pinboard.key` neben der Datenbank. Mit ihr sind die Zugangsdaten für Nextcloud, GitHub und ntfy verschlüsselt. Bewahre sie einmal getrennt auf. Ohne sie geht alles andere, nur diese Verbindungen müssen neu eingerichtet werden. [Lese-Links](lese-link.md) gelten dann weiter, ihre Adressen lassen sich aber nicht mehr anzeigen.

## Die Kopien woanders ablegen

Im selben Volume helfen Sicherungen gegen Versehen, aber nicht gegen eine kaputte Festplatte. So landen sie in einem Ordner auf dem Host, den deine übrige Datensicherung mitnimmt:

```yaml
# compose.override.yaml
services:
  pinboard:
    environment:
      PINBOARD_BACKUP_DIR: /sicherungen
    volumes:
      - ./sicherungen:/sicherungen
```

Der Container läuft ohne Root, der Ordner muss ihm gehören: `mkdir sicherungen && sudo chown 65532:65532 sicherungen`.

Die Schlüsseldatei einmal herauskopieren: `docker compose cp pinboard:/data/pinboard.key .`

## Zurückspielen

```sh
docker compose stop
docker run --rm -v amiscara-pinboard_pinboard:/data busybox sh -c '
  cd /data
  for f in pinboard.sqlite*; do mv "$f" "alt-$f"; done
  cp sicherungen/pinboard-2027-01-01-030017.sqlite pinboard.sqlite
  chown 65532:65532 pinboard.sqlite'
docker compose start
```

Der alte Stand bleibt als `alt-pinboard.sqlite` liegen. Der Name des Volumes steht in `docker volume ls`. Eine Sicherung aus einer älteren Version wird beim Start angepasst.

## Von Hand sichern

Auf dem Server, auch im laufenden Betrieb:

```sh
docker compose exec pinboard pinboard backup /data/vor-dem-umbau.sqlite
```

## Ein Board mitnehmen

Board-Optionen, „Exportieren“ lädt eine ZIP-Datei herunter. Darin sind für das Board und jedes Unterboard, das du sehen darfst:

- eine **Markdown-Datei** zum Lesen und Weiterverarbeiten, etwa in Obsidian: Spalten als Überschriften, Zettel mit Text, Fälligkeit, Zuständigen, Pfeilen und Kommentaren
- eine **JSON-Datei** mit allen Angaben, auch Farbe, Platz auf der Tafel, Icon, Wiederholung, Bereichen, Strichen und [Regeln](regeln.md)
- die Ordner `bilder` und `anhaenge`

Der Export braucht nur das Recht „Lesen“. Die ZIP-Datei lässt sich [auf jedem Pinboard wieder importieren](import.md#aus-dem-pinboard), dabei entsteht ein neues Board. Um alles auf einen alten Stand zu bringen, sind die Sicherungen da.

```sh
pinboard export Gartenhaus > gartenhaus.md
pinboard export Gartenhaus --format json --out gartenhaus.json
pinboard import gartenhaus.json
pinboard backups list
pinboard backups now
```
