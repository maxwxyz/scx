# 3604, Zwischenstand

Basis: main 812cd4aa24 (Release 0.8.0). Sechs Commits, Quelltext nur in scx-boolean:

1. 2a26f34197: Die Naht der zweiten Runde beginnt im Bereich der Koinzidenz über der ersten und geht kurz danach durch sie
   hindurch. Der Endpunkt stand für diese Kreuzung, der Grat wurde dort nicht geteilt (`pcurve_loop_winds`).
2. 56c1248ae8: Bei ungleichen Runden liest der Leser zwei Kreuzungen als eine Berührung, und die liegt neben der Fläche.
3. 31656ff1b3: Mit 1 wurde ein Test rot, `rod_under_top` (ein Film von 9e-6 über 4,5 mm soll zur Kante zusammengezogen
   werden). Das war mein Fehler. Das Stück bis zur Kreuzung entfällt jetzt nur noch, wo es kurz gegen die Krümmung ist.

4. 4eedb0dfaa: 31656ff1b3 hatte in der ganzen Suite von scx-boolean noch zwei rote Tests, `thin_at_the_zone` (Film von 1e-8
   unter einem Quader) und `thin_lens` (zwei Kugeln, die weniger als die Koinzidenz ineinander stehen). Beide kamen von
   meiner Änderung. Jetzt wird zusätzlich ein Sattel verlangt: Die Flächen müssen sich dort in der einen Richtung nähern und
   in der anderen entfernen. Beide sind damit grün, die Erwartungen sind unverändert.
5. 34812187987b: weniger Nahtlagen im neuen Test, die volle Prüfung brauchte auf einzelnen Körpern zwei bis vier Minuten.
6. 01386f3117: zwei Meldungen von Clippy im neuen Test.

**Bitte 01386f3117 übertragen, nicht 31656ff1b3.** `cargo xtask lint` ist auf 01386f3117 durchgelaufen (Exit 0). Auf
Commit 5 war er wegen der zwei Meldungen rot; die beiden Zeilen stehen seit Commit 1 im Test.

Neue Tests: `crates/scx-blend/tests/seam_in_a_ridge.rs` (Volumen dort selbst gerechnet), Einzeltest in
`crates/scx-boolean/src/tests/corner_cut.rs`. Ohne die Änderung sind auf 812cd4aa24 alle vier geometrischen Tests rot.

Auf 0.6.0 mit derselben Änderung gelaufen: scx-boolean `--lib` 1144 bestanden; Nahtlagen im Vergleich alt und neu ohne neuen
Fehler. Auf 0.8.0 laufen die Suiten noch, der PR-Text folgt als `3604.md`.
