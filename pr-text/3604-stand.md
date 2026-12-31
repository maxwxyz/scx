# 3604, Zwischenstand

Basis: main 812cd4aa24 (Release 0.8.0). Drei Commits, alle in scx-boolean:

1. 2a26f34197: Die Naht der zweiten Runde beginnt im Bereich der Koinzidenz über der ersten und geht kurz danach durch sie
   hindurch. Der Endpunkt stand für diese Kreuzung, der Grat wurde dort nicht geteilt (`pcurve_loop_winds`).
2. 56c1248ae8: Bei ungleichen Runden liest der Leser zwei Kreuzungen als eine Berührung, und die liegt neben der Fläche.
3. 31656ff1b3: Mit 1 wurde ein Test rot, `rod_under_top` (ein Film von 9e-6 über 4,5 mm soll zur Kante zusammengezogen
   werden). Das war mein Fehler. Das Stück bis zur Kreuzung entfällt jetzt nur noch, wo es kurz gegen die Krümmung ist.

Kopf zum Übertragen: 31656ff1b3 (volle Nummer im Zweig).

Neue Tests: `crates/scx-blend/tests/seam_in_a_ridge.rs` (Volumen dort selbst gerechnet), Einzeltest in
`crates/scx-boolean/src/tests/corner_cut.rs`. Ohne die Änderung sind auf 812cd4aa24 alle vier geometrischen Tests rot.

Auf 0.6.0 mit derselben Änderung gelaufen: scx-boolean `--lib` 1144 bestanden; Nahtlagen im Vergleich alt und neu ohne neuen
Fehler. Auf 0.8.0 laufen die Suiten noch, der PR-Text folgt als `3604.md`.
