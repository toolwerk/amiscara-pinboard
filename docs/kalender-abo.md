# Kalender abonnieren

![Dialog zum Abonnieren mit einer frisch angelegten Adresse](bilder/kalender-abo.png)

Zettel mit Datum erscheinen in dem Kalender, den du ohnehin benutzt, neben Arzttermin und Müllabfuhr. Das Pinboard gibt dafür eine Adresse aus, die der Kalender von selbst immer wieder abfragt.

## Einrichten

1. Im [Kalender](kalender.md) des Pinboards auf „Abonnieren“.
2. Wählen, was hinein soll: **Meine Zettel** (zuständig oder Helfer), **Alle Boards** oder ein einzelnes Board.
3. „Abo anlegen“, dann die Adresse kopieren oder gleich „Im Kalender dieses Geräts öffnen“.

| Kalender | Wo die Adresse hingehört |
|---|---|
| Apple am Mac | Ablage, „Neues Kalenderabonnement“ |
| iPhone, iPad | Kalender, unten „Kalender“, „Hinzufügen“, „Abonnement hinzufügen“ |
| Nextcloud | Kalender, „Neuer Kalender“, „Neues Abonnement aus Link“ |
| Google Kalender | im Browser „Weitere Kalender“, „Per URL“ |
| Thunderbird | „Neuer Kalender“, „Im Netzwerk“ |
| Outlook | „Kalender hinzufügen“, „Aus dem Internet abonnieren“ |

Der Kalender muss den Server erreichen können. Google und Outlook im Netz fragen von außen, sie finden also kein Pinboard, das nur im Heimnetz läuft.

## Was im Kalender steht

- Alle offenen Zettel mit Datum. Erledigte, archivierte und Vorlagen fehlen.
- Ohne [Uhrzeit](erinnerungen.md) ganztägig, mit Uhrzeit als halbe Stunde. Beides gilt als „frei“ und blockiert nichts.
- Titel, Board, zuständige Person und Schlagworte. Der Text des Zettels bleibt im Pinboard. Ist `PINBOARD_PUBLIC_URL` gesetzt, führt ein Link zum Zettel.

Die Richtung ist einseitig: Ändern kannst du nur im Pinboard. Soll ein Zettel in beide Richtungen mit einem Kalender laufen, [verknüpf ihn mit Nextcloud](verbindungen.md#nextcloud).

**Wie schnell Änderungen ankommen,** entscheidet der Kalender. Das Pinboard schlägt eine Stunde vor. Apple lässt sich einstellen, Google nimmt sich bis zu einem Tag.

## Die Adresse ist ein Schlüssel

Wer sie kennt, liest mit, ohne Anmeldung. Gib also lieber jedem Gerät ein eigenes Abo, dann lässt sich eines löschen, ohne die anderen zu stören. Nach dem Löschen gilt die Adresse sofort nicht mehr. Die Liste zeigt, wann ein Abo zuletzt abgerufen wurde.

Ein Abo zeigt immer nur, was dein Konto gerade sehen darf. Verlierst du ein Board, verschwinden seine Zettel. Wird dein Konto gesperrt, gilt keines deiner Abos mehr. Höchstens 20 Abos je Konto sind möglich.

## Command Line

```sh
pinboard feed add                       # meine Zettel
pinboard feed add --board Gartenhaus
pinboard feed add --all
pinboard feed list
pinboard feed delete <id>
```

Über MCP lassen sich Abos auflisten und löschen, aber nicht anlegen, und die Adressen stehen dort nicht.
