# Hohle Teile mit scx: Messung und Ursachen

## Nachmessung mit beiden Korrekturen

Gemessen mit `c45bc81d0a`, das ist #4631 (`a246171b7c`) und #1433. Dieselben 65 STEP-Dateien, `FILE_NAME` wieder neutral. Längen in mm, Volumen in mm³.

| STEP-Datei | vorher, Standard | jetzt, Standard | vorher, Vernähen | jetzt, Vernähen |
| --- | --- | --- | --- | --- |
| klein, gross 04 und 11 (mehrere Schalen, gemeinsame Kanten, 4 Dateien) | abgelehnt | **Körper**, 47547,61 / 45198,33 | Blatt ohne Volumen | **Körper**, gleich |
| klein, gross, guss 05 (eigene Kanten, 3 Dateien) | offenes Blatt | offenes Blatt, Hinweis `OpenEdgesMeet` | Blatt ohne Volumen | **Körper**, 47547,61 / 45198,33 / 127911,80 |
| klein 07 mit 0,0005, 0,001 und 0,002, gross 07 mit 0,001 | offenes Blatt | offenes Blatt, Hinweis `OpenEdgesMeet` | offenes Blatt, kein Grund | **Körper**, 47547,31 / 47547,01 / 47546,40 und 45198,33 |
| klein 07 mit 0,003 und 0,004, gross 07 mit 0,004 und 0,01 | offenes Blatt | offenes Blatt, Hinweis `OpenEdgesMeet` | offenes Blatt, kein Grund | offenes Blatt, `NotSewn` mit Fläche (#257, #365, #719, #630) |
| alle übrigen 50 | wie unten | unverändert | wie unten | unverändert |

- Von den 15 Dateien, an denen die beiden Korrekturen arbeiten, werden 11 ein Körper mit richtigem Volumen. Die vier übrigen liegen weiter auseinander, als die Datei mit 0,005 angibt, und bleiben offen.
- Unverändert abgelehnt (`step_waits_seamless`): kuppel p_0001, p_0005, p_001, p_004 und guss 08, Reihen 1 und 2, zusammen 12 Dateien. Das ist der Fall „Naht endet vor dem Pol“ (2738).
- FreeCAD-Dateien über `scx-cadir`: alle 50 gleich, siehe `fcstd-hohl-ergebnis.md`.

## Erste Messung und Ursachen

Gemessen mit scx main `9dea5b59fa5f00a1f765790e91ba9c70d091e601` (0.11.0), dem neuesten Stand, der hier greifbar war. Programm und System im `FILE_NAME` neutral gesetzt, das Ergebnis ist ohne und mit Änderung gleich. Jede STEP-Datei ergibt höchstens einen Körper, nichts wird übersprungen. „Vernähen“ ist `closing_gaps()`. Längen in mm, Volumen in mm³.

| STEP-Datei | Standard | mit Vernähen |
| --- | --- | --- |
| klein, gross, guss: 00, 01, 03, 09, 12, 20 (soweit vorhanden) | geschlossen, 7 / 20 / 83 Flächen, 47547,61 / 45198,33 / 127911,80, keine Meldung | gleich |
| klein, gross 10 (Fläche verkehrt) | geschlossen, richtig, Meldung `TurnedFace` | gleich |
| klein, gross 02 (Fläche fehlt) | abgelehnt (`SidesDisagree`) | abgelehnt: „do not bound a solid (open)“, richtig |
| klein, gross 04 und 11 (mehrere Schalen, gemeinsame Kanten) | **abgelehnt** (`SidesDisagree`) | **Blatt**, alles vernäht, kein Volumen |
| klein, gross, guss 05 (eigene Kanten) | **offenes Blatt** (29 / 89 / 432 freie Kanten), nur Befunde zu Punktpaaren | **Blatt**, alles vernäht, kein Volumen |
| klein, gross 06 (Körper, eigene Kanten) | abgelehnt (`SidesDisagree`) | geschlossen, richtig |
| klein, gross 07 (eigene Kanten, Versatz, 8 Dateien) | **offenes Blatt** | **offenes Blatt**, Grund wird nicht gemeldet |
| klein, gross 08 (Versatz, 8 Dateien) | geschlossen, klein 47547,77 bis 47548,92, gross 45198,33 | gleich |
| kuppel ref, p_m002, p_y | geschlossen, 7 Flächen, 28515,52 | gleich |
| kuppel p_0001, p_0005, p_001, p_004 | **abgelehnt** (`step_waits_seamless`, Kugelfläche #254) | abgelehnt |
| guss 08, Reihe 3 (4 Dateien) | geschlossen, 83 Flächen, 127899,20 bis 127910,23 | gleich |
| guss 08, Reihen 1 und 2 (8 Dateien) | **abgelehnt** (`step_waits_seamless`, Kugelfläche #2875) | abgelehnt |

Anders als SolidCraft verliert scx keine Fläche still, sondern lehnt den ganzen Körper ab. gross/08 und 12 sind in scx richtig.

**Ursachen.** Jede mit einem Versuch bestätigt, der nicht geliefert wird.

1. **Kuppel, Gehäuse (Nachbar von scx 2738, nicht dieselbe Ursache).** 2738 meint einen Punkt, der weiter als die Genauigkeit vom Pol liegt. Hier liegt er innerhalb, aber die Naht endet vor dem Pol. `split_at_poles` (`scx-step/src/assemble/seam.rs:718`) behandelt nur das Ende hinter dem Pol. Betroffen ist jeder Versatz von 0,00001 bis 0,005 zur Nahtseite hin (hier +X). Mit dem gespiegelten Fall bauen alle 12 Dateien, und auch ein Beispiel mit der Meldung aus 2738.
2. **04, 05, 11 (scx 1433, erster Punkt).** Wie dort beschrieben ist der Punkt schon richtig. Offen ist der Fall mehrerer offener Schalen: `close` (`scx-step/src/build.rs:458`) verlangt beim Vernähen nur ein Blatt. Verlangt man einen Körper, stimmen alle sieben Dateien.
3. **07 (steht in keinem der beiden).** `write_pcurves_projecting` (`scx-brep/src/pcurve.rs:1105`) verlangt für die Polkante eine Kurve. Eigener Issue-Text. Mit 2. und 3. schließen klein bis 0,002 und gross 0,001. Darüber liegen Punkte, die zusammengehören, 0,007 bis 0,029 auseinander, also weiter als die 0,005 der Datei.

**Unterscheiden in der App.** scx liefert es schon: `ImportedBody::kind` sagt, was die Datei angibt, `Built::kind`, was gebaut wurde. Für eigene Dateien hält `ClosedModels::Surfaces` die geschlossene Schale als Fläche (an 12 gemessen). Es fehlt ein Hinweis bei offenen Flächenmodellen, deren Kanten aufeinander liegen.

FreeCAD-Dateien: `pr-text/fcstd-hohl-ergebnis.md`.
