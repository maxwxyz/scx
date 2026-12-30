# 3605, Notizen aus der Arbeit an 649

Kein Code dazu, nur Messungen und Fundstellen. Gemessen auf 0.6.0 (623d5272bd) mit den Teilen von 3423, unter `Sample`.
Scheibe R 15, Höhe 5; Bohrung R 5 bei x = 9.9; Loch R 1 bei x = 3.2, Naht 180°. Fasen nur an Bohrung und Loch.

| Größe | Naht der Bohrung 0°, 90°, 150° | Naht der Bohrung 175°, 179°, 180° |
| --- | --- | --- |
| 0.5 | `TooLarge { fits: 0.35 }` | `TooLarge { fits: 0.0 }` |
| 0.35 | 3123.552319310 | `Unrolled { Off { chain: 0, .. }, Interacts { chain: 1 } }` |
| 0.34 | 3123.683373634 | 3123.683373634 |
| 0.3 | 3124.169635065 | 3124.169635065 |

- Die Naht der Scheibe (0° oder 180°) und die des Lochs (0° oder 180°) ändern nichts, nur die der Bohrung.
- 0.35 ist genau die halbe Wand (0.7): die beiden Fasen berühren sich in einem Punkt.
- Runden 0.35 an denselben zwei Rändern: dasselbe Bild, 3124.882332809 bei Naht 0°, `Interacts` bei 180°. Es liegt also nicht an der Fase,
  sondern an der Berührung.
- Die Bohrung allein baut an beiden Nähten (0.35: 3123.982063005, 0.5: 3122.044016639).
- Unabhängig nachgerechnet habe ich nur 0.3 (3124.169635065). Die anderen Volumen sind Ausgaben des Kernels.

## Fundstellen in `scx-blend`

- Der Zug der Bohrung beginnt gegenüber ihrer Naht. Bei 180° ist das die dünne Stelle, wo die Fläche vor dem Zug endet. Dann meldet
  der Plan `Overflow::Off` für sie, bei den anderen Nähten nicht.
- `crease.rs`, `returning_rims` entscheidet, ob ein solcher Zug zur Fläche zurückkommt. `FlatRim::crosses` gibt `None`, wenn die Schnitte
  sich innerhalb der Auflösung berühren, und damit gilt der Fall als nicht gezeigt. Danach kommt `Interacts`.
- `insert.rs`, `bands_before` und `bands_fit`: hier entsteht der Name der Größe bei 0.5.

Vermutung, nicht geprüft: Die Suche nach der passenden Größe versucht 0.35, trifft auf dieselbe Ablehnung `Interacts` und fällt auf 0.
Dann hätten beide Zeilen der Tabelle eine Ursache.

Der Test `the_cuts_of_two_holes_side_by_side_beside_a_sharp_rim` in `rims_above_and_below.rs` hält 0.3 (Fase und Runde) und Runden 0.5
fest. Runden 0.5 an diesen zwei Rändern kreuzen sich und bauen, Fasen 0.5 werden weiter mit Größe abgelehnt (`kept` in `returning_rims`).
