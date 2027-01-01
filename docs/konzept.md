# Konzept

Stand: 2026-12-31. Eine Mischung aus Kanban-Board und Notizzetteln, die auf einer großen Tafel kleben.

Mit **Vorschlag** markierte Punkte sind so gebaut oder geplant, aber noch nicht endgültig entschieden.

## Entscheidungen

| Frage | Entscheidung |
|---|---|
| Name | Amiscara Pinboard, funktioniert auf Deutsch und Englisch |
| Reihenfolge | Zuerst der Server als fertiger Docker-Container, danach die Apps |
| Zugänge | Web-Oberfläche, Command Line und MCP. Alles, was mit der Maus geht, geht auch dort |
| Anordnung | Freie Fläche und Spalten gemischt, pro Board umstellbar. Wird nach dem Ausprobieren verfeinert |
| Verschachtelung | Ein Zettel kann selbst ein Board sein und zeigt „n von y erledigt“ |
| Inhalt eines Zettels | Markdown, Checklisten, Bilder, Fälligkeit mit Uhrzeit |
| Erledigt | Jeder Zettel lässt sich unabhängig von Spalten auf erledigt setzen. Gibt es eine Spalte für Erledigtes, wandert er automatisch dorthin |
| Zusammenarbeit | Mehrere Personen auf derselben Tafel, Rechte pro Board für Personen und Gruppen |
| Verwaltung | Legt Personen und Gruppen an. Fremde Boards sieht auch sie nur, wenn sie geteilt sind |
| KI | Arbeitet per MCP direkt mit, mit eigenem Zugang und eigenen Rechten |
| Nextcloud, GitHub | Nur am Server, beide in beide Richtungen |
| Beide Seiten ändern dasselbe | Es gilt die Fassung aus Nextcloud oder GitHub, die aus dem Pinboard steht im Verlauf und kommt mit „Zurück“ wieder (**Vorschlag**) |
| Oberfläche | Theming von Anfang an, Grundlage Toolwerk UI |

## Anordnungen

| Anordnung | Verhalten |
|---|---|
| Gemischt | Spalten und freie Zettel auf derselben Tafel. Vorgabe für neue Boards (**Vorschlag**) |
| Nur Spalten | Jeder Zettel liegt in einer Spalte. Freie Zettel erscheinen unter „Ohne Spalte“ (**Vorschlag**) |
| Nur frei | Tafel ohne Spalten. Beim Zurückschalten sind nicht bewegte Zettel wieder in ihrer Spalte (**Vorschlag**) |

## Fortschritt

„n von y erledigt“ zählt alle Zettel eines Boards, auch die freien (**Vorschlag**). Ein Unterboard zählt im Elternboard als ein Zettel.

## Ausbaustufen

1. Server als Docker-Container. Die Schritte stehen im [Umsetzungsplan](umsetzungsplan.md).
2. Apps für Mac, Windows und iOS. Mac und iOS gleichen sich über iCloud ab, alle Apps können mit dem Server reden.

## Offene Fragen

- Fühlt sich das gemischte Board richtig an?
- Stufe 2: Wie kommt ein Board aus der iCloud auf den Server?
- Markenrecherche und Domain
