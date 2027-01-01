# Regeln pro Board

![Drei Regeln eines Boards, eine davon angehalten](bilder/regeln.png)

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
- **Fällig** in so vielen Tagen, 0 ist heute
- **In eine andere Spalte** verschieben
- **Farbe** ändern
- **Schlagworte** dazugeben oder wegnehmen

Mehreres zusammen geht auch. Wer schon zuständig ist, bleibt es, und ein vorhandenes Datum bleibt ebenfalls stehen. Soll die Regel beides ersetzen, hake „Auch ersetzen, was schon da ist“ an.

## Gut zu wissen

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
pinboard rule off ID           # anhalten, on schaltet sie wieder ein
pinboard rule delete ID
```

Über MCP heißen die Vorgänge `rule_list`, `rule_create`, `rule_update` und `rule_delete`.
