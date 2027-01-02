# Suchen und ausführen

![Das Suchfeld legt einen Zettel mit Datum und Schlagwort an](bilder/befehlsleiste.png)

Strg oder Cmd und `K` springt in das Feld oben, von überall. Es sucht wie bisher in Titeln, Texten und Schlagworten aller Boards, und es führt auch etwas aus. Was passieren wird, steht vorher in der Liste. Eingabe nimmt den markierten Eintrag, die Pfeiltasten wählen einen anderen.

Die Beispiele gelten für die deutsche Oberfläche. Auf Englisch versteht das Feld Englisch, siehe die [englische Seite](en/befehlsleiste.md).

## Zettel anlegen

Mit `neu` oder `+` am Anfang:

```
neu Lampe tauschen
neu Popcorn kaufen in Dorfkino morgen #Technik @ich
+ Rasen mähen in 2 Wochen
```

Der Zettel landet auf dem genannten Board, sonst auf dem offenen, sonst auf deiner Übersicht. Die Angaben dürfen in beliebiger Reihenfolge stehen:

| Angabe | Beispiele |
|---|---|
| Datum, am Ende | `heute`, `morgen`, `übermorgen`, `Freitag`, `am 5.3.`, `bis 31.12.2027`, `in 3 Tagen`, `in zwei Wochen` |
| Uhrzeit, am Ende | `15 Uhr`, `um 9`, `um 15:30`, auch zusammen: `morgen um 15 Uhr` |
| Board, am Ende | `in Dorfkino`, auch der Anfang des Namens, wenn er eindeutig ist |
| Schlagwort | `#Technik` |
| Zuständig | `@ich`, `@Berta Beispiel` |

Datum, Uhrzeit und Board zählen nur am Ende. „Guten Morgen Runde planen“ bleibt also ein Titel. Ein Datum ohne Jahr meint den nächsten Tag, der so heißt, ein Wochentag den nächsten nach heute.

## Einen Zettel ändern

Jeder Zettel hat eine Nummer, sie steht oben im geöffneten Zettel.

```
48                   öffnen, erledigen, selbst übernehmen
48 erledigt
48 am Freitag
48 um 15 Uhr
48 @Berta Beispiel #Eilig
48 nach In Arbeit    in eine Spalte oder auf ein anderes Board
48 löschen
```

Jede dieser Änderungen lässt sich mit „Rückgängig“ zurücknehmen.

## Seiten und Schalter

Ein paar Buchstaben genügen: `Kalender`, `Rückblick`, `Fällig`, `Dunkles Design`, `Papierkorb`, `Board anlegen`, `Boards importieren`. Ist ein Board offen, auch `Verlauf`, `Teilen`, `Archiv`, `Regeln`, `Zettel verblassen lassen`, `Spalte anlegen`, `Vollbild`, `Zeichnen`, `Eingang`, `Präsentieren`, `Abstimmung beginnen`, `Board drucken`, `Webhooks` und `Rückgängig`.

## Nur suchen

Alles, was keinem dieser Muster folgt, ist eine Suche. `#Garten` findet nur das Schlagwort. Willst du nach etwas suchen, das mit „neu“ beginnt, lass das Wort weg.
