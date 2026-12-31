# Pause: Messung zu PR 3180

Angehalten am 31.12.2026. Es laufen keine Bauten und keine Tests mehr.

## Stand

- Zwischenstand der Lieferung: Zweig `claude/prism-folds-slant-17987422591673`, Commit `c3220476463123333dc7a7a44383b68f6b6342fd`, direkt auf `38b58144b2`. Als unfertig gekennzeichnet.
- Messprogramm: `pr-text/3180/f3180.rs`. Es gehört als Beispiel nach `crates/scx-boolean/examples/` und wird nicht mit abgegeben.
- Gemessen auf main `d99c53aa8b`, ohne den PR und mit ihm zusammengeführt.

## Gemessen

Die Form aus 2667. Jede Zelle hat 48 Läufe: Schnitt, Abzug und Vereinigung, beide Reihenfolgen, beide Lagen, zwei Längen, `Prove` und `Sample`. Gezählt sind die Läufe mit richtigem Volumen, sauberer Prüfung und erhaltenem Streifen.

| Streifen | Drehung | main | main mit PR | mit meiner Änderung |
|---|---|---|---|---|
| genau 0,00001 | 0° | 0 | 48 | 48 |
| genau 0,00001 | 1° | 8 | 8 | 48 |
| genau 0,00001 | -1° | 8 | 8 | 48 |
| 0,000010000001 | 0° | 48 | 48 | nicht gemessen |
| 0,0000099 | 0° | 16 | 16 | nicht gemessen |
| 0,0001 | 0° und ±1° | 48 | 48 | 48 |

- **Der PR wird weiter gebraucht.** Seit 0.8.0 ist der Fehler aus 2667 nicht weg: Bei genau 0,00001 lehnt main alle 48 Läufe ab, mit `Defect(Seeds)` oder `Defect(Trace)`. Etwas breitere Streifen baut main schon ohne den PR.
- **Bei 1° hilft der PR bisher nicht.** `pierced` überspringt jede schräge Falte.
- **2653 ist schon in main**, mit #3179 (`d1f54caf5f`). Selbst nachgemessen habe ich das nicht.

## Änderung im Zwischenstand

- `pierced` sucht den Punkt, an dem die Falte die Wand wirklich trifft, statt des nächsten Punkts zur Kante.
- Steht die Falte senkrecht auf der anderen Wand der Kante, trifft sie auch deren Verlängerung. `Apart` nennt jetzt die Wand, in die der Streifen läuft, und das Stück neben der anderen Wand entfällt.
- Zwei Tests in `zone_apart.rs` mit Volumen von Hand: 1° und -1°, und der gespiegelte Körper, dessen Falte schräg auf die Wand trifft.

Raster mit 28 Winkeln von -85° bis 85° bei genau 0,00001: 1312 von 1344 Läufen gut, beim gespiegelten Körper 1176 von 1344. Der Rest:

- Fast bündige Enden bei 0,0001° bis 0,01°. Das ist bei 0,0001 Breite genauso, hat also nichts mit dem Streifen zu tun.
- Gespiegelt bei -75° und -85°: Die Falten laufen nur außen an der Kante vorbei. Das Volumen stimmt, aber ein entfernter Kontakt wird vermerkt. Für die Vereinigung bei -75° ist das auf main genauso, den Rest habe ich dort nicht verglichen.

## Fehlt

- Von den Tests lief nur `zone_apart.rs` auf dem Zwischenstand, alle bestanden. Offen: alle Tests von `scx-boolean`, `cargo xtask lint`, und dass die neuen Tests ohne die Änderung rot sind.
- Der Zwischenstand auf aktuellem main zusammengeführt, mit den Tests dort.
- 2653 messen, mit und ohne den PR.
- Der Abgleich mit der Tabelle im PR-Text. Die Texte von 2667, 2653 und 3180 kann ich von hier nicht lesen, sie liegen auf keinem Zweig des Forks.
- `pr-text/3180-messung.md`.

## Nächster Schritt

1. Bitte die Texte von 2667, 2653 und 3180 auf einen Zweig legen, zum Beispiel `claude/auftrag-3180`.
2. Neue Tests ohne die Änderung laufen lassen, dann alle Tests von `scx-boolean` und den Lint.
3. Mit main zusammenführen, 2653 messen, den Bericht schreiben.
