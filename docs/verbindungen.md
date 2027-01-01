# Nextcloud und GitHub

![Eigene Verbindungen zu einer Nextcloud und zu GitHub](bilder/verbindungen.png)

Jede Person verbindet ihr eigenes Konto unter Einstellungen, Verbindungen. Danach lassen sich Zettel verknüpfen: im geöffneten Zettel unter „Verknüpft“.

Der Abgleich läuft in beide Richtungen. Änderungen aus dem Pinboard gehen nach wenigen Sekunden hinaus, Änderungen von dort kommen spätestens nach einer Minute an. Das Pinboard muss dafür nicht aus dem Internet erreichbar sein, es braucht nur selbst Zugang zu den Diensten.

**Wenn beide Seiten dasselbe ändern:** Titel, Text, erledigt und Fälligkeit werden einzeln verglichen. Nur wenn beide Seiten dasselbe Feld geändert haben, gilt die Fassung von dort. Die aus dem Pinboard steht im Verlauf, mit „Zurück“ gilt sie wieder.

**Wer was darf:** Eine Verbindung gehört einer Person, nur sie kann darüber verknüpfen. Einen verknüpften Zettel ändern können alle mit Schreibrecht auf dem Board, und das geht mit dem Konto der Person hinaus, der die Verbindung gehört.

Bilder bleiben im Pinboard.

Neue Kalender, Aufgabenlisten und Repos erscheinen von selbst: Sie werden neu eingelesen, sobald jemand einen Zettel öffnet oder verknüpft, und sonst alle zehn Minuten.

## Nextcloud

1. In Nextcloud unter Einstellungen, Sicherheit ein App-Passwort erstellen.
2. Im Pinboard Adresse, Benutzername und App-Passwort eintragen.

| | Aufgabe | Termin |
|---|---|---|
| Wohin | Liste, die Aufgaben aufnimmt | Kalender |
| Abgeglichen | Titel, Text, erledigt, Fälligkeit mit Uhrzeit | Titel, Text, Tag, Uhrzeit |
| Ohne Fälligkeit | bleibt, ohne Datum | wartet, bis der Zettel ein Datum hat |

- Ohne [Uhrzeit](erinnerungen.md) sind Termine ganztägig, mit Uhrzeit dauern sie eine halbe Stunde. Wer in Nextcloud eine andere Dauer, einen Ort oder eine Erinnerung einträgt, behält sie, auch wenn der Tag oder die Uhrzeit sich im Pinboard ändert. Die Erinnerungen beider Seiten sind unabhängig voneinander.
- Trägt jemand in Nextcloud eine Uhrzeit ein, steht sie danach auch am Zettel, umgerechnet in die Zeitzone des Servers.
- Wird der Zettel gelöscht oder die Verknüpfung gelöst, verschwinden Aufgabe und Termin aus Nextcloud. Mit „Rückgängig“ kommen sie wieder.
- Wird der Eintrag in Nextcloud gelöscht, bleibt der Zettel und die Verknüpfung endet.
- Getestet mit Nextcloud 32. Andere Server mit CalDAV sind nicht vorgesehen.

## GitHub

1. Bei GitHub ein „Fine-grained token“ anlegen, die Repos auswählen und bei „Issues“ Lesen und Schreiben erlauben.
2. Im Pinboard das Token eintragen.

- **Einzelner Zettel:** Wird zu einem neuen Issue oder hängt sich an ein vorhandenes. Erledigt heißt geschlossen.
![Ein Board mit einem Repo verbinden](bilder/github-repo.png)

- **Ganzes Board:** Board-Optionen, „Mit GitHub-Repo verbinden“. Alle offenen Issues werden zu Zetteln, neue kommen dazu. Pull Requests nicht.
- **Neue Zettel als Issue** gibt es nur, wenn das beim Verbinden angehakt ist. In einem öffentlichen Repo liest sie jeder. Ein Zettel wird erst zum Issue, wenn er einen eigenen Titel hat und eine Minute lang nicht geändert wurde.
- Wird ein Zettel gelöscht, bleibt das Issue offen und kommt nicht wieder herein.
- Labels und Zuständige werden nicht abgeglichen.

### Kommentare

![Zettel mit Kommentaren aus GitHub und aus dem Pinboard](bilder/github-issue.png)

Kommentare gehen nur mit, wenn jemand es einschaltet: beim Verknüpfen, am Issue im geöffneten Zettel (Sprechblasen) oder für ein ganzes Repo in den Board-Optionen. **In einem öffentlichen Repo liest sie jeder.**

- Hinaus geht nur, was nach dem Einschalten geschrieben wird. Frühere Kommentare aus dem Pinboard bleiben hier.
- Herein kommen alle Kommentare des Issues, auch ältere. Für ältere gibt es keine Benachrichtigung.
- Alles geht mit dem Konto hinaus, dem die Verbindung gehört. Bei anderen Personen steht deshalb ihr Name davor: „**Berta Beispiel:**“.
- `@Name` meint Leute im Pinboard. Bei GitHub löst es keine Nachricht an einen Fremden mit demselben Namen aus.
- Hier geändert oder gelöscht ändert und löscht auch dort. Umgekehrt kommen Änderungen an, Löschungen nicht: Ein bei GitHub gelöschter Kommentar bleibt im Pinboard stehen.
- Der Abgleich ist gegen ein nachgebautes GitHub getestet, noch nicht gegen das echte.

## Command Line

```sh
pinboard connect nextcloud https://cloud.example.org name   # App-Passwort über die Standardeingabe
pinboard connect github                                     # Token über die Standardeingabe
pinboard connect list
pinboard sync 48 task
pinboard sync 48 issue --target besitzer/repo
pinboard repo set Software besitzer/repo --comments
pinboard sync-comments LINK              # LINK steht in: pinboard note 48
```
