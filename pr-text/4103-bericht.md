# Bericht zu #4103 (Entwurf 4115)

Basis: main 40e3be1075 (0.10.0).

| Commit | Inhalt |
|---|---|
| `fee9bc4a5b`, `e7823ad71a` | schon übertragen (`b27d327bbb`, `ca12926d20`) |
| `956406acec` | schon übertragen (`29b8cb9eba`): Korrektur des roten Tests und eine Restlücke in `touch.rs` |
| `e28d6d0a1d` | **neu, direkt auf `29b8cb9eba`:** ein Streifen zwischen zwei Rändern bekommt keinen Eckpunkt mehr |

`53d2a2f3f0` ist ein Zwischenstand und durch `956406acec` ersetzt, bitte nicht übertragen.

## Zweiter Nachtrag: zwei rote Tests in `full_round_on_floor.rs`

**Ursache:** mein Commit `956406acec`. Auf `ca12926d20` sind beide Tests grün, auf `29b8cb9eba` rot (11 statt 10 Flächen).

**Etwas anders als vermutet:** Bei 9,99999 soll der Streifen stehen bleiben. Er ist 2e-5 mm breit, und beide Tests erwarten ihn bei G2 als eine Fläche (10 Flächen). Die elfte Fläche kam daher, dass der Streifen mitten auf seiner Länge einen falschen Eckpunkt bekam und in zwei Flächen zerfiel. Unter der Auflösung (9,999997, 6e-6 mm breit) verschwindet er bei G2 wie bisher, das war auch mit meinem Commit so.

**Warum:** Die lange Suche in `run_middle` fragte nur dann, ob sich die Ränder wie zwei Bögen entfernen, wenn die nahe Strecke vor den Enden des Randes aufhört. Reichte sie bis zu beiden Enden, nahm sie ungefragt eine Berührung an.

**Korrektur:** Die Frage wird jetzt immer gestellt, egal wo die Strecke endet. Zwei Bögen oder ein Bogen und eine Gerade biegen sich voneinander weg und berühren sich. Zwei Ränder, die nebeneinander oder leicht schräg zueinander laufen, berühren sich nicht. Keine Toleranz und keine Erwartung ist geändert.

**Neue Tests:**

- `a_touch_splits_the_flat_and_a_strip_stays_whole_or_goes` zeigt beide Fälle an einem Balken, für Kreis und G2 und in beiden Reihenfolgen der Ränder. Eine Berührung ergibt zwei Flächen mit einem gemeinsamen Eckpunkt. Ein Streifen von 2e-5 mm bleibt eine Fläche, einer von 6e-6 mm verschwindet.
- `a_strip_along_the_whole_rails_is_no_touch_and_a_bend_is` prüft dasselbe an der Suche selbst.
- Gegenprobe mit dem Code von `29b8cb9eba`: Beide neuen Tests und die zwei aus der CI schlagen fehl. Der erste neue Test scheitert dort am geteilten Streifen. Auf `ca12926d20` scheitert er an der Berührung, die dort noch nicht gefunden wird.

**Geprüft mit dem Code von `e28d6d0a1d`:**

- alle 2639 Einheitstests von scx-blend
- alle Integrationstests von scx-blend: 6611 grün, 0 rot, 78 im Repo als ignoriert markiert
- scx-difftest `t_fillets`: 77 grün, 0 rot, 1 ignoriert. `form_twin_fillets` habe ich vor dem Ende beendet. Der Test hat in der CI einen eigenen Lauf, der nur auf Zweigen mit `form-twin` im Namen startet.
- `cargo xtask lint` ganz

Mein voriger Bericht nannte nur die gefilterten 232 Integrationstests. Nach einer Änderung an der gemeinsamen Suche hätte der ganze Testteil laufen müssen.

## Nachtrag: roter Test in der CI

**Deine Lesart stimmt.** Der Rand des Bogens ist ein Kreis mit Radius 501 um (-482, 0). Er liegt etwa y²/1002 vor dem Rand der Wand bei x = 19, die beiden berühren sich also nur bei (19, 0, 3). Auf main blieb der Körper dieses Tests ungeteilt und hatte den Befund `LoopNotNested`, der Test hielt also den Fehler aus #4103 fest. Jetzt teilen sich beide Rundungen und der Boden dort einen Eckpunkt, die volle Prüfung ist sauber, und das Volumen stimmt mit der eigenen Integration überein (58109,542863).

**Restlücke gefunden und geschlossen:** Bei der Suche nach einem Ersatzfall zeigte sich, dass #4103 noch nicht ganz gelöst war. Liegen zwei Kreise mit fast gleichem Radius ineinander (4 und 3,97), kam weiter `LoopNotNested`, außer beide Nähte lagen auf der Berührung. Dasselbe galt für eine Wand neben einem Bogen ab etwa Radius 1300. Grund: `run_middle` hält eine Strecke von mehr als einer halben Schrittweite innerhalb der Reichweite für zusammenlaufende Ränder (Zeile PF575). Die zweite Suche nimmt jetzt auch längere Strecken an, wenn sich die Ränder von der Mitte aus wie zwei Bögen entfernen. Die erste Suche ist wie auf main.

**Was der Test bisher sicherte, bleibt gesichert:** Der neue Fall ist eine 0,6 mm breite Kuppe zwischen zwei Stützpunkten. Sie wird weiter verfehlt, und der fertige Körper meldet `RailMeetings` für beide Ränder.

**Geprüft mit dem Code von `956406acec`:**

- alle 2638 Einheitstests von scx-blend
- 232 Integrationstests mit `touching`, `rails` und `rims_touch`
- `cargo xtask lint` ganz

**Neuer Fund:** `issue-check-misses-narrow-touch.md`, schon auf main vorhanden: Die volle Prüfung sieht die Berührung an dieser schmalen Kuppe nicht. Der Körper selbst warnt.

## Erster Bericht

**Tabelle auf main nachgestellt:** Für Runden stimmen alle Zeilen (eigene Messung). Für Fasen habe ich 0° und 90° sowie alle Zeilen mit 7,99 und 0,49 auf main bestätigt, die Zeile 180° auf main steht nur im Issue (mit der Änderung ist sie geprüft). Die Volumen sind unabhängig nachgerechnet. Zusätzlich: Dreht man auch die Naht des Auges, ist die Prüfung auf main oft sauber, obwohl der gemeinsame Eckpunkt fehlt.

**Ursache:** `touch::meetings` in `crates/scx-blend/src/touch.rs`. `meet` verfeinert nur das nächste Paar von 32 Stützpunkten je Rand. Welches das ist, hängt von den Nähten ab.

**Verhältnis zu #3605 / PR 3641:** Dort trifft ein Ring auf eine Kante, die Lösung steckt in `insert.rs`. Hier war das Teilen am gemeinsamen Eckpunkt schon da (`touch_knots`), nur die Suche fand die Stelle nicht. Es ist nichts doppelt gebaut, und die beiden Änderungen berühren verschiedene Dateien.

**Mitgelöst, weil dieselbe Suche betroffen war:** zwei Berührstellen in einem Paar (Ellipse und runder Fuß), ein bis zu 0,01 mm neben der Berührung liegender Eckpunkt, eine falsche Ablehnung bei sehr ungleichen Radien (40 zu 1).

**Geprüft:**

- Die 15 neuen Integrationstests sind grün. Auf main schlagen davon 9 fehl, die anderen 6 halten fest, was gleich bleiben muss.
- Alle 2637 Einheitstests von scx-blend waren vor der Clippy-Zeile grün. Danach liefen die 133 mit `touch` im Namen noch einmal, auch grün.
- `cargo xtask lint` lief ganz durch.
- Den lokalen Lauf aller Integrationstests von scx-blend habe ich auf Wunsch nach 132 grünen Tests ohne Fehler beendet. Der Rest liegt bei der CI.

**Neuer Fund:** `issue-rims-overlap-both-seams.md`, schon auf main vorhanden: eine Ablehnung ohne Namen bei 0,00002 mm Überlappung, wenn beide Nähte an der Berührung liegen.

**Offen für die Übertragung:**

- Die Commits auf dem Sitzungszweig tragen die eingerichtete Identität dieser Sitzung. Autor und Committer sind beim Übertragen zu setzen.
