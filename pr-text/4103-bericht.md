# Bericht zu #4103 (Entwurf 4115)

Basis: main 40e3be1075 (0.10.0).

| Commit | Inhalt |
|---|---|
| `fee9bc4a5b` | die ganze Änderung mit Tests, steht als `b27d327bbb` auf PR 4115 |
| `e7823ad71a` | eine Zeile für Clippy in einem Einheitstest von `touch.rs`, lässt sich direkt auf `b27d327bbb` setzen (gleicher Baum) |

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
- Die letzte Zeile „Generated with Claude Code“ steht im PR-Text, weil Max sie in seinem Auftrag verlangt hat.
