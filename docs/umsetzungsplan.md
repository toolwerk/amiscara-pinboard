# Umsetzungsplan

## Stufe 1: Server

### M1 Erster Container (0.1)

- [x] Boards, Zettel, Spalten, Unterboards, Anordnungen
- [x] Erledigt-Haken, Fortschritt
- [x] Konten, Rechte pro Board, Dienste und Token
- [x] Verlauf und Rückgängig
- [x] Web-Oberfläche hell und dunkel, auch fürs Handy
- [x] Command Line und MCP
- [x] Docker-Image
- [x] Icon und Titelbild pro Zettel
- [x] Anmeldung über Keycloak, wahlweise
- [x] Logo
- [ ] Im Alltag ausprobieren und die gemischte Anordnung verfeinern
- [x] Boards als Baum, vollständige Command Line

### M2 Live-Zusammenarbeit

- [x] Änderungen sofort zeigen statt alle vier Sekunden nachfragen
- [x] Sehen, wer gerade auf der Tafel ist
- [x] Hinweis, wenn zwei Personen denselben Text bearbeiten

### Gruppen und Verwaltung

- [x] Gruppen, lokal und aus Keycloak
- [x] Personen, Gruppen und Dienste im Browser verwalten

### M3 Nextcloud

- [x] Zettel als Aufgabe, als Kalendereintrag oder als beides (CalDAV)

### M4 GitHub

- [x] Zettel mit einem Issue verknüpfen, beide Richtungen
- [x] Regel für gleichzeitige Änderungen
- [x] Ganzes Board mit einem Repo verbinden
- [ ] Mit einem echten Repo ausprobieren

### M5 Alltag im Team (0.5)

- [x] Zuständige Person und „Meine Zettel“
- [x] Kommentare mit @Name, wahlweise mit GitHub
- [x] Benachrichtigungen im Browser, per Mail und ntfy
- [x] Nächtliche Sicherung, Export pro Board
- [x] Handbuch für jede Funktion, Bilder per Skript

### M6 Viele Zettel (0.6)

- [x] Schlagworte, Filter, Mehrfachauswahl
- [x] Archiv, auch von selbst
- [x] Wiederkehrende Zettel, Board-Vorlagen, Kopieren
- [x] Mehrere Zettel nacheinander diktieren, als App installierbar

### M7 Zeichnen und Anhängen (0.7)

- [x] Pfeile zwischen Zetteln
- [x] Benannte Bereiche auf der Tafel
- [x] Dateianhänge

### M8 Von außen (0.8)

- [x] Lese-Link für Leute ohne Konto
- [x] Anmelden mit Passkey

### M9 Überblick und Tempo (0.9)

- [x] Kalender über alle Boards
- [x] Wochenrückblick, auf Wunsch montags per Mail
- [x] Befehlsleiste im Suchfeld

### M10 Umziehen und Besprechen (0.10)

- [x] Import aus Trello, Nextcloud Deck und dem eigenen Export
- [x] Präsentieren, Bereich für Bereich
- [x] Abstimmen mit Punkten

### M11 Von selbst (0.11)

- [x] Regeln pro Board

### M12 Genauer im Team (0.12)

- [x] Höchstzahl pro Spalte (#31)
- [x] Zeitgesteuerte Regeln (#35)
- [x] Recht „Kommentieren“ (#29)
- [x] Helfer neben der zuständigen Person (#28)

### M13 Nach draußen (0.13)

- [x] Drucken und PDF (#26)
- [x] Webhooks (#36)
- [x] Zweiter Faktor für die Anmeldung mit Passwort (#37)

### M14 Zur rechten Zeit (0.14)

- [x] Uhrzeit und Erinnerung (#23)
- [x] Kalender-Abo (#25)
- [x] Verblassen, was liegen bleibt (#15)
- [x] Teilen vom Handy (#17)

### M15 Alle machen mit (0.15)

- [x] Mitmach-Link mit Eingang und QR-Code (#27)
- [x] Freihand zeichnen (#33)

### M16 Hilfe und Post (0.16)

- [x] KI direkt am Board (#19)
- [x] Mail ans Board (#21)

### M17 Ordnung und Runden (0.17)

- [x] Aufräumen per Knopf (#39)
- [x] Workshop-Modus mit Uhr und verdeckten Zetteln (#40)
- [x] Ein Zettel auf mehreren Boards (#41)
- [x] Eigene Felder mit Summe (#42)

### Bis 1.0

- [x] Oberfläche auf Englisch (#12), 0.18
- [ ] Fertiges Image veröffentlichen (#10)

### Danach (1.2)

- [ ] Mitteilungen aufs Gerät (#45)
- [ ] Ohne Netz arbeiten (#43)
- [ ] Board als Ordner mit Markdown-Dateien (#44)

## Stufe 2: Apps (1.1)

- [ ] Datenmodell für Offline-Arbeit prüfen
- [ ] Apps für Mac, Windows und iOS
- [ ] iCloud-Abgleich zwischen Mac und iOS
- [ ] Verbindung der Apps zum Server
