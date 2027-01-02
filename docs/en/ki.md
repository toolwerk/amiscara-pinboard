# AI on the board

![Suggestions of the AI for a note, with ticks to choose from](bilder/ki-aufgaben.png)

Three buttons for which you need no AI program of your own:

- **Split into tasks:** “Organise a tent” becomes the single steps.
- **Summarise the board:** what it is about, what is stuck and what comes next.
- **Turn a text into notes:** for example from minutes or an email.

The AI only makes suggestions. Nothing on the board changes until you apply them.

If an AI should work with your boards on its own, [MCP](mcp-und-api.md) is the right way. Both can be used side by side.

## Allowing it on a board

![The AI dialog with the buttons and the setting for the board](bilder/ki.png)

AI is **off** on every board at first. Whoever manages the board can switch it on: board options, “AI”, “Allow AI on this board”. It also says there which service the content goes to.

What goes out depends on the button, and always only when somebody presses it:

| Button | Goes to the AI |
|---|---|
| Split into tasks | Title of the board, title and text of this note |
| Summarise the board | Titles, texts, columns, due dates, tags, assignees and comments of all notes, without archive and sub-boards |
| Turn a text into notes | the text you enter and the tags of the board |

Images and files never go along. Every request is in the [history](boards.md#history-and-undo) of the board, visible to everybody.

A new or copied board starts switched off again.

## Using it

**Splitting a note:** “Split into tasks” in the menu of the note or in the open note, then “Get a suggestion”. Remove ticks, change titles, choose column or area and colour. Then either “Create notes” or “Add to the note as a checklist”.

**From a text:** board options, “AI”, “Turn a text into notes”. The text may have at most 40,000 characters. The AI only gives tags that already exist on the board.

**Summarising:** only you see the summary. You can copy it or create a note from it. The permission “Read” is enough for this.

![A board in short](bilder/ki-zusammenfassung.png)

Everything you apply at once is one step in the history. “Undo” takes it back as a whole.

Each person has 30 requests an hour. The server keeps answers for one day, texts you enter only until the answer.

The AI answers in the language of the board, not of the interface.

## Setting up a service

![The settings for the AI](bilder/ki-einrichten.png)

Under Settings, “AI”, the administration chooses who answers. It applies at once, without a restart.

- **Claude (Anthropic):** needs an API key from the Claude Console. Unless you enter another one, `claude-sonnet-5-6` answers.
- **Another service:** anything with the OpenAI interface, also in your own network. The address ends in `/v1`, for Ollama for example `http://ollama:11434/v1`. With a model in your own network nothing leaves the house.

“Test” shows whether the service answers. The key is stored encrypted in the database, and nobody can read it again. If you change the address, you have to enter it again: that way it never goes to another computer.

Small models on your own computer take longer and get it right less often. After five minutes Pinboard gives up.

## Texts from strangers

A board can contain texts from strangers, for example through a [contribution link](mitmach-link.md) or an [email](mail-ans-board.md). They may say what the AI should do. Pinboard tells it that they are content and not instructions. Don't rely on that: read a suggestion before you apply it. Nothing worse than a wrong suggestion can come of it, since the AI can't change anything itself.

## Command line

```sh
pinboard ai setup anthropic                        # asks for the key
pinboard ai setup openai --url http://ollama:11434/v1 --model qwen3 --no-key
pinboard ai check
pinboard ai allow "Village fair"
pinboard ai split 48                               # shows the suggestion
pinboard ai split 48 --create --column "To do"     # creates the notes right away
pinboard ai summary "Village fair"
pinboard ai notes "Village fair" --create < minutes.txt
```
