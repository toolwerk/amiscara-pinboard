# Wochenrückblick

![Rückblick mit Zahlen und den erledigten Zetteln](bilder/rueckblick.png)

Der Rückblick in der linken Leiste zeigt für eine Woche, was auf allen deinen Boards passiert ist:

| Teil | Zeigt |
|---|---|
| Erledigt | was in dieser Woche fertig wurde |
| Überfällig | offene Zettel, deren Datum vorbei ist |
| In den nächsten sieben Tagen | was als Nächstes fällig wird |
| Seit über 30 Tagen unverändert | offene Zettel ohne Datum, die niemand mehr angefasst hat |
| Neu dazugekommen | was in dieser Woche angelegt wurde |

Mit den Pfeilen blätterst du durch die Wochen. Bei älteren stehen nur „Erledigt“ und „Neu dazugekommen“, weil die anderen Teile sich auf heute beziehen. Montags öffnet sich die Seite mit der vergangenen Woche, sonst mit der laufenden.

„Nur meine“ zeigt nur Zettel, für die du zuständig bist. „Als Text kopieren“ legt alles als Markdown in die Zwischenablage, etwa für ein Protokoll oder eine Mail. Wer etwas erledigt hat, wird nicht gezählt: Der Rückblick soll die Arbeit zeigen und keine Rangliste sein.

Öffnest du einen erledigten Zettel wieder, verschwindet er aus dem Rückblick seiner Woche.

## Montags per Mail

Unter Einstellungen, Benachrichtigungen lässt sich der Rückblick abonnieren, für die eigenen Zettel oder für alle Boards. Er kommt montags nach 7 Uhr für die Woche davor, zum ersten Mal am Montag nach dem Einschalten. Gab es nichts zu berichten, kommt keine Mail. War der Server am Montag aus, holt er es am Dienstag nach.

Dafür braucht der Server einen [Mailversand](benachrichtigungen.md#mail).

## Command Line

```sh
pinboard review                                     # die letzten sieben Tage
pinboard review --from 2027-01-04 --to 2027-01-10 --board Gartenhaus
pinboard review --mine
pinboard notify set --weekly all                    # montags per Mail, off schaltet ab
```

Eine KI bekommt dasselbe mit dem Vorgang `review` und kann daraus etwa einen Bericht schreiben.
