# Uhrzeit und Erinnerung

![Geöffneter Zettel mit Fälligkeit, Uhrzeit und Erinnerung](bilder/uhrzeit.png)

Hat ein Zettel ein Datum, steht rechts im geöffneten Zettel darunter „Uhrzeit“. Sie ist freiwillig. Auf der Tafel heißt es dann „Morgen, 15:30“, und überfällig ist der Zettel nicht erst am nächsten Tag, sondern ab dieser Uhrzeit.

- **Anderer Tag:** Ziehst du den Zettel im [Kalender](kalender.md) auf einen anderen Tag, bleibt die Uhrzeit.
- **Wieder ganztägig:** Uhrzeit leeren. Nimmst du das Datum weg, verschwindet sie mit.
- **Wiederholen:** Ein [wiederkehrender Zettel](vorlagen-und-wiederholung.md#zettel-die-wiederkommen) behält Uhrzeit und Erinnerung.

## Erinnern

Mit der Uhrzeit kommt eine Erinnerung dazu, erst einmal „Zur Uhrzeit“. Zur Wahl stehen 5, 15 und 30 Minuten, 1 und 2 Stunden, ein Tag und eine Woche vorher, oder „Nicht“. Auf der Tafel zeigt eine Glocke statt des Kalenderblatts, dass erinnert wird.

| | |
|---|---|
| Wer sie bekommt | die zuständige Person. Gibt es keine, wer die Erinnerung eingestellt hat |
| Wo sie erscheint | in der Glocke, und auf den Wegen, die du unter [Benachrichtigungen](benachrichtigungen.md) eingeschaltet hast |
| Wann | auf die Minute in Glocke und Browser. Mail und ntfy kommen rund zwei Minuten später, und nur, wenn du sie bis dahin nicht gelesen hast |
| Nicht mehr nötig | Ist der Zettel erledigt, gelöscht oder verschoben, kommt nichts, und eine alte Erinnerung verschwindet |

Ein Zettel mit Erinnerung meldet sich nur zu dieser Zeit, nicht zusätzlich morgens um 7. War der Server zur fraglichen Zeit aus, holt er Erinnerungen der letzten zwölf Stunden nach.

## Zeitzone

Uhrzeiten gelten in der Zeitzone des Servers, `PINBOARD_TIMEZONE`, vorgegeben ist `Europe/Berlin`. Wer aus einer anderen Zeitzone auf das Board schaut, sieht dieselbe Uhrzeit wie alle.

## Nextcloud und GitHub

Ist der Zettel [mit Nextcloud verknüpft](verbindungen.md#nextcloud), geht die Uhrzeit in beide Richtungen mit. GitHub-Issues kennen keine Fälligkeit.

## Im Suchfeld

```
neu Abholen morgen um 15 Uhr
neu Probe am Freitag 19:30 @ich
48 um 9
```

Fehlt der Tag, ist das nächste Mal gemeint, dass die Uhr so steht. Hat der Zettel schon ein Datum, ändert `48 um 9` nur die Uhrzeit.

## Command Line

```sh
pinboard add "Abholen" --board Gartenhaus --due 2027-01-08 --time 15:30
pinboard edit 48 --time 16:00 --remind 30     # 30 Minuten vorher
pinboard edit 48 --remind -1                  # keine Erinnerung
pinboard edit 48 --time ""                    # wieder ganztägig
pinboard change 48 49 --due "2027-01-09 08:00"
```

Über [MCP und API](mcp-und-api.md) heißen die Felder `due` (auch `2027-01-08 15:30`), `time` und `remind` in Minuten.
