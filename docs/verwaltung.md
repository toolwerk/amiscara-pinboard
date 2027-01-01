# Personen, Gruppen, Dienste

Diese Seiten sieht nur, wer zur Verwaltung gehört. Das erste Konto gehört immer dazu. Fremde Boards sieht die Verwaltung trotzdem nicht.

## Personen

![Liste der Personen](bilder/personen.png)

- **Anlegen** mit Name, E-Mail-Adresse und erstem Passwort. Jede Person bekommt eine eigene Übersicht.
- **Passwort neu setzen**, Name und Adresse ändern, zur Verwaltung machen: im Menü der Person.
- **Zweiten Faktor zurücksetzen**, wenn Handy und Notfallcodes einer Person weg sind, siehe [Zweiter Faktor](zweiter-faktor.md#handy-weg).
- **Sperren** wirkt sofort, auch für Token. Boards und Zettel bleiben, und die Sperre lässt sich aufheben. Gelöscht werden Konten nicht, damit der Verlauf stimmt.

Statt mit Passwort können sich Personen auch [mit einem Passkey](passkey.md) oder [über Keycloak](keycloak.md) anmelden. Ein neu gesetztes Passwort löscht die Passkeys und den zweiten Faktor der Person.

## Gruppen

![Zwei Gruppen mit ihren Mitgliedern](bilder/gruppen.png)

Ein Board teilst du mit einer Gruppe wie mit einer Person. Wer in die Gruppe kommt, sieht alle ihre Boards, wer geht, verliert sie. In Kommentaren ruft `@Gruppe` alle Mitglieder. Gruppen aus Keycloak erscheinen von selbst.

## Dienste

![Ein Dienst mit seinem Token](bilder/dienste.png)

Eine KI oder ein Skript bekommt ein eigenes Konto. So steht im Verlauf, wer es war, und der Dienst sieht nur die Boards, die mit ihm geteilt sind. Mehr dazu unter [MCP und API](mcp-und-api.md).

## Mein Zugang

![Eigenes Konto und eigene Token](bilder/zugang.png)

Diese Seite hat jede Person. Hier steht, mit welchem Konto du angemeldet bist und in welchen Gruppen du bist. Hier änderst du dein Passwort und legst [Passkeys](passkey.md), einen [zweiten Faktor](zweiter-faktor.md) und Token an. Ein Token arbeitet mit deinem Konto und deinen Rechten. Es erscheint nur einmal und lässt sich jederzeit widerrufen.

## Command Line

```sh
echo 'erstes-passwort' | pinboard account person "Berta Beispiel" berta@example.org
pinboard account list
pinboard account disable "Berta Beispiel"
pinboard group add Bauteam
pinboard group join Bauteam "Berta Beispiel"
pinboard member set Gartenhaus Bauteam edit --group
pinboard account service KI
pinboard token create Abendroutine --account KI
```
