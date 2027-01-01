# Regeln pro Board

![Vier Regeln eines Boards, eine davon angehalten](bilder/regeln.png)

Was du bei jedem Zettel von Hand nachziehst, kann das Board selbst erledigen: Kommt ein Zettel in „In Arbeit“, wird zuständig, wer ihn dorthin schiebt. Wird er eilig, wird er rosa und ist morgen fällig.

## Anlegen

![Formular für eine Regel mit Wenn und Dann](bilder/regel-anlegen.png)

Board-Optionen, „Regeln“, „Regel anlegen“. Das darf, wer das Board bearbeiten darf. Ansehen können die Regeln alle mit Zugriff.

**Wenn ein Zettel …**

| Auslöser | Gilt auch |
|---|---|
| in eine Spalte kommt | wenn er dort angelegt wird. Umsortieren innerhalb der Spalte zählt nicht |
| neu auf dem Board ist | wenn er von einem anderen Board kommt oder als [Wiederholung](vorlagen-und-wiederholung.md#zettel-die-wiederkommen) entsteht |
| erledigt wird | egal ob per Haken, Spalte oder aus Nextcloud und GitHub |
| ein Schlagwort bekommt | wenn er schon damit angelegt wird. Groß und klein ist egal |

**Dann …**

- **Zuständig:** eine bestimmte Person, „Wer es tut“ oder niemand
- **Hilft mit:** trägt zusätzlich [Helfer](zustaendige-und-kommentare.md#helfer) ein
- **Fällig** in so vielen Tagen, 0 ist heute
- **In eine andere Spalte** verschieben
- **Farbe** ändern
- **Schlagworte** dazugeben oder wegnehmen

Mehreres zusammen geht auch. Wer schon zuständig ist, bleibt es, und ein vorhandenes Datum bleibt ebenfalls stehen. Soll die Regel beides ersetzen, hake „Auch ersetzen, was schon da ist“ an.

## Regeln nach Zeit

Drei Auslöser hängen nicht an einer Änderung, sondern an der Zeit:

| Auslöser | Beispiel |
|---|---|
| überfällig ist | Seit 3 Tagen überfällig: Farbe rosa |
| bald fällig ist | In 2 Tagen fällig: Schlagwort „Diese Woche“. Mit 0 gilt sie am Tag selbst |
| in einer Spalte liegen bleibt | Seit 14 Tagen in „In Arbeit“: nach „Offen“ verschieben |

- Sie gelten nur für offene Zettel und laufen von selbst, auch für Zettel, die es beim Anlegen der Regel schon gab.
- Jede läuft **einmal je Anlass**. Machst du rückgängig, was sie getan hat, bleibt es dabei. Erst ein neues Datum oder ein neuer Aufenthalt in der Spalte löst sie wieder aus.
- Im Verlauf stehen sie mit dem Zusatz „von selbst“ und lassen sich zurücknehmen.
- „Wer es tut“ gibt es hier nicht, denn es tut ja niemand etwas.
- Ein Tag wechselt nach der Zeitzone des Servers (`PINBOARD_TIMEZONE`). In einer Spalte zählen volle 24 Stunden.

## Gut zu wissen

- Ein Haken in Nextcloud oder ein neues Issue aus einem [verbundenen Repo](verbindungen.md#github) löst Regeln genauso aus wie ein Klick hier.
- Regeln gelten für alle Wege: Browser, Command Line, KI, Nextcloud und GitHub.
- **Rückgängig** nimmt die Änderung und das, was die Regel daraus gemacht hat, in einem Schritt zurück. Im Verlauf steht es dabei: „‚Holz‘ nach ‚In Arbeit‘ verschoben. Regel: Zuständig, Farbe“.
- **Regeln lösen keine weiteren Regeln aus.** So kann nichts im Kreis laufen. Gelten für eine Änderung mehrere Regeln, laufen sie in der Reihenfolge, in der sie angelegt wurden.
- Rückgängig, [Import](import.md) und das Kopieren eines Boards lösen keine Regeln aus.
- „Wer es tut“ passt nur, wenn jemand selbst etwas tut. Kommt die Änderung aus Nextcloud oder GitHub, bleibt die Zuständigkeit, wie sie ist.
- Hat das Board eine Spalte für Erledigtes, verschiebt keine Regel einen erledigten Zettel aus ihr heraus.
- Wird jemand durch eine Regel zuständig, kommt die übliche [Benachrichtigung](benachrichtigungen.md).
- Ein Board hat höchstens 30 Regeln.

## Anhalten und reparieren

Der Haken vor einer Regel hält sie an, ohne sie zu löschen. Fehlt inzwischen die Spalte oder hat die Person keinen Zugriff mehr, steht das in Rot unter der Regel. Alles Übrige tut sie weiter, und niemand wird dadurch beim Arbeiten aufgehalten.

Eine [Vorlage oder Kopie](vorlagen-und-wiederholung.md) bringt ihre Regeln mit, ebenso der [Export](sicherung-und-export.md#ein-board-mitnehmen) als JSON oder ZIP.

## Command Line und MCP

```sh
pinboard rule list Gartenhaus
pinboard rule add Gartenhaus --when column --column "In Arbeit" --assign actor
pinboard rule add Gartenhaus --when tag --tag Eilig --color pink --due-in 1 --overwrite
pinboard rule add Gartenhaus --when created --add-tags Neu
pinboard rule add Gartenhaus --when overdue --days 3 --color pink
pinboard rule add Gartenhaus --when resting --column "In Arbeit" --days 14 --to Offen
pinboard rule off ID           # anhalten, on schaltet sie wieder ein
pinboard rule delete ID
```

Über MCP heißen die Vorgänge `rule_list`, `rule_create`, `rule_update` und `rule_delete`.
