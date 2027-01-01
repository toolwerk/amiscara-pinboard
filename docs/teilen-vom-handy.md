# Vom Handy auf die Tafel

![Die Seite nach dem Teilen: Titel, Board, Text und ein Foto](bilder/teilen-vom-handy.png)

Ein Artikel im Browser, ein Foto, eine Nachricht: über das Teilen-Menü des Handys wird daraus ein Zettel. Das Pinboard öffnet sich mit ausgefülltem Titel, Text und Bildern, du wählst das Board und legst an. Vorher wird nichts gespeichert. Das zuletzt gewählte Board ist beim nächsten Mal vorausgewählt.

## Android

Das Pinboard [als App installieren](als-app.md), mit Chrome, Edge oder Samsung Internet. Danach steht es im Teilen-Menü neben den anderen Apps.

- Es nimmt Texte, Links, Bilder (PNG, JPEG, GIF, WebP) und PDF, bis zu zehn Dateien und zusammen 30 MB.
- Das erste Bild wird [Titelbild](zettel.md#icon-und-titelbild), alle Bilder stehen im Text. PDFs und Bilder über 8 MB hängen als [Datei](anhaenge.md) am Zettel.
- Was du teilst, hält der Server 15 Minuten nur im Arbeitsspeicher bereit. Danach ist es weg, auch nach einem Neustart.
- Bist du nicht angemeldet, kommt zuerst die Anmeldung. Teile danach noch einmal.

Steht die App nach einem Update des Pinboards noch nicht im Teilen-Menü, hilft es, sie einmal neu zu installieren. Chrome übernimmt Neuerungen sonst erst nach ein paar Tagen.

## iPhone und iPad

Safari erlaubt installierten Webseiten diesen Weg nicht. Ein Kurzbefehl schafft ihn trotzdem:

1. App „Kurzbefehle“, neuer Kurzbefehl, Name „Pinboard“. In den Details „Im Share-Sheet anzeigen“ einschalten, als Eingabe „URLs“ und „Text“.
2. Aktion „URL codieren“ mit der **Kurzbefehleingabe**.
3. Aktion „URLs öffnen“ mit `https://pinboard.example.org/teilen?text=` und dahinter der **codierten URL** aus Schritt 2.

Teilen, „Pinboard“ antippen, fertig: Safari öffnet die Seite mit dem ausgefüllten Zettel. In Safari musst du dafür einmal angemeldet sein. Bilder gehen auf diesem Weg nicht, sie lassen sich aber im geöffneten Zettel über „Bild oder Datei“ hinzufügen.

**Ganz ohne Nachfrage** geht es mit der Aktion „Inhalte von URL abrufen“: Methode `POST` an `https://pinboard.example.org/api/v1/note_create`, Header `Authorization` mit `Bearer pin_…`, als JSON `board` und `title`. Das Token dafür legst du unter Einstellungen, [Mein Zugang](verwaltung.md) an. Es steht danach lesbar im Kurzbefehl, gib ihn also nicht weiter.

## Am Rechner

Dieselbe Seite nimmt Angaben aus ihrer Adresse: `/teilen?title=…&text=…&url=…`. Als Lesezeichen mit diesem Inhalt schickt sie die offene Seite an das Pinboard:

```
javascript:location.href='https://pinboard.example.org/teilen?url='+encodeURIComponent(location.href)+'&title='+encodeURIComponent(document.title)
```

Eine fremde Seite kann dich so zwar zu einem ausgefüllten Formular führen, aber nichts anlegen. Das geschieht erst mit deinem Klick.
