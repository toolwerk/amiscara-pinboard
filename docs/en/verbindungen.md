# Nextcloud and GitHub

![Your own connections to a Nextcloud and to GitHub](bilder/verbindungen.png)

Every person connects their own account under Settings, Connections. After that notes can be linked: in the open note under “Linked”.

The sync goes both ways. Changes from Pinboard go out after a few seconds, changes from there arrive after a minute at the latest. Pinboard doesn't have to be reachable from the internet for this, it only needs access to the services itself.

**If both sides change the same thing:** title, text, done and due date are compared one by one. Only if both sides changed the same field does the version from there win. The one from Pinboard is in the history, and “Undo” makes it valid again.

**Who may do what:** a connection belongs to one person, only they can link with it. Everybody who may edit the board can change a linked note, and that goes out with the account of the person the connection belongs to.

Images stay in Pinboard.

New calendars, task lists and repos appear by themselves: they are read again as soon as somebody opens or links a note, and otherwise every ten minutes.

## Nextcloud

1. In Nextcloud, create an app password under Settings, Security.
2. In Pinboard, enter address, user name and app password.

| | Task | Event |
|---|---|---|
| Where | List that accepts tasks | Calendar |
| Synced | Title, text, done, due date with time | Title, text, day, time |
| Without a due date | stays, without a date | waits until the note has a date |

- Without a [time](erinnerungen.md) events last all day, with one half an hour. If you enter a different length, a place or a reminder in Nextcloud, it stays, even if the day or time changes in Pinboard. The reminders of both sides are independent of each other.
- If somebody enters a time in Nextcloud, it is then on the note too, converted to the time zone of the server.
- If the note is deleted or the link removed, task and event disappear from Nextcloud. “Undo” brings them back.
- If the entry is deleted in Nextcloud, the note stays and the link ends.
- Tested with Nextcloud 32. Other servers with CalDAV are not supported.

## GitHub

1. On GitHub, create a “fine-grained token”, select the repos and allow read and write for “Issues”.
2. Enter the token in Pinboard.

- **Single note:** becomes a new issue or attaches itself to an existing one. Done means closed.
![Connecting a board to a repo](bilder/github-repo.png)

- **Whole board:** board options, “Connect to a GitHub repo”. All open issues become notes, new ones are added. Pull requests are not.
- **New notes as issues** only happen if you ticked that when connecting. In a public repo everybody can read them. A note only becomes an issue once it has a title of its own and hasn't been changed for a minute.
- If a note is deleted, the issue stays open and doesn't come in again.
- Labels and assignees are not synced.

### Comments

![Note with comments from GitHub and from Pinboard](bilder/github-issue.png)

Comments only go along if somebody switches it on: when linking, at the issue in the open note (speech bubbles) or for a whole repo in the board options. **In a public repo everybody can read them.**

- Only what is written after switching it on goes out. Earlier comments from Pinboard stay here.
- All comments of the issue come in, older ones too. There is no notification for older ones.
- Everything goes out with the account the connection belongs to. So for other people their name stands in front: “**Berta Example:**”.
- `@name` means people in Pinboard. On GitHub it doesn't trigger a message to a stranger with the same name.
- What is changed or deleted here is changed and deleted there too. The other way round changes arrive, deletions don't: a comment deleted on GitHub stays in Pinboard.
- The sync has been tested against a simulated GitHub, not against the real one yet.

## Command line

```sh
pinboard connect nextcloud https://cloud.example.org name   # app password through standard input
pinboard connect github                                     # token through standard input
pinboard connect list
pinboard sync 48 task
pinboard sync 48 issue --target owner/repo
pinboard repo set Software owner/repo --comments
pinboard sync-comments LINK              # LINK is shown by: pinboard note 48
```
