# Bericht zu scx 3841

**Stand für den Entwurf 3984:** `4fbf7bb2178dfd5adcb8f75ffdad116e1b9638c6`

## Roter Test aus der CI: behoben

`wider_than_the_open_end::a_blend_of_a_leaning_pipe_s_rim_wider_than_its_wall`

**Ursache: 3641 zusammen mit main 0.10.0.** Meine Änderung ist nicht beteiligt. Nachgewiesen auf main 40e3be1075 plus 3641
(dce653dddb) ohne 3841: derselbe Test fällt mit derselben Meldung, die übrigen des Moduls laufen durch.

PF12949 (`past_mouth.rs`, neu in 0.10.0) nahm nur eine Kante, deren Verrundung schon am Start der Spur neben der Stirnfläche liegt
(`Off`). 3641 legt den Start auf die Fläche, dann verlässt die Spur sie erst unterwegs (`Leaves`). Die Route liest jetzt beides.

**Auch main allein hat den Fehler**, nur an anderen Nähten: das schräge Rohr mit Rundung 4 wird dort bei Naht 1,9 rad abgelehnt und
bei 0 gebaut. Der neue Test mit fünf Nähten ist auf main 40e3be1075 rot.

Der Erwartungswert ist unverändert, keine Naht wurde gedreht, keine Toleranz geändert.

**Für 3641:** Der Fix gehört dorthin, sobald 3641 auf 0.10.0 gesetzt wird. Fertig als
`2a78bb16f39f198a8bc51f265a2d82312a34fb3e`: das ist 3641 (dce653dddb), main 40e3be1075 (ae495a301e26832e4aa56fb26c0b3c2b80d361df),
der Fix (84312ab8a744b93605beb67c5fd45416595fa869) und der Eintrag im Kugeltest, ohne 3841. Derselbe Commit steckt in 3984, beide
passen also zusammen.

**Ein zweiter Test wurde angepasst**, `sc_d3_ball_rims::a_rim_s_blend_past_the_side_is_the_analytic_one_on_nets`. Er zählt auf, welche
18 Rundungen ohne Promotion gebaut werden. Eine davon lehnte main mit Namen ab: liegende Kugel, Platte und Kugel als Netz. Der Fix baut
sie, abgetragen 17.138917576, das ist der Sollwert aus dem Integral im Test. Geändert ist nur die Liste, kein Wert und keine Toleranz.

Prüfungen auf e4e1ce05d9: Lint mit Clippy sauber; `wider_than_the_open_end` und alle Module mit `pipe` oder `rim` im Namen, 677 Tests:
666 bestanden, 10 ignoriert, rot nur der Kugeltest. Danach wurde nur dessen Liste geändert, das Modul läuft mit 15 von 15 durch.

Vom Claim-Commit f7af496b5d aus, in dieser Reihenfolge:

| Commit | Inhalt |
| --- | --- |
| 7b95e762f6edd597da24c791fb0a0d2cfa05a1fd | Merge von 3641 (dce653dddb) |
| 1dbc2c902369777882be4b596898b9d924b12050 | die Änderung mit Tests |
| 14b347f5db30e6000426af31faf105083252e02e | Einheitentest dazu |
| 806302c08462273eb85ce2f3b48301ff009fc392 | Einheitentest der Lückenprüfung bekommt seinen Körper anderswoher |
| 788221f7b27de8088c8fa5b1674209a91e46b843 | Merge von main 40e3be1075 (0.10.0), ohne Konflikt |
| 84312ab8a744b93605beb67c5fd45416595fa869 | Fix am offenen Rohrende, auf 3641 mit main |
| e4e1ce05d915638f9c952a167d147d49ce98c487 | Merge davon, ohne Konflikt |
| 2a78bb16f39f198a8bc51f265a2d82312a34fb3e | Eintrag im Kugeltest, auf 3641 mit main |
| 4fbf7bb2178dfd5adcb8f75ffdad116e1b9638c6 | Merge davon, ohne Konflikt |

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
