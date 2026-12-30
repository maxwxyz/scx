# 649, Stand zum Übertragen

Auf e8abab6adc (Kopf von 3423), in dieser Reihenfolge:

1. 82eb7cfe34 Lint L3. Die Abfrage steht wieder in `shallower_second`, dem Leser, den main in `MODE_READERS` (`xtask/src/site_lint.rs`)
   dafür nennt. Kein Fork: Die Reihenfolge der Schnitte entscheidet nichts stichprobenhaft, so begründet es auch der Eintrag in main.
   Ein Fork würde den Körper als nicht bewiesen vermerken. Die Liste des Lints ist unverändert.
2. 8bec7f28f8 Korrektur an der Prüfung aus Teil D. An gekreuzten Bohrungen auf Netzen ließ sie ein Paar offen, das vorher entschieden war
   (`crossed_bores_lean::both_walls_of_an_edge_written_as_nets_build_proved`).
3. 3ed24837ea `closed_traced_rim`: Der Test hielt ein offenes Paar fest, das jetzt entschieden ist. Er verlangt nun gar kein offenes Paar.

**Kopf zum Übertragen: 3ed24837ea396ea761fce0b9bb2820438eab6fdb.**

## Gelaufen auf 3ed24837ea

- `cargo xtask lint`: bestanden (Rückgabewert 0).
- `scx-check`: lib 541, tests/all 349 bestanden, 2 ignoriert.
- `scx-blend --lib`: 2467 bestanden.
- `scx-make`, die 25 Testdateien, die offene Paare der Prüfung festhalten: 419 bestanden, 3 ignoriert.

Es laufen noch: die ganze Suite `scx-blend` tests/all (6158 Tests) und dieselbe Auswahl in den übrigen Crates.
