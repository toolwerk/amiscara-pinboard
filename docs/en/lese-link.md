# Read link: show a board without an account

![The board as a guest sees it](bilder/gast.png)

With a read link you show a board to people who have no account: the neighbours how far the garden shed has got, the club its programme. They open an address in the browser and can look at everything but change nothing. If they should contribute something, use a [contribution link](mitmach-link.md).

## Creating

![Dialog for a new read link](bilder/lese-link.png)

On the board “Share”, below it “Create read link”. Whoever manages the board may do that.

- **Who is it for:** a name so that you recognise it. It is in the list and in the history of the board.
- **Valid for:** 7, 30 or 90 days, one year or until you delete it.
- **If you like:** assignees and comments with names, attached files.

Then the address appears for copying. You find it again later in the same list, which also shows when the link was last opened. A board can have up to 20 read links, one for each circle of people.

## What guests see

| Always | Only if you like | Never |
|---|---|---|
| Columns, notes, arrows, areas and drawings | Assignees and comments | Archive and history |
| Text, images, checklists | Files to download | Sub-boards, only that there is one |
| Colour, icon, due date, tags | | Members, email addresses, links with other services, votes |

If a name is in the text of a note, it is visible. Only what Pinboard itself adds is hidden.

Changes reach guests after at most 15 seconds. If you are signed in and open a read link, you see the same as everybody else. That way you can check what you pass on. With the icon at the top right guests can also [print](drucken.md) the board.

## When a link ends

- Its time is up, or somebody deletes it.
- The board is in the trash. If it is restored, the link is valid again.
- Whoever created it no longer manages the board or is blocked. So no link is left that nobody is responsible for.

Deleted links can't be brought back. Simply create a new one.

## Security

The address is the key: whoever knows it gets in, even if it was passed on. Only share it if that is all right. It can't be guessed, and search engines are asked not to index it.

The full address is also in the logs of a reverse proxy if it records requests.

## Command line

```sh
pinboard read-link add "Garden shed" Neighbours --days 30
pinboard read-link add "Garden shed" "Building team" --days 0 --people --files
pinboard read-link list "Garden shed"
pinboard read-link delete <id>
```

Through MCP an AI can list and delete read links, but it can't create any or see addresses.
