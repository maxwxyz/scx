# 649, Stand zum Übertragen

Auf e8abab6adc (Kopf von 3423), in dieser Reihenfolge:

1. 82eb7cfe34 Lint L3. Die Abfrage steht wieder in `shallower_second`, dem Leser, den main in `MODE_READERS` (`xtask/src/site_lint.rs`)
   dafür nennt. Kein Fork: Die Reihenfolge der Schnitte entscheidet nichts stichprobenhaft, so begründet es auch der Eintrag in main.
   Ein Fork würde den Körper als nicht bewiesen vermerken. Die Liste des Lints ist unverändert.
2. 8bec7f28f8 Korrektur an der Prüfung aus Teil D. An gekreuzten Bohrungen auf Netzen ließ sie ein Paar offen, das vorher entschieden war
   (`crossed_bores_lean::both_walls_of_an_edge_written_as_nets_build_proved`).
3. 3ed24837ea `closed_traced_rim`: Der Test hielt ein offenes Paar fest, das jetzt entschieden ist. Er verlangt nun gar kein offenes Paar.

4. 121e97ea50 `groove_on_host::a_barely_turned_slits_bevels_are_united_face_by_face` (rot in der CI, 2 erwartet, 1 gekommen).
   Der Körper ist derselbe wie auf main, die erste offene Stelle auch. Entschieden ist jetzt das zweite Paar, die Flächen 24 und 37.
   Das stimmt: Die beiden teilen die Kante 72 und stehen dort senkrecht aufeinander. Unabhängig von der Prüfung gemessen, an 21577 Punkten
   der einen Fläche bis 3e-7 mm an die Kante heran, ist der Abstand zur anderen überall mindestens das 0,996-Fache des Wegs zur Kante und
   liegt immer auf derselben Seite. Sie treffen sich also sonst nirgends. Der Test verlangt jetzt bei 0,99 und 1,01 genau eine offene Stelle.

**Kopf zum Übertragen: 121e97ea506e90e84a21c1c84545ff1bbc8ad523 (Vorgänger 3ed24837ea).**

## Gelaufen

Auf 121e97ea50:
- `cargo xtask lint`: bestanden (Rückgabewert 0).
- der geänderte Test: bestanden.

Auf 3ed24837ea (121e97ea50 ändert nur den einen Test):
- `scx-check`: lib 541, tests/all 349 bestanden, 2 ignoriert.
- `scx-blend --lib`: 2467 bestanden.
- die Testdateien, die offene Paare der Prüfung festhalten, in elf Crates, kein Fehler: make 419, offset 202, local 76, bodyq 6, taper 77,
  prismatic 5, repair 12, plastic 72, paths 12, step 351, boolean 231. `scx-lab` gehört nicht zum Workspace und lief nicht.

- `scx-blend` tests/all, die ganze Suite: 6158 Tests, 6080 bestanden, 0 Fehler, 78 ignoriert (so im Quelltext vermerkt). In Abschnitten
  gelaufen, `groove_on_host` mit dem geänderten Test auf 121e97ea50.

Damit ist 649 von mir aus fertig, der Kopf bleibt 121e97ea50.
