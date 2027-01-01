# Kalender

![Monatsansicht mit Zetteln aus allen Boards](bilder/kalender.png)

Der Kalender in der linken Leiste zeigt alle Zettel mit Datum, über alle Boards, die du sehen darfst. Erledigte sind durchgestrichen, überfällige rot umrandet.

- **Monat oder Woche:** rechts oben umschalten. Die Woche zeigt zu jedem Zettel auch das Board und die zuständige Person.
- **Blättern** mit den Pfeilen, „Heute“ springt zurück.
- **Uhrzeit:** Steht eine am Zettel, steht sie auch hier vor dem Titel. Mehr dazu unter [Uhrzeit und Erinnerung](erinnerungen.md).
- **Abonnieren:** zeigt die Zettel [im eigenen Kalender](kalender-abo.md), etwa auf dem Handy.
- **Eingrenzen:** „Nur meine“ zeigt, wofür du zuständig bist. Daneben lässt sich ein einzelnes Board wählen. Beides merkt sich der Browser.

## Datum ändern

Zieh einen Zettel auf einen anderen Tag, und er bekommt dieses Datum. Eine Uhrzeit bleibt. „Rückgängig“ unten legt ihn zurück. Mit der Tastatur: Zettel anwählen, dann Umschalt und die Pfeiltasten. Links und rechts verschieben um einen Tag, hoch und runter um eine Woche.

Auf Boards, die du nur lesen darfst, bleiben die Zettel, wo sie sind. Ist ein Zettel mit Nextcloud verknüpft, wandert das neue Datum [auch dorthin](verbindungen.md#nextcloud).

## Zettel anlegen

Doppelklick auf einen Tag oder das Plus in seiner Ecke. Titel eingeben, Board wählen, auf Wunsch eine Uhrzeit, fertig.

Ein Klick auf einen Zettel öffnet ihn auf seinem Board. Zettel ohne Datum und Vorlagen stehen nicht im Kalender. Bei [wiederkehrenden Zetteln](vorlagen-und-wiederholung.md#zettel-die-wiederkommen) steht dort nur der nächste Termin.

## Am Handy

Dort ist der Kalender eine Liste der Tage, an denen etwas ansteht. Das Datum änderst du im geöffneten Zettel.

## Command Line

```sh
pinboard calendar                                   # die nächsten 30 Tage
pinboard calendar --from 2027-02-01 --to 2027-02-28 --board Dorfkino
pinboard calendar --mine
pinboard edit 48 --due 2027-02-12
```
