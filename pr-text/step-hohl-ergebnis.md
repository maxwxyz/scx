# Hohle Teile mit scx: Messung und Ursachen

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
