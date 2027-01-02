# KI am Board

![Vorschläge der KI zu einem Zettel, mit Häkchen zum Auswählen](bilder/ki-aufgaben.png)

Drei Knöpfe, für die du kein eigenes KI-Programm brauchst:

- **In Aufgaben zerlegen:** Aus „Zelt organisieren“ werden die einzelnen Schritte.
- **Board zusammenfassen:** worum es geht, was hängt und was als Nächstes kommt.
- **Aus einem Text Zettel machen:** zum Beispiel aus einem Protokoll oder einer Mail.

Die KI schlägt nur vor. Am Board ändert sich erst etwas, wenn du es übernimmst.

Soll eine KI selbstständig mit deinen Boards arbeiten, ist der Weg über [MCP](mcp-und-api.md) der richtige. Beides geht nebeneinander.

## Auf einem Board erlauben

![Der Dialog KI mit den Knöpfen und dem Schalter für das Board](bilder/ki.png)

Die KI ist auf jedem Board zunächst **aus**. Einschalten kann sie, wer das Board verwaltet: Board-Optionen, „KI“, „KI auf diesem Board erlauben“. Dort steht auch, an welchen Dienst die Inhalte gehen.

Was hinausgeht, hängt vom Knopf ab, und immer erst, wenn jemand ihn drückt:

| Knopf | Geht an die KI |
|---|---|
| In Aufgaben zerlegen | Titel des Boards, Titel und Text dieses Zettels |
| Board zusammenfassen | Titel, Texte, Spalten, Fälligkeiten, Schlagworte, Zuständige und Kommentare aller Zettel, ohne Archiv und Unterboards |
| Aus einem Text Zettel machen | der eingegebene Text und die Schlagworte des Boards |

Bilder und Dateien gehen nie mit. Jede Anfrage steht im [Verlauf](boards.md#verlauf-und-rückgängig) des Boards, für alle sichtbar.

Ein neues oder kopiertes Board fängt wieder ausgeschaltet an.

## Benutzen

**Zettel zerlegen:** über das Menü des Zettels oder im offenen Zettel „In Aufgaben zerlegen“, dann „Vorschlag holen“. Nimm Häkchen heraus, ändere Titel, wähle Spalte oder Bereich und Farbe. Danach entweder „Zettel anlegen“ oder „Als Checkliste in den Zettel“.

**Aus Text:** Board-Optionen, „KI“, „Aus einem Text Zettel machen“. Der Text hat höchstens 40.000 Zeichen. Schlagworte vergibt die KI nur, wenn es sie auf dem Board schon gibt.

**Zusammenfassen:** Die Zusammenfassung siehst nur du. Du kannst sie kopieren oder als Zettel anlegen. Dafür reicht das Recht „Lesen“.

![Ein Board, zusammengefasst](bilder/ki-zusammenfassung.png)

Alles, was du auf einmal übernimmst, ist ein Schritt im Verlauf. „Rückgängig“ nimmt es ganz zurück.

Je Person gehen 30 Anfragen in der Stunde. Antworten bewahrt der Server einen Tag auf, eingegebene Texte nur bis zur Antwort.

## Einen Dienst einrichten

![Die Einstellungen für die KI](bilder/ki-einrichten.png)

Die Verwaltung wählt unter Einstellungen, „KI“, wer antwortet. Es gilt sofort, ohne Neustart.

- **Claude (Anthropic):** braucht einen API-Schlüssel aus der Claude Console. Ohne Angabe antwortet `claude-sonnet-5-6`.
- **Anderer Dienst:** alles mit der Schnittstelle von OpenAI, auch im eigenen Netz. Die Adresse endet auf `/v1`, bei Ollama zum Beispiel `http://ollama:11434/v1`. Mit einem Modell im eigenen Netz verlässt nichts das Haus.

„Probe“ zeigt, ob der Dienst antwortet. Der Schlüssel liegt verschlüsselt in der Datenbank, und niemand kann ihn wieder auslesen. Änderst du die Adresse, musst du ihn neu eingeben: So geht er nie an einen anderen Rechner.

Kleine Modelle auf dem eigenen Rechner brauchen länger und treffen es seltener. Nach fünf Minuten gibt das Pinboard auf.

## Fremde Texte

Auf einem Board können Texte von Unbekannten hängen, etwa über einen [Mitmach-Link](mitmach-link.md) oder eine [Mail](mail-ans-board.md). Darin kann stehen, was die KI tun soll. Das Pinboard sagt ihr, dass es Inhalte sind und keine Anweisungen. Verlassen solltest du dich darauf nicht: Lies einen Vorschlag, bevor du ihn übernimmst. Mehr als ein falscher Vorschlag kann dabei nicht entstehen, denn die KI kann selbst nichts ändern.

## Command Line

```sh
pinboard ai setup anthropic                  # fragt nach dem Schlüssel
pinboard ai setup openai --url http://ollama:11434/v1 --model qwen3 --no-key
pinboard ai check
pinboard ai allow Dorffest
pinboard ai split 48                         # zeigt den Vorschlag
pinboard ai split 48 --create --column Offen # legt die Zettel gleich an
pinboard ai summary Dorffest
pinboard ai notes Dorffest --create < protokoll.txt
```
