# Timed round with face-down notes

![A round is running: at the top the clock, on the canvas face-down notes](bilder/runde.png)

For meetings in which everybody should think for themselves first. On the board, “Board options”, “Timed round”. Whoever may edit the board may start one.

![The dialog Start round](bilder/runde-beginnen.png)

## The clock

Everybody who has the board open sees the same time running down. With “+ 1 minute” and “+ 5 minutes” you give more. When the time is up, Pinboard tells everybody, and the clock stands still until somebody ends the round.

## Writing face down

With “Write face down” new notes lie face down on the canvas. Everybody sees that something is being added, but only whoever wrote a note can read it. So nobody copies from anybody else, and the first idea doesn't steer the others.

- While a note is face down it has title, text and colour. Everything else comes after it has been turned over.
- Only whoever wrote it can move, change and delete it.
- Notes that were there before stay open.

**Turning over:** “End and turn over” turns all of them at once. With “Turn over automatically” it happens as soon as the time is up.

Face down really means hidden: the server gives the content to nobody before that, not through search, history, export, [read link](lese-link.md), [webhooks](webhooks.md), MCP or API either. Only somebody with access to the database of the server can read it. The history says who created a face-down note, so afterwards it also shows whose it is.

Start and end of a round can't be undone.

## Afterwards

Push similar notes together or [tidy up](aufraeumen.md), then [vote](abstimmen.md). If people without an account take part, the [contribution link](mitmach-link.md) fits: their contributions wait in the inbox anyway.

## Command line

```sh
pinboard workshop start "Looking back" --title "What went well?" --minutes 5 --covert --reveal
pinboard workshop add "Looking back" 2
pinboard workshop end "Looking back"
```
