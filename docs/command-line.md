# Command Line

Das Programm `pinboard` ist Server und Command Line in einem. Alles, was im Browser geht, geht auch hier.

## Vorbereiten

Ein Token unter Einstellungen, [Mein Zugang](verwaltung.md#mein-zugang) anlegen. Dann:

```sh
export PINBOARD_URL=https://pinboard.example.org
export PINBOARD_TOKEN=pin_…
pinboard whoami
```

Ohne das Programm auf dem eigenen Rechner geht es auch im Container:

```sh
docker compose exec -e PINBOARD_TOKEN=pin_… pinboard pinboard boards
```

Mit `cargo build --release` entsteht es unter `target/release/pinboard`, auch für den Mac.

## Ein Tag mit dem Pinboard

```sh
pinboard mine
pinboard add "Lampe tauschen" --board Dorfkino --column Offen --due 2027-01-08 --assignee ich
pinboard move 48 --column "In Arbeit"
pinboard comment add 48 "@Berta Beispiel, die Leiter steht im Keller"
pinboard done 48
pinboard undo Dorfkino
```

## Alle Befehle

Boards, Spalten, Personen und Gruppen gibst du mit ihrem Namen an, Zettel mit ihrer Nummer. Zusätzliche Angaben zeigt `--help` hinter jedem Befehl. Passwörter und Token kommen immer über die Standardeingabe, damit sie nicht in der Befehlsliste der Shell landen.

### Boards

| Befehl | Wirkung |
|---|---|
| `boards` | Listet die Boards mit Fortschritt |
| `show <BOARD>` | Zeigt ein Board |
| `new-board <TITLE>` | Legt ein Board an |
| `copy-board <BOARD> [TITLE]` | Legt ein Board aus einem vorhandenen oder einer Vorlage an |
| `template <BOARD>` | Macht ein Board zur Vorlage, mit --off wieder zu einem gewöhnlichen |
| `rename-board <BOARD> <TITLE>` | Benennt ein Board um |
| `arrange <BOARD> <ARRANGEMENT>` | Stellt die Anordnung eines Boards um: gemischt, nur Spalten, nur frei |
| `archive list <BOARD>` | Listet, was im Archiv liegt |
| `archive done <BOARD>` | Legt alle erledigten Zettel ins Archiv |
| `archive auto <BOARD> <DAYS>` | Räumt Erledigtes künftig nach so vielen Tagen von selbst weg, 0: nicht mehr |
| `fade <BOARD> <DAYS>` | Lässt Zettel verblassen, an denen so viele Tage nichts geschehen ist. 0: nicht mehr |
| `delete-board <BOARD>` | Legt ein Board in den Papierkorb |
| `trash list` | Listet gelöschte Boards |
| `trash restore <ID>` | Stellt ein Board wieder her, id aus `trash list` |
| `column add <BOARD> <TITLE>` | Legt eine Spalte an |
| `column rename <BOARD> <COLUMN> <TITLE>` | Benennt eine Spalte um |
| `column done <BOARD> <COLUMN>` | Macht die Spalte zur Spalte für Erledigtes, mit --off wieder zu einer gewöhnlichen |
| `column limit <BOARD> <COLUMN> <MAX>` | Legt fest, wie viele Zettel die Spalte höchstens haben soll, 0 hebt das auf |
| `column delete <BOARD> <COLUMN>` | Löscht die Spalte, ihre Zettel bleiben |
| `member list <BOARD>` | Listet Personen und Gruppen mit ihrem Recht |
| `member set <BOARD> <WHO> <ROLE>` | Gibt oder ändert ein Recht. Mit --group ist WHO der Name einer Gruppe |
| `member remove <BOARD> <WHO>` | Nimmt ein Recht weg |
| `history <BOARD>` | Zeigt den Verlauf eines Boards |
| `undo <BOARD>` | Nimmt die letzte eigene Änderung zurück oder eine bestimmte aus dem Verlauf |
| `rule list <BOARD>` | Listet die Regeln eines Boards |
| `rule add --when <WHEN> <BOARD>` | Legt eine Regel an |
| `rule off <ID>` | Hält eine Regel an |
| `rule on <ID>` | Schaltet sie wieder ein |
| `rule delete <ID>` | Löscht eine Regel |
| `hook list <BOARD>` | Listet die Webhooks eines Boards mit ihren letzten Zustellungen |
| `hook add <BOARD> <NAME> <URL>` | Legt einen an und zeigt das Geheimnis für die Signatur, nur dieses eine Mal |
| `hook edit <ID>` | Ändert Adresse oder Ereignisse |
| `hook off <ID>` | Hält einen Webhook an |
| `hook on <ID>` | Schaltet ihn wieder ein |
| `hook test <ID>` | Schickt eine Probe |
| `hook delete <ID>` | Löscht einen Webhook |
| `poll start <BOARD>` | Beginnt eine Abstimmung |
| `poll vote <NOTE> <DOTS>` | Klebt so viele eigene Punkte auf einen Zettel, 0 nimmt sie weg |
| `poll end <BOARD>` | Beendet die Abstimmung und zeigt das Ergebnis |
| `poll sort <BOARD>` | Ordnet die Zettel nach dem Ergebnis |
| `poll clear <BOARD>` | Nimmt Abstimmung und Punkte vom Board |
| `tidy <BOARD>` | Räumt die freien Zettel eines Boards auf |
| `field list <BOARD>` | Listet die eigenen Felder eines Boards mit ihren Summen |
| `field add <BOARD> <NAME>` | Gibt dem Board ein Feld |
| `field edit <ID>` | Ändert ein Feld, id aus `field list` |
| `field delete <ID>` | Löscht ein Feld |
| `field set <NOTE> <VALUES>...` | Füllt Felder eines Zettels aus: Betrag=380 Ort=Halle. Ohne Wert wird es geleert |
| `workshop start <BOARD>` | Beginnt eine Runde |
| `workshop add <BOARD> <MINUTES>` | Gibt mehr Zeit |
| `workshop end <BOARD>` | Beendet die Runde und deckt auf |
| `export <BOARD>` | Gibt ein Board als Text aus, zum Lesen oder mit allen Angaben |
| `import <FILE>` | Legt Boards aus einer Datei an: Export des Pinboards (ZIP oder JSON), Trello oder Nextcloud Deck (JSON) |

### Zettel

| Befehl | Wirkung |
|---|---|
| `add --board <BOARD> <TITLE>` | Legt einen Zettel an |
| `add-many <BOARD>` | Legt mehrere Zettel auf einmal an, von der Standardeingabe, je Zeile ein Titel |
| `also <NOTE> <BOARD>` | Hängt einen Zettel zusätzlich auf ein weiteres Board |
| `note <NOTE>` | Zeigt einen Zettel |
| `edit <NOTE>` | Ändert einen Zettel |
| `change <NOTES>...` | Ändert mehrere Zettel eines Boards auf einmal |
| `tag [NOTE] [TAGS]...` | Listet Schlagworte, oder hängt sie an einen Zettel: tag 48 Garten Eilig. Mit --remove nimmt es sie weg |
| `move <NOTE>` | Verschiebt einen Zettel in eine Spalte, frei auf die Tafel oder auf ein anderes Board |
| `done <NOTE>` | Setzt einen Zettel auf erledigt |
| `reopen <NOTE>` | Öffnet einen erledigten Zettel wieder |
| `copy <NOTE>` | Kopiert einen Zettel |
| `delete <NOTES>...` | Löscht Zettel, auch mehrere desselben Boards |
| `assign <NOTE> [WHO]` | Gibt einen Zettel jemandem: Name, E-Mail-Adresse oder „ich“. Ohne Angabe ist niemand mehr zuständig |
| `mine` | Listet die offenen Zettel, für die du zuständig bist |
| `due` | Listet fällige Zettel |
| `calendar` | Listet Zettel mit Datum in einem Zeitraum, auch erledigte. Vorgabe: die nächsten 30 Tage |
| `feed list` | Listet deine Kalender-Abos mit ihren Adressen |
| `feed add` | Legt eines an und zeigt die Adresse. Wer sie kennt, liest mit. Ohne Angabe: deine eigenen Zettel |
| `feed delete <ID>` | Löscht ein Abo, id aus `feed list` |
| `review` | Rückblick: was erledigt wurde, was liegt und was kommt. Vorgabe: die letzten sieben Tage |
| `search <QUERY>` | Sucht in Zetteln und Boards |
| `comment add <NOTE> <TEXT>` | Schreibt einen Kommentar in Markdown. @Name benachrichtigt eine Person oder Gruppe |
| `comment edit <ID> <TEXT>` | Ändert einen eigenen Kommentar, id aus `note` |
| `comment delete <ID>` | Löscht einen Kommentar, id aus `note` |
| `image <NOTE> <FILE>` | Hängt ein Bild an einen Zettel |
| `icons` | Listet die Icons für Zettel |
| `to-board <NOTE>` | Macht aus einem Zettel ein Board |
| `link <NOTE>` | Lässt einen Zettel auf ein vorhandenes Board zeigen, ohne --board löst es den Verweis |

### Pfeile, Bereiche, Dateien

| Befehl | Wirkung |
|---|---|
| `arrow list <BOARD>` | Listet die Pfeile eines Boards |
| `arrow add <FROM> <TO>` | Zeichnet einen Pfeil von einem Zettel zu einem anderen |
| `arrow edit <ID>` | Ändert Beschriftung oder Richtung, id aus `arrow list` |
| `arrow delete <ID>` | Löscht einen Pfeil |
| `area list <BOARD>` | Listet die Bereiche eines Boards |
| `area add --x <X> --y <Y> <BOARD> <TITLE>` | Legt einen Bereich auf die freie Tafel |
| `area edit <ID>` | Ändert einen Bereich, id aus `area list` |
| `area delete <ID>` | Löscht einen Bereich, sein Inhalt bleibt |
| `ink add <BOARD> <POINTS> <POINTS>...` | Zeichnet einen Strich: x y x y …, ein Zettel ist 232 breit |
| `ink delete <BOARD> [STROKES]...` | Wischt alles Gezeichnete weg, oder nur diese Striche |
| `file add <NOTE> <FILE>` | Hängt eine Datei an einen Zettel |
| `file get <ID> <TO>` | Lädt eine Datei herunter, id aus `note` |
| `file read <ID>` | Gibt eine Textdatei aus, id aus `note` |
| `file delete <ID>` | Löscht eine Datei, id aus `note` |

### Lese-Links und Mitmach-Links

| Befehl | Wirkung |
|---|---|
| `read-link list <BOARD>` | Listet die Lese-Links eines Boards mit ihren Adressen |
| `read-link add <BOARD> <NAME>` | Legt einen an und zeigt die Adresse: Wer sie kennt, sieht das Board ohne Konto |
| `read-link delete <ID>` | Löscht einen Lese-Link, id aus `read-link list` |
| `join list <BOARD>` | Listet die Mitmach-Links eines Boards mit ihren Adressen |
| `join add <BOARD> <TITLE>` | Legt einen an und zeigt die Adresse: Dort reichen Leute ohne Konto Beiträge ein |
| `join delete <ID>` | Löscht einen Mitmach-Link, id aus `join list` |
| `join inbox <BOARD>` | Listet, was auf eine Freigabe wartet |
| `join accept <ENTRIES>...` | Gibt Beiträge frei, Nummern aus `join inbox` |
| `join refuse <ENTRIES>...` | Lehnt Beiträge ab |

### KI und Mail

Mehr dazu: [KI am Board](ki.md), [Mail ans Board](mail-ans-board.md).

| Befehl | Wirkung |
|---|---|
| `ai status` | Zeigt, welcher Dienst eingerichtet ist |
| `ai setup <KIND>` | Richtet den Dienst ein, den API-Schlüssel liest es von der Standardeingabe. Nur für die Verwaltung |
| `ai off` | Schaltet die KI für den ganzen Server aus |
| `ai check` | Prüft, ob der Dienst antwortet |
| `ai allow <BOARD>` | Erlaubt die KI auf einem Board |
| `ai forbid <BOARD>` | Verbietet sie dort wieder |
| `ai summary <BOARD>` | Fasst ein Board zusammen |
| `ai split <NOTE>` | Schlägt Aufgaben zu einem Zettel vor |
| `ai notes <BOARD>` | Macht aus einem Text von der Standardeingabe Zettel |
| `mail address <BOARD>` | Zeigt die Adresse eines Boards |
| `mail on <BOARD>` | Gibt dem Board eine Adresse oder ändert, wer schreiben darf |
| `mail renew <BOARD>` | Neue Adresse, die alte gilt dann nicht mehr |
| `mail off <BOARD>` | Nimmt dem Board die Adresse |
| `mail fetch` | Ruft das Postfach sofort ab. Nur für die Verwaltung |
| `mail refused` | Zeigt den Stand des Postfachs und was abgewiesen wurde. Nur für die Verwaltung |

### Nextcloud und GitHub

| Befehl | Wirkung |
|---|---|
| `connect list` | Listet die eigenen Verbindungen |
| `connect nextcloud <URL> <USERNAME>` | Verbindet eine Nextcloud. Liest das App-Passwort von der Standardeingabe |
| `connect github` | Verbindet GitHub. Liest das Token von der Standardeingabe |
| `connect check <ID>` | Prüft eine Verbindung neu, id aus `connect list` |
| `connect refresh` | Liest Kalender, Aufgabenlisten und Repos neu ein |
| `connect remove <ID>` | Entfernt eine Verbindung und löst alles, was darüber verknüpft ist |
| `sync <NOTE> <KIND>` | Verknüpft einen Zettel mit einer Aufgabe oder einem Termin in Nextcloud oder einem GitHub-Issue |
| `sync-comments <LINK>` | Gleicht auch die Kommentare eines verknüpften Issues ab, mit --off nicht mehr. id aus `note` |
| `unsync <LINK>` | Löst eine Verknüpfung, id aus `note` |
| `sync-now` | Startet den Abgleich mit Nextcloud und GitHub sofort |
| `repo set <BOARD> <REPO>` | Verbindet ein Board mit einem Repo (besitzer/name) |
| `repo remove <BOARD>` | Löst die Verbindung, Zettel und Issues bleiben |

### Benachrichtigungen

| Befehl | Wirkung |
|---|---|
| `inbox list` | Listet neue Benachrichtigungen |
| `inbox read [ID]` | Markiert als gelesen: eine, alle zu einem Zettel oder ohne Angabe alle |
| `notify show` | Zeigt, was eingestellt ist und ob die Probe ankam |
| `notify set` | Stellt Mail und ntfy ein. Was nicht angegeben ist, bleibt |

### Konten, nur ändern darf sie die Verwaltung

| Befehl | Wirkung |
|---|---|
| `account list` | Listet Personen und Dienste |
| `account person <NAME> <EMAIL>` | Legt eine Person an. Liest das erste Passwort von der Standardeingabe |
| `account service <NAME>` | Legt einen Dienst an, etwa für eine KI oder ein Skript |
| `account edit <ACCOUNT>` | Ändert Name, E-Mail-Adresse oder Verwaltung |
| `account password <ACCOUNT>` | Setzt das Passwort neu. Liest es von der Standardeingabe |
| `account disable <ACCOUNT>` | Sperrt ein Konto samt seinen Token |
| `account enable <ACCOUNT>` | Hebt die Sperre auf |
| `group list` | Listet Gruppen mit ihren Mitgliedern |
| `group add <NAME>` | Legt eine Gruppe an |
| `group rename <GROUP> <NAME>` | Benennt eine Gruppe um |
| `group delete <GROUP>` | Löscht eine Gruppe, Konten und Boards bleiben |
| `group join <GROUP> <ACCOUNT>` | Nimmt ein Konto in die Gruppe auf |
| `group leave <GROUP> <ACCOUNT>` | Nimmt ein Konto aus der Gruppe |
| `backups list` | Listet die Sicherungen und einen möglichen Fehler |
| `backups now` | Startet eine Sicherung sofort |

### Eigener Zugang

| Befehl | Wirkung |
|---|---|
| `whoami` | Zeigt, mit welchem Konto die Command Line arbeitet |
| `token list` | Listet die Token |
| `token create <NAME>` | Erzeugt ein Token und zeigt es einmal |
| `token revoke <ID>` | Widerruft ein Token, id aus `token list` |
| `password` | Ändert das eigene Passwort. Liest zwei Zeilen von der Standardeingabe: bisheriges und neues |
| `passkey list` | Listet die eigenen Passkeys. Anlegen geht nur im Browser |
| `passkey delete <ID>` | Löscht einen Passkey, id aus `passkey list` |
| `second-factor status` | Zeigt, ob das eigene Konto einen hat. Eingerichtet wird er im Browser |
| `second-factor reset <ACCOUNT>` | Nimmt ihn einem Konto, das Handy und Notfallcodes verloren hat. Nur für die Verwaltung |

### Alles andere

| Befehl | Wirkung |
|---|---|
| `ops` | Listet alle Vorgänge für `call` |
| `call <OP> [ARGS]` | Ruft einen beliebigen Vorgang auf, Angaben und Antwort als JSON |

`pinboard ops` listet alle Vorgänge des Servers, `pinboard call` ruft einen davon mit JSON auf:

```sh
pinboard call note_update '{"note": 48, "color": "green"}'
```

## Nur direkt auf dem Server

Diese Befehle brauchen kein Token, sondern den Datenordner.

| Befehl | Wirkung |
|---|---|
| `serve` | Startet den Server |
| `backup <FILE>` | Sichert die Datenbank sofort, direkt auf dem Server, auch im laufenden Betrieb |
| `reset-password <EMAIL>` | Setzt ein vergessenes Passwort neu, direkt auf dem Server. Liest das neue Passwort von der Standardeingabe |
| `healthcheck` | Prüft, ob der Server antwortet (für Docker) |
