# Search and do

![The search field creates a note with date and tag](bilder/befehlsleiste.png)

Ctrl or Cmd and `K` jumps to the field at the top, from anywhere. It searches the titles, texts and tags of all boards, and it also does things. The list says beforehand what will happen. Enter takes the marked entry, the arrow keys choose another one.

What follows applies when the interface is in English. In German the field understands German, see the [German page](../befehlsleiste.md).

## Creating notes

With `new` or `+` at the beginning:

```
new Replace lamp
new Buy popcorn in Village cinema tomorrow #Tech @me
+ Mow the lawn in 2 weeks
```

The note goes to the board you name, otherwise to the open one, otherwise to your overview. The details may come in any order:

| Detail | Examples |
|---|---|
| Date, at the end | `today`, `tomorrow`, `Friday`, `on 5 March`, `by Dec 31, 2027`, `in 3 days`, `in two weeks` |
| Time, at the end | `3 pm`, `at 9 am`, `at 15:30`, also together: `tomorrow at 3 pm` |
| Board, at the end | `in Village cinema`, also the beginning of the name if it is unambiguous |
| Tag | `#Tech` |
| Assignee | `@me`, `@Berta Example` |

Date, time and board only count at the end. So “Plan tomorrow together” stays a title. A date without a year means the next day with that name, a weekday the next one after today.

## Changing a note

Every note has a number, it is at the top of the open note.

```
48                   open, mark as done, take on yourself
48 done
48 on Friday
48 at 3 pm
48 @Berta Example #Urgent
48 to In progress    into a column or to another board
48 delete
```

Each of these changes can be taken back with “Undo”.

## Pages and switches

A few letters are enough: `Calendar`, `Review`, `Due`, `Dark design`, `Trash`, `Create board`, `Import boards`. If a board is open, also `History`, `Share`, `Archive`, `Rules`, `Let notes fade`, `Create column`, `Full screen`, `Draw`, `Inbox`, `Present`, `Start a vote`, `Print board`, `Webhooks` and `Undo`.

## Only searching

Everything that follows none of these patterns is a search. `#Garden` only finds the tag. If you want to search for something that begins with “new”, leave the word out.
