# Zweiter Faktor

![Einrichten mit QR-Code und Feld für den ersten Code](bilder/zweiter-faktor.png)

Mit einem zweiten Faktor fragt die Anmeldung nach dem Passwort noch nach einem Code aus einer App. Ein erratenes oder anderswo gestohlenes Passwort reicht dann nicht mehr.

Noch sicherer und bequemer ist ein [Passkey](passkey.md), denn den kann auch keine nachgemachte Seite abfangen. Beides zusammen geht: Der Passkey für jeden Tag, Passwort mit Code als Rückweg.

## Einrichten

1. Einstellungen, „Mein Zugang“, „Zweiter Faktor“, „Einrichten“ und das Passwort noch einmal eingeben.
2. Das Bild mit einer Authenticator-App scannen. Das kann auch ein Passwortmanager sein, es gilt der übliche Standard (TOTP). Ohne Kamera gibst du den Schlüssel von Hand ein.
3. Den Code eintippen, den die App zeigt. Erst damit ist der zweite Faktor an.
4. Die **zehn Notfallcodes** sichern, am besten nicht auf demselben Handy.

![Zehn Notfallcodes](bilder/notfallcodes.png)

## Anmelden

Nach E-Mail-Adresse und Passwort fragt die Seite nach dem Code. Jeder Code gilt etwa eine Minute und nur einmal. Nach fünf falschen ist eine Viertelstunde Pause.

Nicht gefragt wird bei der Anmeldung mit Passkey, über [Keycloak](keycloak.md) und bei Token für Command Line, MCP und API. Wer schon angemeldet ist, bleibt es.

## Handy weg

- Ein **Notfallcode** anstelle des Codes bringt dich hinein. Jeder gilt einmal. Wie viele übrig sind, steht unter „Mein Zugang“, dort machst du auch neue.
- Sind auch die weg, kann die **Verwaltung** unter Personen „Zweiten Faktor zurücksetzen“. Setzt sie dein Passwort neu, ist der zweite Faktor ebenfalls aus. Sie sollte sich vorher vergewissern, dass die Bitte wirklich von dir kommt.
- Kommt niemand aus der Verwaltung mehr hinein, hilft auf dem Server [`reset-password`](einrichten.md#passwort-vergessen).

Ausschalten kannst du ihn unter „Mein Zugang“ mit Passwort und Code.

## Für alle verlangen

Wer den Server betreibt, macht den zweiten Faktor mit einer Variable zur Pflicht:

```sh
PINBOARD_REQUIRE_SECOND_FACTOR=true
```

Nach dem Neustart richtet ihn jede Person, die sich mit Passwort anmeldet, bei der nächsten Anmeldung ein. Wer bisher nur ein Passwort hatte, wird dafür einmal abgemeldet. Ausschalten geht dann nicht mehr.

## Gut zu wissen

- Die Uhr des Servers muss stimmen. Geht sie mehr als eine halbe Minute falsch, passt kein Code.
- Der Schlüssel liegt verschlüsselt in der Datenbank. Spielst du eine [Sicherung](sicherung-und-export.md) ohne die passende `pinboard.key` zurück, helfen nur noch Notfallcodes oder die Verwaltung.

## Command Line

```sh
pinboard second-factor status
pinboard second-factor reset "Berta Beispiel"   # nur für die Verwaltung
```

Einrichten geht nur im Browser.
