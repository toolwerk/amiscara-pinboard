# Setting up and updating

Pinboard is one container with one SQLite file. It needs no other database.

## Starting

There is no ready-made image to download yet, you build the container yourself. You need Docker with Compose and access to `toolwerk/toolwerk-ui`.

```sh
git clone https://github.com/toolwerk/amiscara-pinboard
cd amiscara-pinboard
scripts/toolwerk-dist.sh     # gets the parts of the interface
cp .env.example .env         # set address and port
docker compose up -d --build
```

If port 8080 is already taken, enter another one in `.env` at `PINBOARD_PORT`.

## The first account

![Form for the first account](bilder/einrichten.png)

Open `http://localhost:8080` and create the first account. It belongs to the administration. Best do that right away: until then anybody who can reach the address can do it. After that the [administration](verwaltung.md) creates more people.

## Behind a reverse proxy

Set `PINBOARD_PUBLIC_URL` to the public address, for example `https://pinboard.example.org`. With `https://` the sign-in cookie is only sent encrypted. The address is also used in the links of emails and ntfy.

HTTPS is needed for [dictation](diktat.md), [passkeys](passkey.md) and system notifications of the browser. For live collaboration the proxy must not buffer answers under `/api/live`. With nginx, Caddy and Traefik there is nothing to set for this. To attach [files](anhaenge.md) up to 25 MB, the proxy must accept requests of that size, in nginx with `client_max_body_size 30m;`. HTTP/2 is recommended, otherwise a browser keeps at most six connections open at a time.

## Variables

| Variable | Meaning | Default |
|---|---|---|
| `PINBOARD_PUBLIC_URL` | Public address, needed for emails and [passkeys](passkey.md) | empty |
| `PINBOARD_PORT` | Port on the host, only in `compose.yaml` | `8080` |
| `PINBOARD_LISTEN` | Address and port in the container | `0.0.0.0:8080` |
| `PINBOARD_DATA` | Folder for the data | `/data` |
| `PINBOARD_LOG` | `error`, `warn`, `info` or `debug` | `info` |
| `PINBOARD_LOG_FORMAT` | `text` or `json` | `text` |
| `PINBOARD_TIMEZONE` | Time zone for [times](erinnerungen.md), “in the morning” and “at night” | `Europe/Berlin` |
| `PINBOARD_REQUIRE_SECOND_FACTOR` | `true`: whoever signs in with a password needs a [second factor](zweiter-faktor.md) | `false` |
| `PINBOARD_WEBHOOK_HOSTS` | Computers in your own network that [webhooks](webhooks.md#services-in-your-own-network) may go to, separated by commas | empty |
| `PINBOARD_BACKUP_…` | [Backup](sicherung-und-export.md) | every night, 14 kept |
| `PINBOARD_SMTP_…` | [Email](benachrichtigungen.md#email) | off |
| `PINBOARD_IMAP_…`, `PINBOARD_MAIL_…` | [Email to the board](mail-ans-board.md#setting-up-the-mailbox) | off |
| `PINBOARD_OIDC_…` | [Keycloak](keycloak.md) | off |

The [AI on the board](ki.md#setting-up-a-service) needs no variable, it is set up in the browser. Neither does the [language](darstellung.md#language).

## Installing a new version

```sh
git pull
scripts/toolwerk-dist.sh
docker compose up -d --build
```

The data stays. The database is adapted when the server starts; after that the only way back to the older version is a [backup](sicherung-und-export.md). So before a larger jump, press “Back up now” under Settings, Backup.

## Forgotten password

The administration resets it under Settings, People. If nobody has access any more, it works on the server:

```sh
echo 'the-new-password' | docker compose exec -T pinboard pinboard reset-password name@example.org
```

Both also delete the passkeys and the [second factor](zweiter-faktor.md) of the person.
