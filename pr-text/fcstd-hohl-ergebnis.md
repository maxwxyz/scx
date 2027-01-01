# Hohle FreeCAD-Dateien mit scx

Stand scx main `9dea5b59fa` (0.11.0), Dateien aus `93d7b93b`. Längen in mm, Volumen in mm³. Ursachen und Nummern wie in `step-hohl-ergebnis.md`.

**Nachmessung mit `c45bc81d0a` (#4631 und #1433):** alle 50 Dateien ergeben über `scx-cadir` dasselbe wie in der Tabelle, mit und ohne Vernähen. Das war zu erwarten: #1433 ändert den STEP-Leser, und `scx-cadir` bekommt hier jede Schale als eigene Region und vernäht nur innerhalb einer Region. Den Versuch mit allen Flächen in einer Region habe ich nicht wiederholt.

scx liest weder BREP noch FCStd, aber ein neutrales Modell (`scx-cadir`). SolidCraft 0.79.0 liest FCStd über cadmpeg in CADIR und von dort mit `solidcore-cadir`. `crates/kernel-scx` nimmt noch nichts an (kein `from_neutral`, scx 0.5.0; Stand `4d825392` des Forks, Zweig `claude/auftrag-step-hohl`). Ich habe cadmpeg 0.7.13 mit eigener Übersetzung an `scx-cadir` gehängt:

| Ordner | `scx-cadir` |
| --- | --- |
| platte (20) | alle geschlossen, 7 Flächen, 28512,79 bis 28519,03 |
| gehaeuse (13) | alle geschlossen, 83 Flächen, 127899,20 bis 127915,64 |
| flaechen: 05_zwei_koerper | 2 Körper, 59 und 24 Flächen, zusammen 240077,37, richtig |
| flaechen: übrige 16 | **nur offene Blätter**, eines je Schale, auch mit Vernähen |

- **Kugel: derselbe Code wie STEP.** Es geht hier nur gut, weil `scx-cadir` die Flächentoleranz (1e-7) als Genauigkeit nimmt und die der Punkte nicht beachtet. Gibt man der Fläche die Punkttoleranz, scheitern 7 von 20 Platten und 8 von 12 versetzten Gehäusen mit derselben Meldung.
- **Einzelflächen: anderer Ort.** Jede Schale kommt als eigene Region, und `scx-cadir` vernäht nur innerhalb einer Region. Legt die App alle Flächen in eine Region und verlangt einen Körper, schließen 01 bis 04, guss 05 und klein 04, 05, 06, 11, 12 mit richtigem Volumen (Abweichung höchstens 0,16). 02 wird als offen abgelehnt, 07 scheitert weiter (`near_end`).
- FreeCADs Volumen weicht bei versetzten Punkten ab, am stärksten bei `zufall_d0.004_0` (30754,14 statt 28515,5; scx 28512,79).
