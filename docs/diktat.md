# Zettel diktieren

## Nur den Titel

![Schnelleingabe, der Titel wird gerade gesprochen](bilder/diktat-titel.png)

Auf dem Board `D` drücken und den Titel sagen. Nach der Pause ist der Zettel angelegt, das Board bleibt offen. In der Meldung unten kannst du ihn gleich öffnen. Wer beim Diktieren tippt, beendet das Diktat und macht von Hand weiter.

**Mehrere nacheinander:** Mit dem Haken „Mehrere nacheinander diktieren“ hört das Pinboard nach jedem Titel weiter zu und listet auf, was es angelegt hat. Sagst du nichts mehr, schließt es sich. Der Haken bleibt für das nächste Mal.

Das Mikrofon in der Werkzeugleiste und am Handy unten rechts tut dasselbe.

## Den Text

![Geöffneter Zettel, dessen Text gerade diktiert wird](bilder/diktat.png)

Im offenen Zettel schreibt `D` oder „Text diktieren“ mit, bis du es beendest oder 30 Sekunden lang nichts sagst. Das Gesagte landet an der Schreibmarke. Auch [Kommentare](zustaendige-und-kommentare.md) haben ein Mikrofon.

| Gesagt | Geschrieben |
|---|---|
| „neue Zeile“ | neue Zeile, in einer Liste oder Checkliste der nächste Punkt |
| „neuer Absatz“ | Leerzeile |
| „Punkt“, „Komma“, „Fragezeichen“, „Ausrufezeichen“, „Doppelpunkt“ | das Zeichen |

„Der Punkt“ oder „Punkt 3“ bleiben Wörter. Mit englischer Oberfläche hört das Pinboard Englisch, mit „new line“, „new paragraph“, „full stop“ oder „period“, „comma“ und so weiter.

## Was der Browser braucht

- **Spracherkennung:** Sie kommt vom Browser. Chrome, Edge und Safari bringen eine mit. Browser ohne, etwa Firefox, zeigen das Mikrofon nicht.
- **HTTPS:** Das Mikrofon gibt es nur unter `https://` oder `localhost`.
- **Wohin die Aufnahme geht:** Chrome und Edge können auf dem Gerät erkennen, wenn das Sprachpaket geladen ist. Das Pinboard bietet das an und sagt beim Diktieren, welcher Fall gerade gilt. Sonst kann der Browser die Aufnahme an seinen Hersteller schicken. Der Server des Pinboards bekommt nur den fertigen Text.

Getestet ist das Diktat mit Chromium und einer nachgebauten Spracherkennung, noch nicht mit jedem Browser.

Die Tasten `N` und `D` lassen sich unter Einstellungen, [Darstellung](darstellung.md) abschalten.
