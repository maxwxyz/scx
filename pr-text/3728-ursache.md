# scx #3728: Nachstellung und Ursache

Stand: main 0.10.0, `40e3be107542faed67797190b543470b6c5bea1c`. Dieselben Zahlen auf 0.9.0 (`6a39924916`).

## Nachstellung

Loft durch Kreise r = 10, 20, 10, 20, 10 bei z = -10, 0, 10, 20, 30, oben offen, Wand nach innen, `Join::Extend`. Beide Beweisarten (Sample, Prove) verhalten sich gleich.

| Wand | main 0.10.0 | main 0.10.0 mit PR 3501 |
|---|---|---|
| 1,4 | baut, 9258,7008 | nicht gemessen |
| 1,5 | `ContinuationUndefined`, Seite, v = 1,0625 | gleich |
| 2 | `ContinuationUndefined`, Seite, v = 1,0624 | gleich |
| 2,42 | `ContinuationUndefined`, Seite, v = 1,0624 | gleich |
| 2,4465 | `WallTooThin`, Falte, Raum 2,446428 | gleich |

**Die neue Teilung der Lofts (PF7220, PF13054) ändert diese Form nicht.** Die Schnitte liegen gleich weit auseinander, nach Kontrollpunkten wie nach Kurvenpunkten. `LoftRules::as_saved()` und `for_new_loft()` geben beide 36981,033522 und dieselben Ablehnungen.

**PR 3501 löst den Fall nicht, auch nicht teilweise.** Es ändert den Schritt entlang einer Kante in `stations.rs`. #3728 wird vorher abgelehnt, bevor eine Kante gesucht wird.

## Ursache

`crates/scx-offset/src/meets.rs`, `meet_surface` (Zeilen auf 0.10.0):

1. Die Seite wird über ihr offenes Ende hinaus gerade fortgesetzt (Ruled). Dort läuft sie mit Steigung 4 zu 1 nach innen, ihre Geraden treffen sich 10,308 hinter dem Rand (v = 1,0625).
2. Die Wand braucht davon 4 d, also 6 bei 1,5 und 9,68 bei 2,42. Beides liegt vor der Spitze.
3. Verlangt wird mehr: `extension_margins` gibt 4 d plus d, und `extend_ruled_by_margin` (Aufruf in Zeile 1158) fragt noch einmal um das Verhältnis weiter, um das die Länge der Endzeile nicht nachgewiesen ist, hier rund 1,4. Zusammen rund 7 d. Ab d etwa 1,5 liegt das hinter der Spitze.
4. In der Spitze hat die Fläche keine Normale. `defined_past` (Zeile 1262) lehnt deshalb die ganze Schale ab.

## Korrektur

- Eine gerade Fortsetzung, die wegen fehlender Normale abgelehnt wird, wird kurz vor der Spitze gekürzt und einmal neu gefragt. Dazu dient `scx_surface::ruled_short_of_crossing`, das `scx-local` für ersetzte Flächen schon benutzt. Keine neue Toleranz.
- Die Innenwand hat ihre eigene Spitze, etwas vor der der Seite. Auch davor wird gehalten. Ohne das blieb bei 2,42 die Full-Prüfung mit `FaceFolds` unentschieden.
- Baut die Verbindung mit dem gekürzten Auslauf nicht, gilt die erste Ablehnung weiter (`join.rs`). Ohne das nannte `moved_form_shell` einen anderen Grund.
- Nur eine Verbindung, die main wegen fehlender Normale ablehnt, geht über diesen Weg.
- Neues Modul `crates/scx-offset/src/run_on_tip.rs`, in `meets.rs` der Aufruf, in `join.rs` die gemerkte Ablehnung. PR 3501 fasst keine dieser Dateien an, nur `tests/all.rs`, und dort eine andere Stelle.

## Volumen von Hand

Radius r(v) = 10 + 160 v - 640 v² + 640 v³, ab v = ½ weniger 1280 (v - ½)³, Höhe z = 40 v - 10. Die andere Wandseite ist diese Kurve um d längs der Normale verschoben, hinter dem Ende gerade weiter mit dr/dz = -4. Volumen = Loft weniger Hohlraum von z = -10 + d bis 30, mit Gauß integriert, ohne scx.

| Wand | von Hand | Radius der Öffnung, 10 - d √17 |
|---|---|---|
| 1,5 | 9878,695040 | 3,815342 |
| 2 | 12887,494378 | 1,753789 |
| 2,42 | 15291,868892 | 0,022084 |

Ab d = 2,425356 (10 / √17) schließt sich die Öffnung unter dem oberen Rand. Das ist eine andere Form und bleibt abgelehnt, ab 2,446428 als Falte.
