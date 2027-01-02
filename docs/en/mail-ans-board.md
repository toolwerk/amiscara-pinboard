# Email to the board

![The address of a board in the share dialog](bilder/mail-ans-board.png)

An email to the address of the board becomes a note. Forwarding is enough: the quote, the request, the photo from your phone.

- The subject becomes the title, without “Fwd:” and “Re:”. The text becomes the text.
- Images up to 8 MB appear in the text, everything else is attached to the note as a [file](anhaenge.md), up to 25 MB per file and 20 of them.
- The note goes into the first column, or loose on the canvas if there are no columns. [Rules](regeln.md) apply as with any new note.
- A reply to the same email becomes a [comment](zustaendige-und-kommentare.md) on its note, without the quoted part.
- The [history](boards.md#history-and-undo) says “by email”, and “Undo” takes the note back.

## Creating an address

On the board “Share”, at the very bottom “Email to the board”, “Create address”. Whoever manages the board may do that. If the section is missing, the server has [no mailbox](#setting-up-the-mailbox) yet.

The address contains a random part and can't be guessed. If it has got into the wrong hands, “New address” gives the board another one, and the old one stops working immediately.

## Who may write

**Only people with an account** is the default. An email is accepted if

1. the address is right,
2. the sender is the email address of an account that may edit this board, and
3. your own mail server has confirmed that it really comes from there.

The note then belongs to that person, as if they had created it themselves.

**People without an account too:** with this tick it is enough to know the address. Such notes carry the tag “Mail” and name the sender, so a rule can sort them if you like. If the sender is not confirmed, the note says so. An `@name` notifies nobody.

Pinboard never accepts automatic replies such as “I am on holiday”. Per board there are at most 60 emails an hour.

## What was rejected

![The mailbox in the settings with a rejected email](bilder/postfach.png)

Under Settings, “Mailbox”, the administration sees when it was last checked and what didn't get through, each with the reason. The senders get no answer, otherwise Pinboard could be used to flood others with emails.

## Setting up the mailbox

Pinboard is not a mail server. Every minute it fetches the emails from a mailbox that already exists, through IMAP. It doesn't have to be reachable from outside for that.

Use a **mailbox of its own** just for Pinboard, since the folder is emptied: accepted emails move to “Abgelegt”, rejected ones to “Abgewiesen”. Nothing is deleted.

One mailbox is enough for all boards. It must accept one of these two kinds of addresses:

- **With a plus:** `pinboard+k7m2x9qd4hfe@example.org` arrives at `pinboard@example.org`. Many providers can do this by themselves.
- **Whole domain** (catch-all): everything to `…@board.example.org` ends up in one mailbox.

| Variable | Meaning | Default |
|---|---|---|
| `PINBOARD_IMAP_HOST` | Computer with the mailbox, empty: no emails | empty |
| `PINBOARD_IMAP_PORT` | | `993` |
| `PINBOARD_IMAP_SECURITY` | `tls`, `starttls` (usually port 143) or `none` | `tls` |
| `PINBOARD_IMAP_USER`, `PINBOARD_IMAP_PASSWORD` | Sign-in | empty |
| `PINBOARD_IMAP_FOLDER` | Folder that is emptied | `INBOX` |
| `PINBOARD_MAIL_ADDRESS` | `pinboard@example.org` or `*@board.example.org` | empty |
| `PINBOARD_MAIL_AUTHSERV` | Name of your own mail server in its checks | empty |

The certificate of the mail server must come from a public authority.

### Genuine senders

Anybody can write any sender into an email. So mail servers use DKIM and DMARC to check whether it really comes from that domain, and write the result into the header `Authentication-Results`. Somebody could forge that as well. That is why Pinboard only believes the topmost one, and only if it carries the name in `PINBOARD_MAIL_AUTHSERV`.

To find the name, send yourself an email to the mailbox and look at its headers. In `Authentication-Results: mx.example.org; dmarc=pass …` it is `mx.example.org`. Or leave the variable empty at first: “Rejected emails” then says which name the email gives.

If your mail server writes no such line, only the setting “People without an account too” works.

## Command line

```sh
pinboard mail on "Village fair"            # creates an address and shows it
pinboard mail on "Village fair" --open     # also for people without an account
pinboard mail address "Village fair"
pinboard mail renew "Village fair"
pinboard mail off "Village fair"
pinboard mail fetch                        # check now
pinboard mail refused                      # what was rejected
```

Through MCP an AI sees whether a board has an address but not what it is, and it can't create one.
