# scx 3982: Ursache

## Nachstellung

Halbkugel mit Radius 5, gedreht wie im Issue, Wand 1, `Join::Extend`, `Proofs::Prove`. "Aufwand" sind die abgerechneten Arbeitseinheiten. Soll: 127.758101246 mm³.

| d | main 0.9.0 `6a39924916` | main 0.10.0 `40e3be1075` | mit Korrektur `66d8c9d530` |
|---|---|---|---|
| 1.000 | abgelehnt, 18 | abgelehnt, 18 | 127.758101245985, 263 |
| 10.000 | 127.758101245977, 346 | 127.758101245977, 352 | 127.758101245988, 261 |
| 100.000 | 127.758101246054, 146 | 127.758101246054, 152 | 127.758101246045, 92 |
| 1.000.000 | abgelehnt, 18 | abgelehnt, 18 | 127.758101245338, 90 |

Abgelehnt heißt `FacesUndecided { f1, f8, Enclosure }`. 0.10.0 hat den Fehler also noch.

## Auslösender Commit

`5b352ea767` (#583). Beide Stände gebaut:

| d | davor, `cb5f373b86` | `5b352ea767` |
|---|---|---|
| 1.000 | gebaut, 8 | abgelehnt, 2 |
| 10.000 | gebaut, 6 | gebaut, 40 |
| 100.000 | gebaut, 7 | gebaut, 10 |
| 1.000.000 | gebaut, 5 | abgelehnt, 2 |

## Ursache

Zeilen auf `40e3be1075`.

- Die ebene Fläche geht durch beide Pole der Kugel. Der neue Randkreis wird an den Polen in zwei Hälften geteilt.
- `run_against_faces` (`crates/scx-local/src/replace.rs:4157`) wählt die Hälfte nach den Normalen der alten Flächen am Kantenanfang, also am Pol.
- Den Ort dort liefert `Face::uv_on_edge` (`crates/scx-brep/src/view.rs:482`) roh aus der Randkurve. Er liegt um eine Rundung hinter dem Pol, bei dieser Halbkugel bis 3e-15.
- Hinter dem Pol dreht `Sphere::normal` (`crates/scx-surface/src/sphere.rs:153`) absichtlich um. Damit wird die falsche Hälfte gewählt.
- Bei 1.000 und 1.000.000 sind beide Hälften vertauscht. Der Rand der Ebene läuft falsch herum, hat keine Hülle, und die Prüfung bricht sofort ab. Das Budget spielt keine Rolle.
- Bei 10.000 ist nur eine vertauscht. Der erste Versuch scheitert, ein zweiter Weg baut den Körper. Daher der Mehraufwand.

Halbkegel haben an der Spitze dasselbe Problem und wurden mit `EdgeVanishes` abgelehnt.

## Korrektur

- `uv_on_edge` und `uv_at_corner` (in `Face` und `FirstUses`) halten den Ort im Bereich der Fläche, mit dem vorhandenen `UvDomain::held`.
- An einer Kegelspitze gibt `run_against_faces` keine Antwort. Dann wird wie bisher das andere Kantenende gefragt.

## Offene PRs an denselben Dateien

Aus den öffentlichen Merge-Refs gelesen. Ob ein PR wirklich noch offen ist, kann ich von hier nicht prüfen.

- `crates/scx-local/src/replace.rs`: 2522, 2524, 2533, 2542, 2544, 2582, 2583, 3233, 3449, 3515, 3567, 3643, 4023.
- `crates/scx-brep/src/view.rs` und `first_uses.rs`: keiner.

Keiner ändert `run_against_faces`. Beim Probe-Merge macht die Korrektur in keinem davon einen zusätzlichen Konflikt.
