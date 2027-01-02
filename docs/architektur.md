# Architektur

Ein Rust-Programm, eine SQLite-Datei. Kein weiterer Dienst.

| Crate | Aufgabe |
|---|---|
| `pinboard-core` | Datenmodell, Regeln, Rechte, Verlauf. Kennt weder HTTP noch MCP |
| `pinboard-web` | Seiten, Dateien der Oberfläche, Sitzungen, REST-API |
| `pinboard-mcp` | MCP über Streamable HTTP unter `/mcp` |
| `pinboard-sync` | Abgleich mit Nextcloud (CalDAV) und GitHub im Hintergrund |
| `pinboard-ai` | fragt das Sprachmodell, im Hintergrund |
| `pinboard-inbox` | holt Mails über IMAP ab |
| `pinboard-house` | Hausmeister im Hintergrund: Mail, ntfy, Webhooks, Fälligkeiten, Sicherung |
| `pinboard-app` | Das Programm `pinboard`: Server und Command Line |

## Eine Tabelle für alle Vorgänge

Jeder Vorgang steht einmal in `ops::OPS`: Name, Beschreibung, Schema der Angaben, Funktion. Daraus entstehen die REST-API (`POST /api/v1/<vorgang>`), die MCP-Werkzeuge und `pinboard call`. Die Web-Oberfläche nutzt dieselbe API. So kann keine Bedienung mehr oder weniger als die andere, und Rechte werden an genau einer Stelle geprüft.

Ausnahme: Konten, Token, Lese-Links, Webhooks und Verbindungen anlegen, Passwörter ändern und die Ziele von Benachrichtigungen setzen sind als `secret` markiert und erscheinen nicht in MCP. Eine KI soll sich keine weiteren Zugänge verschaffen können. Die Beschreibung der API liegt unter `/api/openapi.json`.

## Verlauf und gleichzeitige Änderungen

Der Server ist maßgeblich. Jede Änderung läuft in einer Transaktion und legt den Stand davor und danach in `changes` ab. Rückgängig stellt den Stand davor wieder her und ist selbst ein Eintrag im Verlauf.

`boards.version` zählt bei jeder Änderung hoch, auch in den Elternboards. Der Browser hält unter `/api/live` einen Strom (Server-Sent Events) offen. Der Kern meldet jede Änderung, egal ob aus Browser, Command Line, MCP oder Abgleich, und die Oberfläche holt sich den neuen Stand. Anwesenheit und Mauszeiger laufen über denselben Strom und werden nicht gespeichert. Vor jeder gemeldeten Änderung wird das Recht neu geprüft. Reißt der Strom ab, fragt die Oberfläche alle vier Sekunden nach.

**Entscheidung:** Änderungsprotokoll statt CRDT. Es ist einfacher, lässt sich nachvollziehen und reicht, solange alle mit dem Server verbunden sind. Beim Speichern eines Textes schickt der Browser mit, von welcher Fassung er ausging (`expected_body`). Steht dort inzwischen eine andere, wird nichts geschrieben und beide Fassungen stehen zur Auswahl. Für Apps, die offline arbeiten (Stufe 2), muss diese Entscheidung neu geprüft werden.

## Rechte

Ein Board ist mit Konten (`members`) und Gruppen (`board_groups`) geteilt. Die Sicht `access` liefert je Konto das höchste Recht, alle Abfragen benutzen nur sie. Gruppen aus Keycloak werden bei jeder Anmeldung neu gesetzt. Mindestens eine Person verwaltet jedes Board selbst, nicht nur über eine Gruppe.

**Lese-Links** sind kein Konto und kein Recht in `access`. Sie haben eigene Adressen unter `/lesen/`, die nur lesen können und kein Cookie beachten. Der Kern prüft bei jeder Anfrage, ob der Link noch gilt und ob sein Urheber das Board noch verwaltet. Die Antwort wird Feld für Feld zusammengestellt (`ops/open.rs`). Kommt an einem Zettel etwas Neues hinzu, bleibt es für Gäste unsichtbar, bis es dort jemand einträgt.

## Erledigt, Archiv und Wiederholung

Erledigt wird ein Zettel auf vielen Wegen: Haken, Spalte, Abgleich, mehrere auf einmal. Was daraus folgt, hängt deshalb nicht am einzelnen Vorgang. Zeitpunkt und Archiv pflegen Trigger der Datenbank, den nächsten Zettel einer Wiederholung legt eine gemeinsame Stelle in `ops/many.rs` in derselben Transaktion an. So bleibt es ein Eintrag im Verlauf und ein Schritt zurück.

## Pfeile, Bereiche und Dateien

Ein Pfeil speichert nur seine zwei Zettel, kein Board und keinen Platz. Ob er zu sehen ist, ergibt sich beim Lesen: wenn beide auf demselben Board liegen und dort auch zu sehen sind. Deshalb muss beim Verschieben, Archivieren und Löschen niemand an Pfeile denken.

Auch was in einem Bereich liegt, ist nirgends eingetragen. Der Platz der Zettel entscheidet. Beim Verschieben nimmt der Kern den Inhalt in derselben Transaktion mit.

Der Inhalt von Dateien liegt unter seiner Prüfsumme in einer eigenen Tabelle, gleiche Dateien also nur einmal. Im Verlauf stehen nur Name und Größe. Ausgeliefert werden sie immer als Download und nie mit ihrem eigenen Typ, damit im Namen des Pinboards kein fremdes HTML läuft.

Ein Strich speichert seine Ecke und seine Punkte von dort aus. Wandert er mit einem Bereich, ändert sich nur die Ecke. Vereinfacht wird die Linie schon im Browser, ein Strich hat so meist unter 50 Punkten.

## Beiträge ohne Konto

Was über einen Mitmach-Link kommt, liegt in einer eigenen Tabelle und nie bei den Zetteln. Kein anderer Vorgang muss also unterscheiden, was schon freigegeben ist. Erst `entry_accept` legt Zettel an, im Namen der Person, die freigibt. Das Einreichen selbst hat kein Konto und steht deshalb nicht im Verlauf, die Entscheidung schon.

## Regeln

Regeln hängen an keinem einzelnen Vorgang. Bevor eine Änderung in den Verlauf geschrieben wird, vergleicht `ops/rules.rs` jeden berührten Zettel mit seinem Stand davor und leitet daraus ab, was geschehen ist. So gelten sie auch für Wege, die es noch nicht gibt. Alles läuft in derselben Transaktion und ist damit ein Eintrag und ein Schritt zurück. Verglichen wird nur mit dem Stand vor dem Vorgang, deshalb löst keine Regel eine andere aus.

Erinnerungen prüft derselbe Hintergrund-Thread. Er merkt sich, bis zu welcher Minute er geschaut hat, und jede Erinnerung hat eine Kennung aus Zettel, Zeit und Person. So kommt sie genau einmal, auch nach einem Neustart. Uhrzeiten stehen ohne Zeitzone in der Datenbank und gelten in der des Servers. Erst die Abgleiche und das Kalender-Abo rechnen um.

Regeln nach Zeit ruft der Hintergrund-Thread alle 30 Sekunden auf. Die Tabelle `rule_runs` hält fest, für welches Datum oder welchen Aufenthalt in einer Spalte eine Regel schon gelaufen ist.

## Import

Jede Quelle wird zuerst in dieselbe schlichte Form gelesen, erst danach schreibt eine einzige Stelle (`ops/take.rs`) die Boards, in einer Transaktion. Eine neue Quelle braucht also nur eine Funktion zum Lesen. Aus einem ZIP werden die Namen der Einträge nur nachgeschlagen und nie zu Dateien auf dem Server, und gezählt wird beim Auspacken, nicht nach der Größe, die das ZIP behauptet.

## Abstimmen

Punkte sind die Ausnahme von der Regel, dass jeder schreibende Vorgang im Verlauf steht: Dort wäre zu lesen, wer wofür gestimmt hat. Rückgängig heißt hier, den Punkt wieder wegzunehmen. Alle offenen Boards erfahren nur, dass sich etwas geändert hat. Summen einer verdeckten Abstimmung verlassen den Kern nicht, bevor sie beendet ist.

## Zwei Sprachen

Deutsch steht im Code, Englisch in zwei Wörterbüchern, deren Schlüssel der deutsche Text ist.

- **Oberfläche:** ``T`Spalte „${titel}“ gelöscht` `` sucht `Spalte „{0}“ gelöscht` in `assets/en.js`. Geladen wird die Datei nur auf englischen Seiten. Eingesetzte Werte bleiben unberührt, so wird nie übersetzt, was Leute geschrieben haben.
- **Server:** Meldungen und Verlaufszeilen entstehen und liegen auf Deutsch. Erst an der Grenze zum Browser übersetzt `lang.rs` die Felder, in die nur der Server schreibt. Dazu vergleicht es den fertigen Satz mit den Mustern aus `en.txt`. Deshalb liest jede Person denselben Verlauf in ihrer Sprache, auch alte Einträge.
- **Welche Sprache:** Cookie `pinboard_lang`, sonst `Accept-Language`, sonst Deutsch. Das Konto merkt sich die zuletzt benutzte für Mails und für Namen, die der Server vergibt.
- **Tests** lesen den Quelltext und nennen jeden Text, dem Englisch fehlt, und jeden im Wörterbuch, den es nicht mehr gibt.

Command Line, MCP und OpenAPI sind deutsch.

## Abgleich mit Nextcloud und GitHub

Die Vorgänge schreiben nur auf, was verknüpft sein soll. Mit den Diensten spricht ein eigener Thread: kurz nach einer Änderung im Pinboard und einmal pro Minute für Änderungen dort. Das Pinboard muss dafür nicht aus dem Internet erreichbar sein.

Zu jeder Verknüpfung ist der Stand beider Seiten nach dem letzten Abgleich gespeichert. Verglichen wird jedes Feld einzeln (Titel, Text, erledigt, Fälligkeit). Hat sich eine Seite geändert, gilt sie. Haben sich beide geändert, gilt der andere Dienst, weil die Fassung aus dem Pinboard im Verlauf bleibt. Die Regel steht in `pinboard-core/src/sync.rs`.

Der Abgleich handelt im Namen des Kontos, dem die Verbindung gehört. Darf es das Board nicht mehr bearbeiten, geht nichts mehr hinaus und nichts mehr herein. Einträge in Nextcloud werden zeilenweise geändert, damit Dauer, Ort und Erinnerungen bleiben. Bilder und Dateien bleiben im Pinboard.

**Kommentare** haben eine eigene, einfachere Regel: Jeder gehört dem, der ihn geschrieben hat, also gibt es keinen Konflikt. Gespeichert ist der Text, den der andere Dienst zuletzt bekommen hat. Vor dem Senden wird ein Kommentar als unterwegs markiert. Geht die Antwort verloren, sucht der nächste Versuch erst nach ihm, statt ihn doppelt zu schreiben.

## Benachrichtigungen

Der Kern schreibt sie in derselben Transaktion wie die Änderung selbst. Die Sicht `inbox` zeigt nur, was noch gilt: Zugriff, Zettel, Kommentar und Anlass werden bei jedem Lesen geprüft, auch vor dem Versand. Der Strom unter `/api/live` sagt nur, dass es etwas Neues gibt, nicht was.

Mail und ntfy verschickt `pinboard-house` in einem eigenen Thread. Eine Nachricht gilt erst nach der Zusage des Gegenübers als gesendet. Bricht der Server genau dazwischen ab, kommt sie im schlimmsten Fall doppelt.

## Webhooks

Was zu melden ist, leitet `ops/hooks.rs` aus denselben Zeilen ab, die in den Verlauf kommen, in derselben Transaktion. Eine Meldung geht also nie verloren und nie für etwas hinaus, das gar nicht geschehen ist. Den Versand übernimmt ein eigener Thread in `pinboard-house`, damit ein langsamer Dienst keine Mail aufhält. Kommt keine Antwort, geht dieselbe Meldung mit derselben Kennung noch einmal hinaus.

Ob eine Adresse im eigenen Netz liegt, entscheidet sich beim Auflösen des Namens für genau diese Verbindung. Ein Name, der bei der Prüfung ins Internet zeigt und danach nach innen, hilft also nicht weiter.

## Zettel auf mehreren Boards, verdeckte Zettel

Jeder Platz eines Zettels ist eine eigene Zeile in `notes`, `twin` verweist auf die erste. Am Ende jedes Vorgangs gleicht `ops/twins.rs` in derselben Transaktion ab, was überall gleich sein soll. Der übrige Code denkt weiter an einen Zettel auf einem Board, und die Rechte ergeben sich von selbst. Kommentare, Dateien und Bilder hängen an der ersten Zeile. Im Verlauf steht nur die Zeile, an der etwas geschehen ist, die anderen folgen beim Zurücknehmen ebenso.

Was auf einem verdeckten Zettel steht, liegt in der Tabelle `veiled`. In `notes` steht nur ein Platzhalter. Was Zettel liest, kann den Inhalt also gar nicht verraten, auch nicht aus Versehen. Nur `workshop::show` setzt ihn für die Person ein, die ihn geschrieben hat.

## KI und Mail

`ai_start` schreibt eine Anfrage nur auf, `pinboard-ai` stellt sie im Hintergrund, und `ai_result` holt die Antwort ab. So wartet keine Transaktion auf einen fremden Rechner. Was an die KI geht und welche Form die Antwort haben muss, steht in `ops/ai.rs`. Sie hat keine Werkzeuge: Aus einer Antwort wird erst etwas, wenn jemand `notes_create` aufruft, mit den eigenen Rechten. Läuft eine Anfrage beim Neustart, gilt sie als gescheitert und wird nicht noch einmal bezahlt.

`pinboard-inbox` holt Mails, zerlegt sie und prüft `Authentication-Results`. Ob daraus ein Zettel wird, entscheidet `ops/mail.rs`. Erst wenn das in der Datenbank steht, wandert die Mail in den anderen Ordner. Bricht der Server dazwischen ab, kommt sie noch einmal, und ihre Kennung verrät, dass sie schon da war.

## Sicherung

Die Kopie entsteht mit `VACUUM INTO` über eine eigene Verbindung, der Server arbeitet dabei weiter. Sie heißt erst nach einer Prüfung wie eine Sicherung. Der Schlüssel `pinboard.key` bleibt absichtlich draußen: Kopien liegen oft an weniger geschützten Orten.

## Sicherheit

- Passwörter mit Argon2id, Token und Sitzungen nur als Prüfsumme gespeichert
- Passkeys nach WebAuthn: Gespeichert ist nur der öffentliche Schlüssel. Geprüft werden Adresse, Herkunft, Unterschrift, Zähler und ob das Gerät die Person geprüft hat. Jede Aufgabe gilt fünf Minuten und einmal. Die Bauart des Geräts wird nicht abgefragt
- Zweiter Faktor nach RFC 6238: Der Schlüssel ist verschlüsselt, Notfallcodes sind nur als Prüfsumme gespeichert. Jeder Code gilt einmal, nach fünf falschen ist eine Viertelstunde Pause. Gefragt wird erst nach dem richtigen Passwort
- Webhooks signiert mit HMAC-SHA256. Nur HTTPS und keine Adressen im eigenen Netz, außer der Server gibt sie frei. Umleitungen werden nicht verfolgt
- Lese-Links mit 256 Bit Zufall, gespeichert als Prüfsumme und verschlüsselt zum Wiederanzeigen. Ihre Seiten geben die Adresse nicht an andere Seiten weiter
- Mitmach-Links wie Lese-Links. Begrenzt wird je Link und nicht je Internetadresse: Im Saal kommen alle Handys von derselben, und gespeichert wird sie nirgends
- Kalender-Abos wie Lese-Links: eine zufällige Adresse, die bei jedem Abruf prüft, was das Konto gerade sehen darf
- Geteiltes vom Handy liegt höchstens 15 Minuten im Arbeitsspeicher, nur für das eigene Konto, und wird erst mit einem Klick zum Zettel
- Keycloak über OpenID Connect mit Code, PKCE, `state` und `nonce`. Das ID-Token kommt direkt vom Dienst über HTTPS, unverschlüsselte Adressen werden abgelehnt
- Passwörter und Token für Nextcloud, GitHub und ntfy mit XChaCha20-Poly1305 verschlüsselt. Der Schlüssel liegt in `pinboard.key` neben der Datenbank, nicht in ihr. Sie werden nur über HTTPS gesendet, Umleitungen werden nicht verfolgt
- Cookie `HttpOnly` und `SameSite`, bei HTTPS `Secure`. Schreibende Anfragen aus dem Browser prüfen die Herkunft
- Inhaltsrichtlinie ohne Skripte und Stile im Dokument, keine Dateien von fremden Servern
- Markdown wird auf dem Server zu bereinigtem HTML
- Wer ein Board nicht sehen darf, erfährt auch nicht, dass es existiert. Das gilt auch für die Verwaltung
- Container ohne Root und ohne Shell, Dateisystem nur lesbar bis auf `/data`

## Volle Boards

Nach jeder Änderung holt sich die Oberfläche das ganze Board, mit gzip sind das bei 5000 Zetteln rund 200 KB. Teure Arbeit vermeidet sie an drei Stellen:

- **Auslassen:** Ab 250 Zetteln berechnet und zeichnet der Browser nur, was zu sehen ist (`content-visibility`). Für alle anderen steht eine geschätzte Höhe.
- **Behalten:** Ein Zettel, der noch genauso aussieht, bleibt als Element stehen (`noteEl` und `arrange` in `board.js`). Woraus er gebaut ist, ist sein Schlüssel. Kommt etwas Neues auf den Zettel, das nicht in `board_get` steht, gehört es dort hinein.
- **Trennen:** Pfeile werden erst alle gemessen und dann alle gezeichnet. Die Lage des Musters wird nicht vererbt, sonst rechnet der Browser bei jeder Bewegung alle Zettel neu.

`scripts/messen.py` misst das nach. Komprimiert werden nur Boards und die Dateien der Oberfläche, denn die Größe einer komprimierten Antwort kann etwas über Geheimnisse darin verraten.

## Oberfläche

`scripts/durchspielen.py` bedient sie in Chromium, Firefox und WebKit und prüft nach jedem Schritt, was auf dem Server steht.

JavaScript-Module ohne Framework und ohne Build-Schritt, eingebettet ins Programm. Bausteine und Schriften kommen aus Toolwerk UI in der Fassung aus `toolwerk-ui.lock.json`. Sie liegen nicht im Repo, der Build prüft ihre Prüfsummen. Eigene Gestaltung gibt es nur für das, was Toolwerk UI nicht hat: Tafel, Zettel und Werkzeugleiste (`assets/board.css`).
