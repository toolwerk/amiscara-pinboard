# Voting with dots

![Board with a running vote, some notes carry dots](bilder/abstimmen.png)

What do we do first? As on a flip chart, everybody gets a few sticky dots and spreads them over the notes.

## Starting

Board options, “Vote”. Whoever may edit the board may do that.

- **Question:** is shown above the board. Without one it is called “Vote”.
- **Dots per person:** 1 to 20, three are common.
- **Secret vote:** every person sees only their own dots until the vote has ended. So nobody looks where many dots already are.

At most one vote runs on each board.

## Sticking dots

The plus on a note sticks a dot, several on the same note are allowed. A click on your dots takes one away again. At the top you see how many you have left and how many people have taken part.

Everybody with access to the board can take part, even those who may only read, as well as services such as an AI. Guests with a [read link](lese-link.md) see nothing of the vote.

**Pinboard shows nobody who voted for what,** not the administration either and not in the history. It has to be in the database so that every person can change their dots. So whoever gets at the database or a [backup](sicherung-und-export.md) can find out. And whoever watches an open vote while only one person is sticking dots can guess whose they are. That is what the secret vote is for.

If a note is deleted or archived, everybody gets their dots on it back as long as the vote is running.

## Result

![The same board after sorting, the result is on the notes](bilder/abstimmen-ergebnis.png)

“End” shows the total on every note. After that:

- **Sort by result** puts what most people want at the top of each column. Loose notes swap places, but only within their area. Ties keep their order.
- **Hide** takes result and dots off the board. The next vote also replaces the old result.

Starting, ending, sorting and hiding are in the history and can be undone. Whoever undoes “End” lets the vote go on.

The [export](sicherung-und-export.md#taking-a-board-with-you) doesn't contain the vote.

## Command line and MCP

```sh
pinboard poll start "Garden shed" --title "What first?" --dots 3 --hidden
pinboard poll vote 48 2             # two dots on note 48, 0 takes them away
pinboard poll end "Garden shed"     # also shows the result
pinboard poll sort "Garden shed"
pinboard poll clear "Garden shed"
```

Through MCP the operations are called `poll_start`, `poll_vote`, `poll_end`, `poll_sort` and `poll_clear`. `board_get` shows the current state.
