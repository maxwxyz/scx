# Toleranzrechnung: was scx schon kann, was fehlt

Geprüft gegen `tangency-labs/scx` `main`, Commit `f61b022f7789c9a7ebbfe324a86a3b2051c6fd48` (25.12.2026). Alle Datei- und Zeilenangaben gelten für diesen Stand. Gemeint ist die Rechnung, wie weit ein Schließmaß schwankt, wenn alle Teile innerhalb ihrer Toleranzen liegen (SolidCraft-Plan 36583). Die Rechentoleranzen des Kerns (`docs/09-tolerances.md`) und der Austausch von PMI (scx 436) sind nicht gemeint.

## Kurzfassung

- scx kennt heute keine Toleranzrechnung. Weder Code noch Dokumentation noch ein bestehendes Issue behandeln sie. scx 436 legt sie ausdrücklich in SolidCraft ab ("What stays in SolidCraft").
- Der größte Teil von 36583 braucht vom Kern nichts Neues: Studien, Editor, Verteilungen, Berichte, Zuweisung, Verstellwege und Temperaturfälle sind Sache der Anwendung.
- Drei Dinge fehlen im Kern: die Änderung eines Spalts bei kleiner Bewegung samt allen gleich nahen Stellen (Issue 03), die bewiesene erste Berührung entlang einer Bewegung (Issue 04) und das Bezugssystem aus einer geordneten Folge von Bezügen (Issue 05).
- Eine vorhandene Abfrage ist für diesen Zweck zu langsam: Bei einem leicht gekippten Stift in seiner Bohrung braucht `contact` 0,2 bis 1 s, beim geraden 3 ms. Die gemeldete Überlappung ist dort 0 bis 15 mm statt 0,001 mm (Issue 02).
- Dazu kommt eine Portierung: die Rechnung für Ketten aus SolidCraft-PR 40178 und zwei Sonderfunktionen aus PR 40179 (Issue 01).
- Beim Lesen von Dateien fehlen Maße zwischen zwei Teilen einer Baugruppe (Kommentar zu 424) sowie Teilekennung und Zeitpunkt der Messwerte (Kommentar zu 434).

## Tabelle je Teilaufgabe

Kürzel: `bodyq` = `crates/scx-bodyq/src`, `num` = `crates/scx-num/src`, `algo` = `crates/scx-algo/src`, `step` = `crates/scx-step/src`. "Issue 01" bis "Issue 05" sind die Entwürfe in diesem Ordner.

| Teilaufgabe | In scx vorhanden | Fehlt im Kern | Gehört nicht in den Kern |
|---|---|---|---|
| 36586 Schließmaß | Abstand zweier Flächenmengen mit Beweisklammer und Zeugenpunkten: `bodyq/contact.rs:328` `faces_contact`. Vorzeichenbehafteter Abstand entlang einer Richtung: `num/vector3d.rs:356` `distance_along`. Ebene, Zylinder und Bohrung lesen: `bodyq/face_pair.rs:381`, `:398`, `bodyq/recognize/bores.rs:90`. Winkel zweier Ebenen: `bodyq/mid_joint.rs:696`. Gerundete Intervalle: `num/interval.rs:190` | nichts für die 1D-Kette | Kette, Vorzeichen, Grenzen, Worst Case und RSS in 1D: Summen, die die Anwendung selbst rechnet |
| 36587 Studien speichern | nicht nötig | nichts | vollständig Anwendung |
| 36588 Verteilungen | Zufallszahlen mit festem Startwert: `num/hash.rs:95` `Rng`, `:34` `mix` | `erfc` und `ln_gamma` in `num/fmath` (Issue 01) | Verteilungsarten, Cp, CSV-Import, Momente |
| 36590 Ketteneditor | nicht nötig | nichts | vollständig Anwendung |
| 36591 PMI und Passungen | Maße, Toleranzen, Bezüge am Einzelteil: `step/pmi.rs:476`, `:247`, `:122`, gelesen mit `:881`, auf Körper gelegt mit `:972` | einzelne Felder, siehe unten (Kommentare 424 und 434) | Auswahl der Quelle, Vorrang, Übersteuern, Tabelle ISO 286 |
| 36592 Kovarianz | Cholesky nur intern: `num/ordered_solve.rs:499` | nichts | Korrelation (PR 40179) ist Statistik ohne Geometrie |
| 36593 Monte Carlo | `num/hash.rs:95` | `erfc`, `ln_gamma` (Issue 01); bezahlbare Abfragen bei gekippten Stiften (Issue 02) | Ziehung, Vertrauensgrenzen, Abbruchregel |
| 36599 Temperatur | freie gleichmäßige Dehnung um einen Punkt: `num/math.rs:211` `uniform_scaling`, auf den Körper angewandt mit `crates/scx-brep/src/draft/transform.rs:1051`; richtungsabhängig mit einer regulären affinen Abbildung über dieselbe Funktion | nichts | Ausdehnungskoeffizienten, Temperaturfälle, Ankerpunkt als Wahl des Nutzers |
| 36600 Kette in der Ebene | sin, cos und atan2 mit Einschließung: `num/trig.rs:172`, geprüft in `crates/scx-num/tests/trig_enclosure.rs` | Kettenrechnung (Issue 01) | Editor, Schleifenauswahl |
| 36601 Kette im Raum | `num/math.rs:111` `Affine`, `:184` `rotation`, `num/motion3.rs:28`, Krawczyk-Beweis für geschlossene Gleichungen: `algo/krawczyk.rs:149` | Kettenrechnung mit bewiesenem Bereich, dazu Winkel und Achsabstand am Ende (Issue 01); Änderung eines Spalts an echten Flächen (Issue 03) | Bedeutung der Glieder, Auswahl der Bezugspunkte |
| 36603 Lage und Montage | 3-2-1-Lage aus Punkten: `algo/geom/align_321.rs:287`; Berührung und Überlappung zweier Körper: `bodyq/contact.rs:284`, `crates/scx-boolean/src/interference.rs:149`; bündige Flächen: `bodyq/flush.rs:244` | Tempo und Tiefe bei Stift in Bohrung (Issue 02), Änderungsrate und alle gleich nahen Stellen (Issue 03) | Montagefolge, Anlageregel, Spielverteilung, Bereich über alle zulässigen Lagen |
| 36604 Zonen und Bezüge | Bohrungsachse mit Länge: `bodyq/cylinder_extent.rs:44`; Bereich einer Fläche entlang einer Richtung: `bodyq/range_along.rs:25`; Bezugselemente konstruieren: `algo/geom/datum.rs:448`, `:487`, `:535` | Bezugssystem mit Rangfolge und verbleibenden Freiheiten (Issue 05) | Materialbonus, Normregeln, Abdeckungstabelle, Zonenprüfung an Punkt, Achse und Ebene |
| 36605 Berichte | nicht nötig | nichts | vollständig Anwendung |
| 36606 Zuweisung, Passscheiben | nicht nötig | nichts | vollständig Anwendung |
| 36609 Gemischte Rechnung | wie 36586 und 36593 | nichts | vollständig Anwendung |
| 36610 Verstellweg | nicht nötig | nichts | vollständig Anwendung |
| 36611 Abgeleitete Ketten | bündige Flächen: `bodyq/flush.rs:244`; gegenüberliegende Ebenen und Zylinder: `bodyq/face_pair.rs:100`, `:317`; koaxiale Überdeckung: `bodyq/measure.rs:215`; Bohrungsstapel über mehrere Körper: `bodyq/recognize/stacks.rs:121`; Baugruppe mit Lagen: `step/products.rs:181` | nichts | Suche nach dem Weg durch die Baugruppe |
| 36612 Bewegung, Kollision | Abstand und Tiefe in einer festen Lage: `bodyq/contact.rs:284`, `interference.rs:149` | erste Berührung oder erste Unterschreitung entlang eines Wegs, bewiesen (Issue 04); Issue 02 macht sie erst bezahlbar | Wiedergabe, Überhöhung, Farben, Quittierungen |

## Wohin mit 40178 und 40179

| Teil | Empfehlung | Grund |
|---|---|---|
| `placement_chain` (40178) | nach `scx_algo::geom`, auf scx-Typen umgeschrieben | Geometrie auf Intervallen. `Ivl`, `Trig`, `Affine`, `Budget` und `Stop` sind da, es entfallen die eigenen Typen der PR |
| `erfc`, `ln_gamma` (40179) | nach `scx_num::fmath` | eine Mathebibliothek, auf jeder Plattform dieselben Bits |
| `process_spread`, `normal_tail`, `failure_limit`, `correlation` (40179) | außerhalb des Kerns | reine Statistik, kein Kernteil würde sie aufrufen |

`docs/research/107-app-geometry-onto-scx.md` §5 legt fest, dass keine neue Crate entsteht und allgemeine Mathematik in eine Basis-Crate geht. Beide PRs können in SolidCraft unverändert zu Ende gebracht werden.

## Eingaben aus Dateien: fehlende Felder

Stand scx `main`, dazu die Köpfe der offenen PRs (456, 461, 467, 470, 472). Was dort schon ergänzt wird, ist nicht als Lücke gezählt.

| Eingabe | Reicht es? | Fehlt |
|---|---|---|
| Maß am Einzelteil | ja. Wert, Abmaße, Grenzen, Bezug auf Flächen; Kennung und weitere Angaben mit 461 und 470 | nichts |
| Maß zwischen zwei Teilen einer Baugruppe | nein. Probe mit eigener Datei: übersprungen mit `NoItems` | Pfad der Verwendung je Seite (`COMPONENT_PATH_SHAPE_ASPECT`), siehe `kommentar-424.md` |
| Passung | nur Buchstabe und Grad (`step/pmi.rs:457`) | Zahlenwerte nach ISO 286. Die Tabelle gehört in die Anwendung |
| Bezüge und Toleranzen | ja für die Reihenfolge und gemeinsame Bezüge; Modifikatoren mit 467 | ein Bezugssystem als Geometrie (Issue 05) |
| Allgemeintoleranzen | mit 456 | nichts für Studien |
| Pfade und Lagen der Baugruppe | ja, `step/products.rs:79`, `:181` | keine direkte Verbindung von `PartPmi::shape` (PRODUCT_DEFINITION_SHAPE) zu `Part::definition` (PRODUCT_DEFINITION). Aus der Datei in einem Schritt lesbar, daher kein eigenes Issue |
| Statistische Angaben | nur das Kennzeichen "statistical" (470) | Cp, Cpk und Streuung habe ich in den Feldern von 470 nicht gefunden. Sie kommen aus Messwerten oder vom Nutzer |
| Messwerte aus QIF (472) | Wert, Grenzen, Status, Unsicherheit und Anforderung reichen für Mittelwert und Streuung eines Merkmals | gemessenes Teil, Seriennummer, Pfad in der Baugruppe, Zeitpunkt. Ohne Teilekennung ist keine Korrelation (36592) möglich, siehe `kommentar-434.md` |
| Ausdehnungskoeffizient | nein, Werkstoff liefert Name und Dichte (`step/material.rs:52`) | Wert gehört in die Werkstoffdaten der Anwendung |

## Temperatur (36599)

Der Kern muss nichts Neues liefern. Nötig sind je Teil die Lage, ein Bezugspunkt und eine gleichmäßige Dehnung um ihn. Das leisten `Affine::uniform_scaling` und `Draft::transform`. Probe mit den Zahlen aus 36599, vereinfacht als Block von 99,95 mm in einer Öffnung von 100 mm statt Welle in Bohrung: kaltes Spiel 0,05 mm, bei 45,4 K Erwärmung noch 0,00011 mm Spiel, bei 50 K Überlappung von 0,00492 bis 0,00494 mm, rechnerisch 0,0049425. Ungleichmäßige Temperatur im Teil und behinderte Dehnung sind Festigkeitsrechnung.

## Was im Probelauf gemessen wurde

Eigenes Messprogramm gegen `f61b022`, Release, vier Kerne in der Cloud, ein Thread. Zeiten sind meist Einzelmessungen und taugen als Größenordnung. Die Einheiten des Budgets sind der verlässlichere Vergleich. Keine Tests von scx ausgeführt.

| Fall | Ergebnis |
|---|---|
| Stift ⌀9,8 mittig in Bohrung ⌀10, Platte 10 mm | Spalt 0,1; 663 Einheiten, 3 ms |
| derselbe um 0,5° gekippt | 0,056177 richtig; 63.777 Einheiten, 0,3 s |
| derselbe um 1,13° gekippt | 0,000423 richtig; 251.060 Einheiten, 1,1 s |
| um 0,101 verschoben | Überlappung erkannt, Tiefe [0; 15] mm statt 0,001 |
| Änderung bei 0,5° je weiterem Winkel | −5,043442 mm/rad aus zwei Abfragen und aus dem Zeugenpaar |
| Stift mittig, quer verschoben | −1 mm/mm in jeder Richtung, das eine Zeugenpaar kann das nicht zeigen |
| Würfel 2 mm, Wand 0,4 mm, Schritte 5 mm | alle Stützstellen frei, Wand übersprungen |
| Platte mit 406 Flächen verschieben, dann `contact` | 13 ms gegen 65 ms |

Die letzte Zeile hat einen Entwurf erledigt: Ich hatte Abfragen auf Körper mit Lage (`Placed`, `docs/01-architecture.md` C14) als eigenes Issue vorgesehen. Das Verschieben kostet nur 2 bis 19 % der Abfrage, das trägt kein eigenes Issue. `Placed` steht jetzt als offene Frage in Issue 04.

## Reihenfolge

| Schritt | Issue | Gleichzeitig möglich |
|---|---|---|
| 1 | 02 Stift in Bohrung | mit 01 und 05, keine gemeinsamen Dateien |
| 1 | 01 Kette, `erfc`, `ln_gamma`, sobald 40178 und 40179 gemerged sind | mit allen anderen |
| 2 | 03 Änderungsrate und nächste Stellen | nicht mit 02 oder 04, alle drei bauen auf der Suche in `contact.rs` auf |
| 3 | 04 erste Berührung | mit 01 und 05 |
| 4 | 05 Bezugssystem, kleinster Nutzen | jederzeit |

Die Kommentare zu 424 und 434 sind unabhängig. 434 sollte bald kommen, solange PR 472 offen ist.

SolidCraft kann 1D-Ketten, Studien, Editor, Berichte, Temperatur und Zuweisung ohne eines dieser Issues bauen. Auf scx warten nur 36601 für echte Flächen, 36603, 36604 zum Teil und 36612.

## Offene Fragen an die Maintainer

1. **Rang:** `docs/04-decisions.md:67` lässt Fähigkeiten über solidcore hinaus warten. Empfehlung: 02 jetzt, weil es vorhandene Abfragen brauchbar macht, der Rest, wenn SolidCraft 36601 beginnt.
2. **Statistikmodule aus 40179:** Empfehlung außerhalb des Kerns lassen.
3. **`erfc` und `ln_gamma`:** Empfehlung sofort korrekt gerundet, weil `fmath` das für jede Funktion zusagt.
4. **`Placed` aus C14:** Empfehlung nur so weit bauen, wie Issue 04 es braucht.
5. **Rate nur aus den nächsten Stellen oder aus allen gelisteten?** Empfehlung nur aus den nächsten.
6. **Bezugssystem in scx oder in der Anwendung?** Empfehlung `scx-algo`, weil dort schon entschieden wird, was als parallel gilt. Ein Nein ändert an den anderen Issues nichts.

## Eigene Entscheidungen

- Issue 05 bleibt eigenständig, obwohl es klein ist. Es ist der Vorschlag mit dem schwächsten Grund.
- Der Bereich über alle zulässigen Lagen bei Spiel bleibt in der Anwendung. Er ist ein Optimierungsproblem über die Lagen der Teile und baut auf Issue 03 auf.
- Für geschlossene Schleifen (36601) gibt es kein Issue. Der Beweis mit `krawczyk` ist vorhanden, ein Bedarf im Kern noch nicht gezeigt.
- Die Obergrenzen für Arbeit in Issue 02 (5.000 und 20.000 Einheiten) sind mein Vorschlag, nicht aus einem Entwurf abgeleitet.
- `00-tracker-tolerance-analysis.md` nennt die Issues beim Namen. Die Nummern trägt ein, wer sie anlegt.

## Nicht gelesen oder nicht geprüft

- ISO 1101, 5459, 2692, 286 und ASME Y14.5 sind kostenpflichtig und wurden nicht gelesen. Regeln daraus stehen nur so in den Texten, wie 36604 sie nennt.
- Die Arbeiten von Danskin und von Tang, Kim und Manocha sind nur über ihre Titeldaten geprüft, der Volltext war nicht erreichbar. Die Regel zur einseitigen Ableitung habe ich an den Beispielen in Issue 03 nachgerechnet.
- Von der CAx-IF-Praxis 4.1 habe ich für den Kommentar zu 424 Abschnitt 9.3.4 gelesen, nicht das ganze Dokument.
- SolidCraft 36551 und 36552 (Bezugssysteme, verknüpfte Zonen) lagen mir nicht vor. Vor dem Anlegen von Issue 05 dagegen prüfen. Ebenfalls nicht gelesen: 36614 und die Enden von 36590, 36592, 36593, 36605 und 36606.
- Von den offenen scx-PRs habe ich einzelne Dateien der Köpfe gelesen, nicht die Beschreibungen.
- Die Testdatei zum Kommentar 424 ist von Hand geschrieben und enthält nur die nötigsten Einträge. Eine echte Datei mit Maßen zwischen Teilen lag nicht vor.
- Tempo auf anderen Rechnern, Kegelstifte, Freiformflächen und Baugruppen mit vielen Teilen wurden nicht gemessen.
