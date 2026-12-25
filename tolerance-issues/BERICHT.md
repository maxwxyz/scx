# Toleranzrechnung: was scx schon kann, was fehlt

Geprüft gegen `tangency-labs/scx` `main`, Commit `f61b022f7789c9a7ebbfe324a86a3b2051c6fd48` (25.12.2026). Alle Datei- und Zeilenangaben gelten für diesen Stand. Gemeint ist die Rechnung, wie weit ein Schließmaß schwankt, wenn alle Teile innerhalb ihrer Toleranzen liegen (SolidCraft-Plan 36583). Die Rechentoleranzen des Kerns (`docs/09-tolerances.md`) und der Austausch von PMI (scx 436) sind nicht gemeint.

## Kurzfassung

- scx kennt heute keine Toleranzrechnung. Weder Code noch Dokumentation noch ein bestehendes Issue behandeln sie. scx 436 legt sie ausdrücklich in SolidCraft ab ("What stays in SolidCraft").
- Der größte Teil von 36583 braucht vom Kern nichts Neues: Studien, Editor, Verteilungen, Berichte, Zuweisung, Verstellwege und Temperaturfälle sind Sache der Anwendung.
- Vier Dinge fehlen wirklich im Kern: Abstandsabfragen für Körper in einer Lage ohne Neubau, die Änderung eines Spalts bei kleiner Bewegung samt allen gleich nahen Stellen, die bewiesene erste Berührung entlang einer Bewegung und das Bezugssystem aus einer geordneten Folge von Bezügen.
- Dazu kommt eine Portierung: die Rechnung für Ketten aus SolidCraft-PR 40178 und zwei Sonderfunktionen aus PR 40179.

## Tabelle je Teilaufgabe

Kürzel: `bodyq` = `crates/scx-bodyq/src`, `num` = `crates/scx-num/src`, `algo` = `crates/scx-algo/src`, `step` = `crates/scx-step/src`. "Issue 01" bis "Issue 05" sind die Entwürfe in diesem Ordner.

| Teilaufgabe | In scx vorhanden | Fehlt im Kern | Gehört nicht in den Kern |
|---|---|---|---|
| 36586 Schließmaß | Abstand zweier Flächenmengen mit Beweisklammer und Zeugenpunkten: `bodyq/contact.rs:328` `faces_contact`. Vorzeichenbehafteter Abstand entlang einer Richtung: `num/vector3d.rs:356` `distance_along`. Ebene, Zylinder und Bohrung lesen: `bodyq/face_pair.rs:381`, `:398`, `bodyq/recognize/bores.rs:90`. Winkel zweier Ebenen: `bodyq/mid_joint.rs:696`. Gerundete Intervalle: `num/interval.rs:190` | nichts für die 1D-Kette | Kette, Vorzeichen, Grenzen, Worst Case und RSS in 1D: Summen, die die Anwendung selbst rechnet |
| 36587 Studien speichern | nicht nötig | nichts | vollständig Anwendung |
| 36588 Verteilungen | Zufallszahlen mit festem Startwert: `num/hash.rs:95` `Rng`, `:34` `mix` | `erfc` und `ln_gamma` in `num/fmath` (Issue 01) | Verteilungsarten, Cp, CSV-Import, Momente |
| 36590 Ketteneditor | nicht nötig | nichts | vollständig Anwendung |
| 36591 PMI und Passungen | Maße, Toleranzen, Bezüge: `step/pmi.rs:476`, `:247`, `:122`, gelesen mit `:881`, auf Körper gelegt mit `:972` | einzelne Felder, siehe unten | Auswahl der Quelle, Vorrang, Übersteuern, Tabelle ISO 286 |
| 36592 Kovarianz | Cholesky nur intern: `num/ordered_solve.rs:499` | nichts | Korrelation (PR 40179) ist Statistik ohne Geometrie |
| 36593 Monte Carlo | `num/hash.rs:95` | `erfc`, `ln_gamma` (Issue 01); schnelle Abfragen in vielen Lagen (Issue 02) | Ziehung, Vertrauensgrenzen, Abbruchregel |
| 36599 Temperatur | freie gleichmäßige Dehnung um einen Punkt: `num/math.rs:211` `uniform_scaling`, auf den Körper angewandt mit `crates/scx-brep/src/draft/transform.rs:1051`; richtungsabhängig mit einer regulären affinen Abbildung über dieselbe Funktion | nichts | Ausdehnungskoeffizienten, Temperaturfälle, Ankerpunkt als Wahl des Nutzers |
| 36600 Kette in der Ebene | sin, cos und atan2 mit Einschließung: `num/trig.rs:172`, geprüft in `crates/scx-num/tests/trig_enclosure.rs` | Kettenrechnung (Issue 01) | Editor, Schleifenauswahl |
| 36601 Kette im Raum | `num/math.rs:111` `Affine`, `:184` `rotation`, `num/motion3.rs:28`, Krawczyk-Beweis für geschlossene Gleichungen: `algo/krawczyk.rs:149` | Kettenrechnung mit bewiesenem Bereich, dazu Winkel und Achsabstand am Ende (Issue 01); Änderung eines Spalts an echten Flächen (Issue 03) | Bedeutung der Glieder, Auswahl der Bezugspunkte |
| 36603 Lage und Montage | 3-2-1-Lage aus Punkten: `algo/geom/align_321.rs:287`; Berührung und Überlappung zweier Körper: `bodyq/contact.rs:284`, `crates/scx-boolean/src/interference.rs:149`; bündige Flächen: `bodyq/flush.rs:244` | Abfragen in einer Lage (Issue 02), Änderungsrate und alle gleich nahen Stellen (Issue 03) | Montagefolge, Anlageregel, Spielverteilung, Bereich über alle zulässigen Lagen |
| 36604 Zonen und Bezüge | Bohrungsachse mit Länge: `bodyq/cylinder_extent.rs:44`; Bereich einer Fläche entlang einer Richtung: `bodyq/range_along.rs:25`; Bezugselemente konstruieren: `algo/geom/datum.rs:448`, `:487`, `:535` | Bezugssystem mit Rangfolge und verbleibenden Freiheiten (Issue 05) | Materialbonus, Normregeln, Abdeckungstabelle, Zonenprüfung an Punkt, Achse und Ebene |
| 36605 Berichte | nicht nötig | nichts | vollständig Anwendung |
| 36606 Zuweisung, Passscheiben | nicht nötig | nichts | vollständig Anwendung |
| 36609 Gemischte Rechnung | wie 36586 und 36593 | nichts | vollständig Anwendung |
| 36610 Verstellweg | nicht nötig | nichts | vollständig Anwendung |
| 36611 Abgeleitete Ketten | bündige Flächen: `bodyq/flush.rs:244`; gegenüberliegende Ebenen und Zylinder: `bodyq/face_pair.rs:100`, `:317`; koaxiale Überdeckung: `bodyq/measure.rs:215`; Bohrungsstapel über mehrere Körper: `bodyq/recognize/stacks.rs:121`; Baugruppe mit Lagen: `step/products.rs:181` | nichts Eigenes; Issue 02 spart das Umrechnen jedes Teils in Weltkoordinaten | Suche nach dem Weg durch die Baugruppe |
| 36612 Bewegung, Kollision | Abstand und Tiefe in einer festen Lage: `bodyq/contact.rs:284`, `interference.rs:149` | erste Berührung oder erste Unterschreitung entlang eines Wegs, bewiesen (Issue 04), dafür Issue 02 | Wiedergabe, Überhöhung, Farben, Quittierungen |
