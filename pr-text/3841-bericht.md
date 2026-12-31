# Bericht zu scx 3841

**Stand für den Entwurf 3984:** `788221f7b27de8088c8fa5b1674209a91e46b843`

Vom Claim-Commit f7af496b5d aus, in dieser Reihenfolge:

| Commit | Inhalt |
| --- | --- |
| 7b95e762f6edd597da24c791fb0a0d2cfa05a1fd | Merge von 3641 (dce653dddb) |
| 1dbc2c902369777882be4b596898b9d924b12050 | die Änderung mit Tests |
| 14b347f5db30e6000426af31faf105083252e02e | Einheitentest dazu |
| 806302c08462273eb85ce2f3b48301ff009fc392 | Einheitentest der Lückenprüfung bekommt seinen Körper anderswoher |
| 788221f7b27de8088c8fa5b1674209a91e46b843 | Merge von main 40e3be1075 (0.10.0), ohne Konflikt |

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
