# Anmeldung über Keycloak

Wahlweise melden sich Personen über Keycloak an, zusätzlich zu E-Mail-Adresse und Passwort. Technisch ist es OpenID Connect, andere Dienste mit diesem Standard sollten auch gehen. Getestet ist Keycloak 26.4.

## In Keycloak

1. Im Realm einen Client anlegen: Typ „OpenID Connect“, Client-ID `pinboard`, „Client authentication“ an, nur „Standard flow“.
2. Als „Valid redirect URI“ genau `https://pinboard.example.org/oidc/callback` eintragen.
3. Unter „Credentials“ das Client Secret kopieren.
4. Wahlweise Rollen anlegen, etwa `pinboard` und `pinboard-admin`, und den Personen zuweisen. Es gelten Rollen des Realms und Rollen dieses Clients.
5. Wahlweise Gruppen übernehmen: beim Client unter „Client scopes“ den Eintrag `pinboard-dedicated` öffnen, „Add mapper“, „By configuration“, „Group Membership“. Als „Token Claim Name“ `groups` eintragen.

## Im Pinboard

In der `.env`, danach `docker compose up -d`:

```sh
PINBOARD_PUBLIC_URL=https://pinboard.example.org
PINBOARD_OIDC_ISSUER=https://id.example.org/realms/verein
PINBOARD_OIDC_CLIENT_ID=pinboard
PINBOARD_OIDC_CLIENT_SECRET=…
PINBOARD_OIDC_ROLE=pinboard
PINBOARD_OIDC_ADMIN_ROLE=pinboard-admin
PINBOARD_OIDC_GROUPS=groups
```

| Variable | Bedeutung |
|---|---|
| `PINBOARD_OIDC_ISSUER` | Adresse des Realms, muss mit `https://` beginnen. Leer: Keycloak ist aus |
| `PINBOARD_OIDC_NAME` | Name auf dem Knopf, Vorgabe „Keycloak“ |
| `PINBOARD_OIDC_ROLE` | Nur wer diese Rolle hat, darf hinein. **Leer: jede Person des Realms** |
| `PINBOARD_OIDC_ADMIN_ROLE` | Wer diese Rolle hat, gehört zur Verwaltung |
| `PINBOARD_OIDC_GROUPS` | Name der Angabe mit den Gruppen, Vorgabe `groups` |

## Verhalten

- Das erste Konto entsteht immer bei der Einrichtung im Browser, mit Passwort. So bleibt ein Weg hinein, wenn Keycloak ausfällt.
- Bei der ersten Anmeldung über Keycloak entsteht ein Konto. Gibt es die E-Mail-Adresse schon, werden beide verbunden, aber nur, wenn sie in Keycloak bestätigt ist.
- Die Verwaltungsrolle wird bei jeder Anmeldung abgeglichen. Konten mit eigenem Passwort verlieren die Verwaltung dadurch nicht.
- Eine Sitzung gilt 12 Stunden. Eine Sperre in Keycloak wirkt also spätestens dann. Sofort wirkt „Konto sperren“ im Pinboard, das macht auch die Token des Kontos ungültig.
- Abmelden beendet nur die Sitzung im Pinboard, nicht die in Keycloak.
- Gruppen aus Keycloak erscheinen im Pinboard, sobald sich das erste Mitglied anmeldet. Danach lassen sich Boards mit ihnen teilen. Untergruppen heißen wie ihr Pfad, etwa `Team/Extern`.
- Die Mitgliedschaft wird bei jeder Anmeldung abgeglichen. Wer in Keycloak aus einer Gruppe fällt, verliert den Zugriff bei der nächsten Anmeldung, spätestens nach 12 Stunden. Token des Kontos behalten bis dahin die alten Gruppen.
- Gruppen aus Keycloak und hier angelegte bestehen nebeneinander. In eine Gruppe aus Keycloak kann die Verwaltung zusätzlich jemanden aufnehmen, etwa einen Dienst.
- Command Line, MCP und Skripte benutzen weiter Token aus dem Pinboard.
- Das Zertifikat von Keycloak muss von einer öffentlich anerkannten Stelle stammen, etwa Let's Encrypt. Eine eigene Zertifizierungsstelle wird noch nicht unterstützt.
