# Notifications

![The bell with new messages](bilder/glocke.png)

The bell at the top right counts what is new. A click on a message opens the note. Opening a note marks everything about it as read.

| Occasion | Who hears about it |
|---|---|
| A note is given to somebody | the new assignee |
| Somebody is added as a helper | that person |
| `@name` in a comment or text | the person, or everybody in the group |
| New comment | the assignee, the helpers and everybody who has already commented there |
| A note is due | the assignee, otherwise whoever created the board. From 7 am, once per date |
| Contributions through a [contribution link](mitmach-link.md) | whoever created the link, once until it is read |
| [Reminder](erinnerungen.md) of a time | the assignee, otherwise whoever set the reminder |

Nobody tells you what you do yourself. If you lose access to a board, the messages about it disappear as well. Messages are deleted after 90 days.

## Outside the page too

![Settings for browser, email and ntfy](bilder/benachrichtigungen.png)

Under Settings, Notifications. Everything here is switched off until you switch it on. You can choose one by one which occasions come by email and ntfy. “Send a test” shows whether the way works. Emails and ntfy come in your [language](darstellung.md#language).

### System notifications

The browser shows a notification as long as Pinboard is open somewhere but you are somewhere else. From the background this can take up to a minute. The page must be reachable with `https://` for this.

### Review on Mondays

If you like, an email with the [weekly review](rueckblick.md) comes on Mondays. You can switch it on separately from the other emails.

## Email

Emails are collected and only sent for what is still unread after two minutes. Whoever is working in Pinboard gets none.

The mail server is set up by whoever runs the server, in `.env`:

```sh
PINBOARD_SMTP_HOST=mail.example.org
PINBOARD_SMTP_PORT=587
PINBOARD_SMTP_SECURITY=starttls
PINBOARD_SMTP_USER=pinboard@example.org
PINBOARD_SMTP_PASSWORD=…
PINBOARD_SMTP_FROM=Pinboard <pinboard@example.org>
```

| `PINBOARD_SMTP_SECURITY` | Meaning |
|---|---|
| `starttls` | Encrypted after connecting, usually port 587. Nothing goes out without encryption |
| `tls` | Encrypted from the start, usually port 465 |
| `none` | Not encrypted. Only for a mail server on the same computer or in your own network |

For the links in the emails to be right, `PINBOARD_PUBLIC_URL` must be set.

### To your phone with ntfy

[ntfy](https://ntfy.sh) is a free app for Android and iPhone that shows messages about a “topic”.

1. In the app, subscribe to a topic with a name nobody can guess.
2. Enter the address in Pinboard, for example `https://ntfy.sh/my-long-name-7f3k`.
3. “Send a test”.

On `ntfy.sh` everybody who knows the name can read along. The messages contain title, board and the beginning of the comment. If you don't want that, run your own ntfy server and enter a token for a protected topic. It is stored encrypted and not shown again.

## If something doesn't arrive

The last error is in red on the settings page. After an error the way in question pauses for five minutes and then tries again. What is older than 24 hours no longer goes out. It is still in the bell.

## Command line

```sh
pinboard inbox list
pinboard inbox read --note 48
pinboard notify show
pinboard notify set --mail true --kinds mention,due --test
pinboard notify set --ntfy https://ntfy.sh/my-topic
```

A service such as an AI reads its messages with `notification_list` through [MCP or API](mcp-und-api.md).
