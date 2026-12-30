# 2569: Bericht zu den roten Lab-Punkten

**Commit für den PR: `5a8bdb9bc6d8430dd93e8c22ec335455ff57ceb1`**, ein Commit direkt auf dem Baum von `9aefc61996`. Er enthält auch die Korrektur zum Hinweis 5094304849 (Volumengrenze). Der Merge mit main `9d933c0baf` geht ohne Konflikt.

## War der Körper falsch?

- **hole_tangent_wall, „differs“:** ja. Das Volumen stimmte, der Körper hatte aber je eine Fläche zu viel, weil die Naht des Lochs die Blendfläche oder den Boden teilte. Im Kernel behoben.
- **hole_tangent_wall „warned“, cone_foot_round, slit_in_block:** nein. Die Erwartung hielt die alte Ablehnung fest. Volumen von Hand nachgerechnet, Erwartungen nachgezogen.

Herleitung, Tabelle und der Text für die PR-Beschreibung stehen in `pr-text/2569-lab.md`.

## Was der Commit ändert

- `scx-blend`: Die Kette der Blendfläche endet dort, wo der Rand die Wand berührt, der Boden wird als eine Fläche weitergeführt. Eine Fase wird dort auf einem zehnmal genaueren Netz gebaut.
- `scx-ssi`: Ein Kreuzungspunkt auf der Naht eines geschlossenen Netzes ohne gespeicherte Periode wird jetzt an beiden Enden des Netzes gesucht. Ohne das wurden Rundungen je nach Lage der Naht abgelehnt.
- `NetGoal` und sein Aufruf in `insert.rs` sind wortgleich mit denen in 2571 (`3459a87a2d`), damit beide Zweige ohne Konflikt zusammengehen.

## Geprüft

- Auf dem Merge mit main `9d933c0baf` (lokal, nicht gepusht): `hole_tangent_wall` 28, `slit_in_block` 24 und `cone_foot_round` 4 Punkte halten, alle. Dazu die 20 übrigen Tests aus `points.rs` (Listen, Schreibweise der Dateien) und der Volumentest `hole_tangent_wall_meets_the_closed_form`.
- Auf dem PR-Stand: scx-ssi ganz (1281 in `--lib`, dazu die Testprogramme), scx-blend `--lib` 2093, scx-blend `all` mit Filtern um Rand, Naht, Wand und Schlitz 598 bestanden, 7 ignoriert. Format, Clippy (scx-ssi, scx-blend) und `cargo xtask lint` ohne Befund.
- Die neuen Tests scheitern ohne die Korrektur: Flächenzahl 12 statt 11, Volumen bis 1,6e-4 daneben, der Test in scx-ssi findet den Punkt nur an einem Ende.

## Nicht geprüft

- Der ganze Lab-Test (1653 Punkte) lief hier nicht durch: der Speicher reichte nicht, der Lauf wurde beendet. Ich lasse die Fälle einzeln nachlaufen; was dabei auffällt, melde ich. Bis dahin ist die CI das Maß.
- Die übrigen Tests von scx-blend `all` und die Kisten darüber (scx-offset, scx-boolean) mit der Änderung in scx-ssi: das macht die CI.

## Offen, nicht falsch

- `three_walls_chamfer_2_nurbs` und `three_walls_round_2_nurbs` bleiben mit `FaceClosesToPoint` abgelehnt, die Erwartung ist dort unverändert.
- Eine Rundung, die die Wand berührt, kann in der vollen Prüfung je nach Lage der Naht einen Punkt unentschieden lassen (Rundung gegen Wand an der Berührstelle). Kein Befund, das Volumen stimmt. Grund: die Prüfung liest eine Fläche, die sich selbst berührt, nur auf einer Seite (`crates/scx-check/src/cross/corner.rs`, „One chart for both passes“).
- Eine Fase neben einer schrägen Wand, die unter die Wand zurückkommt, bleibt in zwei Teilen, wenn sie abseits einer Ecke des Rands durchschnitten wird. Das Volumen stimmt, der Test benennt es.
