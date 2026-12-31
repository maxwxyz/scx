# Bericht zu scx 3981

**Stand für den Entwurf 4086:** `bbb2e875088e65731405c13c3cefa92e008de3f1`

## Roter Test aus der CI: Entscheidung nötig

`groove_ball_junction::a_remote_pick_keeps_the_rims_policy` verlangt, dass Kehle und ferne Würfelkante in einem Ask **abgelehnt** werden.
Auf main ist das so, der Test ist dort grün. Seit a9f9386db4 wird der Körper gebaut.

**Der Körper ist richtig, der behaltene Rand wird nicht gekreuzt.** Eigene Rechnung, Rundung 1.1, `KeepEdges`:

- Kehle allein, Quadratur aus dem Test: +11.7301450. Ferne Kante allein, eigenes Integral: -2.6310563. Zusammen Soll 9.0990886.
- Ist: 9.0990886, Abweichung 3e-9. Voller Check ohne Befund. Jeder geprüfte Punkt des Randes liegt noch auf einer Kante.
- Ebenso mit 1.5 und 2.0, mit `RollPast` (Soll und Ist 9.1112614), in zwei Asks in beiden Reihenfolgen, `Prove` und `Sample`.

**Die Regel des Tests gilt also weiter:** die ferne Kante ändert die Vorgabe des Randes nicht. Überholt ist nur die Annahme, dass
abgelehnt wird. Der Commit bbb2e87508 ändert allein diesen Test. Er verlangt jetzt die Regel selbst: Körper sauber, Rand vorhanden,
Volumen gleich der Summe der beiden Einzelwerte. Das ist strenger als vorher.

**Bitte entscheiden:** passt das, ist bbb2e87508 der Kopf. Wenn nicht, bleibt a9f9386db4, und ich nehme den gemeinsamen Ask wieder
zurück. Zwei getrennte Asks würden auch dann gebaut, das ist der Kern von 3981.

Meine Modulauswahl hatte `groove` nicht erfasst, deshalb fiel der Test erst in der CI auf.

## Commits

Drei Commits auf dem Claim-Commit 1cd3cc589912b40e86998b4b489d6049380f096e:

| Commit | Inhalt |
| --- | --- |
| 3d7d4ad62ee85eb9c34ea1c9d6131c818996916b | der Fuß geht zuerst, auch wo seine Spur die Fläche erst unterwegs verlässt, mit Tests |
| a9f9386db45fc7d723335f11aef3ce631d2482ba | gemeinsamer Ask, und Bohrungsrand, der selbst über die Platte hinausgeht |
| bbb2e875088e65731405c13c3cefa92e008de3f1 | der Test misst die Regel statt der Ablehnung |

## Tabelle aus dem Issue, neu gemessen auf main 40e3be1075 (0.10.0)

Sie gilt unverändert, `Prove` und `Sample` gleich.

| | Soll | main, Naht 0° und 180° | main, 37°, 45°, 90°, 184°, 200°, 270° | jetzt, alle Nähte |
| --- | --- | --- | --- | --- |
| Fase 2.01, Fuß allein | 44253.125936 | 44253.125936 | 44253.125936 | 44253.125936 |
| Fase 2.01, Fuß und Bohrung | 44242.653960 | 44242.653960 | `Unrolled`, `Leaves` | 44242.653960 |
| Rundung 2.01, Fuß und Bohrung | 44170.274128 | 44170.274128 | `Unrolled`, `Leaves` | 44170.274128 |
| Platte nur auf einer Seite zu Ende, Fase | 89042.653986 | nur an der einen Naht gegenüber | `Unrolled`, `Leaves` | 89042.653986 |

## Ursache und Lösung

Ob die Spur des Fußes neben der Platte beginnt (`Off`) oder sie unterwegs verlässt (`Leaves`), hängt nur an der Naht des Zapfens.
`overflow_first` ließ nur `Off` zuerst gehen. Jetzt gilt für den geschlossenen Fuß beides gleich. Naht, Spur und Toleranzen sind
unberührt.

## Vergleich mit main

| | Aufrufe | main | jetzt | verloren | anderes Volumen |
| --- | --- | --- | --- | --- | --- |
| 21 Formen, acht Nähte | 2544 | 1168 | 2175 | 0 | 0 |
| 14 Formen, sechs Nähte | 1438 | 1018 | 1313 | 0 | 0 |

## Entscheidungen

- Fuß und Bohrung in einem gemeinsamen Ask werden jetzt auch gebaut, vorher an jeder Naht `TooLarge`. Das steht nicht im Issue, gehört
  aber zur selben Stelle.
- Gehen Fuß und Bohrungsrand beide über die Platte hinaus, geht der Bohrungsrand zuerst. Die erste Fassung verlor hier 24 Aufrufe, die
  main baut. Der Vergleich hat das gezeigt, der zweite Commit behebt es, ein Test hält es fest.

## Prüfungen auf a9f9386db4

- Lint mit Clippy sauber.
- Module mit foot, feet, boss, post, overflow, first, pocket, crease, side, both, two_, bore oder past im Namen: 1330 Tests, 1323
  bestanden, 7 ignoriert, keiner rot.
- Alle Unit-Tests von scx-blend: 2635 bestanden, keiner rot.
- Auf bbb2e87508: `groove_ball_junction` 41 von 41, Lint mit Clippy sauber.
- Zusammen mit 3641 und 3841: nur die erste Fassung geprüft (3d7d4ad62e, vier Module, alle grün). Der Lauf mit der jetzigen Fassung
  wurde abgebrochen.

## Grenzen (benannte Ablehnungen, wie auf main)

- Auf Netzen wird ein Fuß über die Seite hinaus auch allein abgelehnt, an jeder Naht.
- Ein Fuß, der in eine Wand läuft oder über eine schon gerundete Kante hinaus.
- Eine zweite Auswahl auf genau der Kante, über die der Fuß hinausläuft.
- Eine Fase, die nur 1e-5 übersteht, wird allein bei 0° und 180° abgelehnt, ab 1e-4 wird sie gebaut.

## Offen

- Den ganzen Lauf von scx-blend und die Crates, die es benutzen, macht die CI.
