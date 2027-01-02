# MCP and API

Everything that works in the browser also works here: it is the same list of operations with the same permissions. Undo also works for everything an AI has done.

## Access of its own

1. Under Settings, [Services](verwaltung.md#services) create a service, for example “AI”, and a token for it.
2. [Share](zusammenarbeit.md) the boards you want with the service. It doesn't see any others.

Or create a token for your own account under “My access”. Then the AI works with all your permissions and under your name.

## MCP

Streamable HTTP at `/mcp`. In Claude Code:

```sh
claude mcp add --transport http pinboard https://pinboard.example.org/mcp --header "Authorization: Bearer pin_…"
```

After that you can say, for example, “What is due this week?”, “Create the points from the minutes as notes and give them to the people” or “Sum up the comments on note 48”. The descriptions of the operations are in German, which doesn't stop an AI from answering in English.

The buttons directly on the board are described in [AI on the board](ki.md).

An AI can be the assignee and can be called with `@AI`, or whatever you named the service. `assigned_list` and `notification_list` show what it has to do.

Accounts, tokens, passwords, passkeys, the [second factor](zweiter-faktor.md), [read links](lese-link.md), [contribution links](mitmach-link.md), [webhooks](webhooks.md), [calendar subscriptions](kalender-abo.md), the [address for emails](mail-ans-board.md), the service for the [AI on the board](ki.md), connections and the targets of notifications can't be set up through MCP, on purpose. An AI should not be able to get itself further access.

## API

Every operation is a `POST` with JSON:

```sh
curl https://pinboard.example.org/api/v1/note_create \
  -H "Authorization: Bearer pin_…" -H "Content-Type: application/json" -H "Accept-Language: en" \
  -d '{"board": "Garden shed", "title": "Get roofing felt", "due": "2027-01-08", "assignee": "Berta Example"}'
```

`Accept-Language: en` gives you messages in English, without it they are in German.

Files also work without Base64: `POST /anhaenge/48?name=Quote.pdf` with the content as `application/octet-stream` attaches one, `GET /anhaenge/<id>` downloads it, both with the same token.

If a script should react to changes, it doesn't have to keep asking: that is what [webhooks](webhooks.md) are for.

Errors come with a fitting status code and `{"error": {"code": "…", "message": "…"}}`. Boards and accounts can be given by id or exact name.

The server provides the full description (OpenAPI 3.1) at `/api/openapi.json`. `pinboard ops` shows it as a short list.
