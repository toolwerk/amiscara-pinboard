# Dictating notes

## Just the title

![Quick entry, the title is being spoken](bilder/diktat-titel.png)

Press `D` on the board and say the title. After the pause the note is created, the board stays open. You can open it right away from the message at the bottom. If you type while dictating, the dictation ends and you go on by hand.

**Several in a row:** with “Dictate several in a row” ticked, Pinboard goes on listening after each title and lists what it has created. When you say nothing more, it closes. The tick stays for next time.

The microphone in the toolbar and at the bottom right on a phone does the same.

## The text

![Open note whose text is being dictated](bilder/diktat.png)

In the open note `D` or “Dictate text” writes along until you end it or say nothing for 30 seconds. What you say goes where the cursor is. [Comments](zustaendige-und-kommentare.md) have a microphone too.

| Said | Written |
|---|---|
| “new line” | new line, in a list or checklist the next item |
| “new paragraph” | blank line |
| “full stop” or “period”, “comma”, “question mark”, “exclamation mark”, “colon” | the mark |

“The period” or “period 3” stay words. With a German interface Pinboard listens for German.

## What the browser needs

- **Speech recognition:** it comes from the browser. Chrome, Edge and Safari have one. Browsers without it, such as Firefox, don't show the microphone.
- **HTTPS:** the microphone only works under `https://` or `localhost`.
- **Where the recording goes:** Chrome and Edge can recognise speech on the device if the language pack is loaded. Pinboard offers that and says while dictating which case applies. Otherwise the browser may send the recording to its maker. The server of Pinboard only gets the finished text.

Dictation has been tested with Chromium and a simulated speech recognition, not with every browser yet.

You can switch off the keys `N` and `D` under Settings, [Appearance](darstellung.md).
