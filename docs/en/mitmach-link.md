# Contribution link: contributions without an account

![The page on a phone, next to it the poster with a QR code](bilder/mitmachen.png)

Wishes for the village fair, questions at the meeting, ideas for the programme: through a contribution link people write something for a board without signing in. What they write waits in the inbox. Only when somebody approves it does it hang on the canvas as a note.

## Creating

![Dialog for a new contribution link](bilder/mitmach-link.png)

On the board “Share”, below it “Create contribution link”. Whoever manages the board may do that.

- **Heading and a few words about it:** are shown on the page and on the poster.
- **Approved contributions go** loose on the canvas, into an [area](pfeile-und-bereiche.md#areas) or into a column. In an area Pinboard puts the notes side by side in free places.
- **Colour** of the notes, and how long the link is **valid**: one day to 90 days, or until you delete it.
- **Ask for the name:** the field may stay empty.
- **Let people see the board:** adds the button “View board”. It shows the same as a [read link](lese-link.md) without extras. If it is off, nobody sees anything of the board.

Then you copy the address or open the **poster**: a page with heading, QR code and address, to print or for the projector. A board can have up to 20 contribution links.

## The inbox

![The inbox with three contributions](bilder/eingang.png)

If something is waiting, the top of the board says “3 contributions are waiting”. Everybody who may edit the board sees the inbox.

- **Approve** turns it into a note. The first line becomes the title, the rest the text, and a name stands below it as “From …”. [Rules](regeln.md) of the board apply as with any new note.
- **Reject** takes the contribution away.
- **All** at once works too, up to 200 in one step.

Both are in the [history](boards.md#history-and-undo) and can be undone. Then the contribution waits again. Rejected contributions are deleted after 30 days.

Whoever created the link gets a [notification](benachrichtigungen.md) when something arrives. As long as it is unread, no further one comes, even if a hundred people write.

## Protection

- A contribution has at most 1000 characters and contains only text, no images or files.
- Per link at most 60 contributions arrive per minute, and at most 500 wait at the same time. After that the page asks for a little patience.
- The same text twice within ten minutes counts as one contribution.
- An `@name` in a contribution notifies nobody.
- Text, name and time are stored. Pinboard doesn't record internet addresses and devices. A reverse proxy in front of it may do so in its logs.

A link ends like a read link: when its time is up, when somebody deletes it, or when the person who created it no longer manages the board. What has arrived until then stays in the inbox.

For the QR code to contain the right address, `PINBOARD_PUBLIC_URL` must be correct. The phones in the hall must be able to reach the server.

## Command line

```sh
pinboard join add "Summer party" "What is missing?" --area Wishes --days 7 --show-board
pinboard join list "Summer party"
pinboard join inbox "Summer party"
pinboard join accept 12 13
pinboard join refuse 14
pinboard join delete <id>
```

Through MCP an AI can read, approve and reject the inbox, but it can't create links or see addresses. Contributions come from strangers, and Pinboard tells it so.
