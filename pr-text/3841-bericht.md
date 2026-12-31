# Bericht zu scx 3841

**Stand für den Entwurf 3984:** `944cfdbb83b71b7c14856dc6e93f6f5352677ebb`

Das ist 46690dc2c14c9b83b573dc00135a92d563e44bf5 mit main e12f3222c0bf1e6b365569e8ac7e4baa0a9da7f1.

## Was der Merge macht

- **3641 gilt so, wie es gelandet ist.** Alle Konflikte in `insert.rs`, `foot_touches_side.rs` und `rim_middle_over_edge.rs` waren
  Teile von 3641, dort steht jetzt der Stand von main.
- **Von 3841 kommen nur die eigenen Teile darauf.** Gegenüber main ändern sich sechs Dateien: `trace.rs`, `closed.rs`, `gap_under.rs`,
  `plan.rs`, `round_into_wall.rs` und der Test `boss_over_rim_blend.rs`.
- **`trace.rs` war von Hand zusammenzusetzen.** 3641 nimmt seinen Start auf main nur noch für volle Kreise zwischen Ebene und Zylinder.
  Der Start neben einem Zapfenfuß gilt weiter auch auf Netzen, sonst wäre 3841 nicht behoben.
- **Der Fix am offenen Rohrende ist nicht mehr enthalten.** Er war nötig, weil der alte Start von 3641 auch schräge Rohre erfasste. Der
  gelandete tut das nicht, der rote CI-Test ist ohne den Fix grün.

## Neuer fremder Fehler auf main

`issue-leaning-pipe-seam.md`: eine Rundung, die breiter ist als die Wand eines schrägen Rohrs, wird je nach Naht gebaut oder abgelehnt.
Nachgemessen auf main e12f3222c0 (mit 3841 darauf, das diese Stelle nicht berührt) und auf main 40e3be1075. Eine Lösung mit Test liegt
fertig als 319bb0c48c6ab71929e44d347770e3a65a58c624, allerdings auf dem alten Stand von 3641. Ich beginne das nicht von mir aus.

## Prüfungen auf 944cfdbb83

- Lint mit Clippy sauber.
- Module mit `boss`, `foot`, `rim`, `gap`, `pipe`, `overflow` oder `net_wall` im Namen und `round_into_wall`: 1188 Tests, 1177 bestanden,
  11 ignoriert, keiner rot. Darin `wider_than_the_open_end`, der zuvor rot war.
- Alle Unit-Tests von scx-blend: 2719 bestanden, keiner rot.
- Die 480 Aufrufe auf Netzen und die 980 an anderen Formen neu gerechnet: gleiche Ergebnisse wie vor dem Merge.

## Ergebnis auf Netzen

Alle Größen (Fase und Rundung 2, 4, 5), ein und zwei Asks, bei allen acht Nähten im Abstand von 45° gebaut, Volumen wie auf Ebenen.
Beide Ränder mit Fase 5: 20576.118933. Erster Rand allein mit Naht 0°: 21387.697035.

Die Tabelle aus dem Issue galt auf 0.9.0 nicht mehr. 2569 baut beide Fasen schon bei 90° und 180°. Falsch waren noch: Naht 0°
(`GapUnder`) und Rundungen 5 an beiden Rändern bei jeder Naht (`TooLarge`). Die Rundungen stehen nicht im Issue, gehören aber zur
selben Stelle und sind mit behoben.

## Entscheidungen

- Der Start neben dem Zapfen gilt nicht für `WallFoot::CutUnder`: dort gingen sonst bei Naht 0° zwei Körper verloren, die 0.9.0 baut.
- Er gilt auch nicht ohne Umwandlung der Geometrie: die Körper wären dieselben, nur die Ablehnung würde weniger sagen.
- Ein Test wurde geändert: `a_gap_on_nets_is_read_without_promotion` holte seinen Körper mit Lücke aus dem Aufruf, der jetzt richtig
  baut. Er nimmt ihn nun von der Fase, die unter dem Zapfen durchschneiden soll. Die Aussagen sind unverändert.

## Grenzen (benannte Ablehnungen, wie auf 0.9.0)

- Ohne Umwandlung: zweiter Rand im selben Aufruf (steht so in PF12754), Rundung 5 des ersten Randes bei 90° und 180°.
- `CutUnder` auf Netzen: zwei Fasen in einem Aufruf bei 90° und 180°.

## Fremde Fehler, alle schon in 0.9.0

1. **`issue-bore-beside-wall-on-nets.md`, der wichtigste:** auf Netzen wird eine Bohrung neben einer Wand still falsch gefast oder
   gerundet, ohne Ablehnung und ohne Befund. Fase 3: 19526.292503 oder 19616.039318 statt 19473.305176.
2. `issue-both-ends-under-a-boss.md`: auf Ebenen wird der untere Rand der Stange im selben Aufruf abgelehnt (`OtherRound`).
3. `issue-rails-touch-on-a-flat.md`: zwei Fasen, die sich in einem Punkt der Fläche berühren, geben einen Körper mit Befund.

## Offen

- Den ganzen Lauf von scx-blend und die Crates, die es benutzen, macht die CI.
- Die Kommentare unter 3841 konnte ich nicht lesen, nur den Issue-Text.
