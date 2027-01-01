# Anmelden mit Passkey

![Anmeldeseite mit dem Knopf für Passkeys](bilder/anmelden.png)

Ein Passkey ersetzt beim Anmelden das Passwort. Du bestätigst mit Finger, Gesicht oder dem Code deines Geräts. Es gibt nichts zu tippen und nichts, was sich auf einer nachgemachten Seite abgreifen ließe.

## Einrichten

![Mein Zugang mit einem Passkey](bilder/zugang.png)

1. Einstellungen, „Mein Zugang“, „Passkey anlegen“.
2. Einen Namen vergeben und das Passwort noch einmal eingeben. So kann niemand an einem offenen Browser heimlich einen eigenen anlegen.
3. Auf dem Gerät bestätigen.

Ab dann steht auf der Anmeldeseite „Mit Passkey anmelden“ bereit. Die E-Mail-Adresse brauchst du dafür nicht.

Ob der Passkey auch auf deinen anderen Geräten da ist, entscheidet dein Passwortspeicher: Der iCloud-Schlüsselbund, der Google Passwortmanager und 1Password etwa gleichen ihn ab. Sonst legst du je Gerät einen an, bis zu 20 je Konto.

## Gut zu wissen

- Das **Passwort bleibt gültig**. Es ist der Weg hinein, wenn ein Gerät fehlt.
- **Gerät verloren:** den Passkey unter „Mein Zugang“ löschen. Er gilt sofort nicht mehr. Auf dem Gerät selbst entfernst du ihn in dessen Passwörtern.
- Das Passwort lässt sich mit einem [zweiten Faktor](zweiter-faktor.md) schützen. Mit dem Passkey wird danach nicht gefragt, er ist schon beides.
- Setzt die Verwaltung dein **Passwort neu**, verschwinden alle deine Passkeys und du legst sie neu an. Änderst du dein Passwort selbst, bleiben sie.
- Wer sich über [Keycloak](keycloak.md) anmeldet und hier kein eigenes Passwort hat, richtet Passkeys dort ein.

## Voraussetzungen

- Die Seite läuft mit **HTTPS** unter einem Namen, und `PINBOARD_PUBLIC_URL` nennt genau diese Adresse. Mit einer IP-Adresse geht es nicht, das erlauben die Browser nicht.
- Ein Passkey gehört zu dieser Adresse. **Ändert sich der Name des Servers**, gelten die alten nicht mehr und müssen neu angelegt werden. Mit dem Passwort kommst du weiter hinein.
- Zum Ausprobieren geht auch `http://localhost`, solange keine öffentliche Adresse gesetzt ist.

Fehlt der Knopf, ist eine dieser Bedingungen nicht erfüllt. Unter „Mein Zugang“ steht dann, welche.

## Command Line

```sh
pinboard passkey list
pinboard passkey delete <id>
```

Anlegen geht nur im Browser, weil nur dort das Gerät gefragt werden kann.
