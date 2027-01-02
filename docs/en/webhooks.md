# Webhooks

![Two webhooks of a board with their last deliveries](bilder/webhooks.png)

A webhook reports changes of a board to another service, in the same moment, without that service having to ask. That way a finished note switches off a lamp in Node-RED or ends up in a table through n8n.

## Creating

![Form with name, address and events](bilder/webhook-anlegen.png)

Board options, “Webhooks”, “Create webhook”. Whoever manages the board may do that.

1. Enter name and address and choose the events.
2. Copy the **secret**. It is shown only once. With it the other side checks that a message really comes from your Pinboard.
3. “Continue and send a test” shows at once whether it works.

A board has at most ten webhooks. They only apply to this board, sub-boards need their own.

## Events

| Event | When |
|---|---|
| `note.created` | A note is new on the board, also when it comes from another one |
| `note.changed` | Title, text, colour, due date, assignee, helpers or tags are different |
| `note.moved` | It is in another column, in another place or on another board |
| `note.done`, `note.reopened` | Done or reopened |
| `note.deleted` | Deleted |
| `comment.created` | Somebody has commented |
| `board.changed` | Everything else: columns, rules, permissions, name |
| `test` | A test |

What counts is what happened, not how. A tick in the browser, `pinboard done`, an AI, a [rule](regeln.md) and the sync with Nextcloud trigger the same. Dots of a [vote](abstimmen.md) are never reported.

## What arrives

A `POST` with JSON:

```json
{
  "type": "note.done",
  "events": ["note.done", "note.moved"],
  "timestamp": "2027-01-08T09:30:00Z",
  "change": 512,
  "server": "https://pinboard.example.org",
  "board": {"id": "…", "title": "Garden shed"},
  "account": {"name": "Berta Example", "kind": "person"},
  "channel": "web",
  "summary": "„Order wood“ erledigt",
  "notes": [{"id": 48, "title": "Order wood", "events": ["note.done", "note.moved"], "done": true,
             "due": "2027-01-08", "column": "Done", "assignee": "Berta Example", "tags": ["Shopping"],
             "path": "/board/…?zettel=48"}],
  "more_notes": 0
}
```

- One change makes **one message**, even if it concerns several notes. `type` is the first event, `events` names all of them.
- At most 50 notes are listed one by one, `more_notes` counts the rest.
- The text of a note is missing on purpose. Whoever needs it gets it with a token through the [API](mcp-und-api.md) (`note_get`).
- With `comment.created` there is also `comment` with the text of the comment.
- `summary` is always in German, as it is stored in the history. Use `type` and `events` for decisions.
- `server` is `PINBOARD_PUBLIC_URL`, if it is set.

## Checking the signature

The headers follow [Standard Webhooks](https://www.standardwebhooks.com/), which has ready-made libraries for many languages.

| Header | Content |
|---|---|
| `webhook-id` | Id of the message, the same with every attempt |
| `webhook-timestamp` | Seconds since 1970 |
| `webhook-signature` | `v1,` and the signature in Base64 |

The signature is HMAC-SHA256 over `id.timestamp.body`. The key is the secret without `whsec_`, decoded from Base64. In Python:

```python
import base64, hashlib, hmac

def genuine(secret, headers, body):
    key = base64.b64decode(secret.removeprefix("whsec_"))
    text = f"{headers['webhook-id']}.{headers['webhook-timestamp']}.".encode() + body
    expected = base64.b64encode(hmac.new(key, text, hashlib.sha256).digest()).decode()
    return hmac.compare_digest("v1," + expected, headers["webhook-signature"])
```

Also reject messages whose time is off by more than five minutes, and remember the `webhook-id`: if the answer gets lost, the same message comes again.

## If it doesn't work

An answer with status 200 to 299 within ten seconds counts as arrived. Otherwise Pinboard tries again after 30 seconds, 5 and 30 minutes, 2, 6 and 12 hours. After that it gives up on this message. After three messages in a row given up, the webhook pauses. In the dialog you see the last ten deliveries with the reason, and switch it on again there.

The order is not guaranteed: a message that is repeated can arrive after a newer one. `change` counts up.

## Services in your own network

Webhooks only go to the internet with `https://`. Addresses in your own network are blocked, otherwise every person with a board could make the server reach devices they can't reach themselves. If n8n runs at your home, allow the computer in `.env`:

```sh
PINBOARD_WEBHOOK_HOSTS=n8n.lan,192.168.1.20
```

The name counts exactly as it stands in the address, without the port. For these computers `http://` works too. Redirects are never followed.

## Good to know

- A webhook runs under the name of whoever created or last changed it. If that person no longer manages the board, it rests until somebody else opens and saves it.
- Address and secret are stored encrypted in the database. Copies, templates and exports contain no webhooks.
- Creating and deleting are in the history but can't be undone.

## Command line

```sh
pinboard hook add "Garden shed" n8n https://n8n.example.org/webhook/abc --events note.created,note.done
pinboard hook list "Garden shed"
pinboard hook test ID
pinboard hook off ID           # pause, on switches it on again
pinboard hook delete ID
```

Through MCP an AI can list, test and delete webhooks, but it can't create or change any or see full addresses.
