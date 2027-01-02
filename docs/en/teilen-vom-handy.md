# From your phone to the canvas

![The page after sharing: title, board, text and a photo](bilder/teilen-vom-handy.png)

An article in the browser, a photo, a message: the share menu of your phone turns it into a note. Pinboard opens with title, text and images filled in, you choose the board and create the note. Nothing is saved before that. The board you chose last is preselected next time.

## Android

[Install Pinboard as an app](als-app.md), with Chrome, Edge or Samsung Internet. After that it is in the share menu next to the other apps.

- It takes texts, links, images (PNG, JPEG, GIF, WebP) and PDF, up to ten files and 30 MB together.
- The first image becomes the [cover image](zettel.md#icon-and-cover-image), all images are in the text. PDFs and images over 8 MB are attached to the note as a [file](anhaenge.md).
- The server keeps what you share for 15 minutes, only in memory. After that it is gone, also after a restart.
- If you are not signed in, the sign-in page comes first. Share again after that.

If the app is not in the share menu after an update of Pinboard, it helps to install it again once. Otherwise Chrome only takes over changes after a few days.

## iPhone and iPad

Safari doesn't allow installed websites to do this. A shortcut manages it anyway:

1. App “Shortcuts”, new shortcut, name “Pinboard”. In the details switch on “Show in Share Sheet”, with “URLs” and “Text” as input.
2. Action “URL Encode” with the **Shortcut Input**.
3. Action “Open URLs” with `https://pinboard.example.org/teilen?text=` followed by the **encoded URL** from step 2.

Share, tap “Pinboard”, done: Safari opens the page with the note filled in. You must have signed in once in Safari. Images don't work this way, but you can add them in the open note through “Image or file”.

**Without any question** it works with the action “Get Contents of URL”: method `POST` to `https://pinboard.example.org/api/v1/note_create`, header `Authorization` with `Bearer pin_…`, and `board` and `title` as JSON. You create the token for it under Settings, [My access](verwaltung.md). It is then readable in the shortcut, so don't pass the shortcut on.

## On a computer

The same page takes details from its address: `/teilen?title=…&text=…&url=…`. A bookmark with this content sends the open page to Pinboard:

```
javascript:location.href='https://pinboard.example.org/teilen?url='+encodeURIComponent(location.href)+'&title='+encodeURIComponent(document.title)
```

So another website can lead you to a form that is filled in, but it can't create anything. That only happens with your click.
