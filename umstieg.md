# Umstieg von `scx-xml` auf quick-xml

**Erledigt am 25. Dezember 2026:** Alle vier Branches nutzen quick-xml 0.43.0. Was gilt, steht in den PR-Texten von #462 und #472. Neu ist eine Grenze für die Dateigröße (1 GiB). Auch der Abschnitt „PMI-Datensätze“ ist erledigt: #471, #472 und #475 nutzen `scx_step::pmi` aus `main` (3d2378fa).

Der Rest ist die Notiz von vorher, Stand `claude/qif-read` 456be180.

Die Angaben zu `scx-xml` und `scx-qif` stammen aus dem Code. Die zu quick-xml sind aus dem Gedächtnis und vor dem Umbau an der gewählten Version zu prüfen.

## Was am XML-Leser und -Schreiber hängt

| Datei in `crates/scx-qif` | Was |
|---|---|
| `src/read/tree.rs` | Einzige Stelle, die Ereignisse liest: `Tree::within` mit `Reader`, `Event`, `Attribute`, `Limits`, `Position`, `skip_element`. Alles Weitere liest nur aus `Tree` und `At`. |
| `src/read/model.rs`, `src/read/results.rs` | Je ein Aufruf `scx_xml::decode` (Bytes zu Text, UTF-8 oder UTF-16) |
| `src/read/error.rs` | `XmlError` in `ReadError::Xml`, `Position` in `ReadError::Malformed`. Beide sind öffentlich, der Umstieg ändert also die Schnittstelle. |
| `src/write/document.rs` | Einzige Stelle, die schreibt: die Hülle `Xml` um `Writer` |
| `src/error.rs` | `WriteError` in `QifError::Text`, ebenfalls öffentlich |
| `tests/qif/tree.rs` | Eigener kleiner Leser der Tests |

Dazu `Cargo.toml`, `Cargo.lock` und die Texte in `src/lib.rs`, `src/read.rs`, `docs/`. Eigene Fehler- und Positionstypen in `scx-qif` würden die Bibliothek aus der öffentlichen Schnittstelle heraushalten.

## Was wir dann selbst prüfen müssen

Diese Prüfungen macht heute `scx-xml`:

| Grenze | Heute |
|---|---|
| Tiefe | höchstens 256 Ebenen |
| Attribute je Element | höchstens 256, Namensraum-Angaben mitgezählt |
| Länge eines Namens | höchstens 1024 Bytes |
| Knoten im Dokument | höchstens 2^24. Zählt auch, was wir überspringen. |
| `<!DOCTYPE` | wird an der Stelle abgelehnt, damit gibt es keine eigenen Entities |
| Entities | nur die fünf vordefinierten und Zeichenverweise, jeder andere Name ist ein Fehler |
| Abgeschnittene Datei | offenes Element am Dateiende ist ein Fehler. quick-xml meldet dort vermutlich nur das Ende. |
| Inhalt außerhalb der Wurzel, zweite Wurzel, keine Wurzel | Fehler |
| Falsches Endtag, doppeltes Attribut | Fehler, bei Attributen auch gleicher Name über zwei Präfixe |
| Verbotene Zeichen | Fehler in Text, Attributen und Zeichenverweisen |
| Namensräume | aufgelöst. Fremde Elemente überspringen wir, unbekannte Präfixe sind ein Fehler. |
| Kodierung | UTF-8 und UTF-16, andere abgelehnt |

Eine Grenze für die Dateigröße in Bytes gibt es bisher nicht, weder hier noch in `scx-xml`: Der Aufrufer übergibt die Bytes. Wenn quick-xml aus einem Datenstrom liest, muss sie dazukommen.

Bleiben unverändert, weil sie in `scx-qif` liegen: höchstens 2^22 behaltene Elemente (`MAX_ELEMENTS`) und 2^26 Schritte beim Folgen von Verweisen (`MAX_WORK`).

Der Schreiber muss weiter Steuerzeichen ablehnen (`QifError::Text`) und dieselben Bytes liefern.

Als Abnahme taugen die vorhandenen Tests: Abschneiden an jedem Byte, zufällige Schäden, DOCTYPE, zu tiefe Schachtelung. Nicht in `scx-qif` getestet, sondern nur in `scx-xml`: Attributzahl, Namenslänge, Knotenzahl, verbotene Zeichen, Namensraumfehler, UTF-16. Diese Tests müssten mit umziehen.

## Werte in Zoll

- **Lesen geht.** Die Umrechnung ist getestet, aber nur an Dateien, die die Tests selbst herstellen: ein Modell mit Zollfaktor und Messwerte in Zoll. Von Hand gelesen wurden auch NIST-Beispiele mit Anforderungen in Zoll.
- **Es fehlen Testdateien in Zoll aus anderen Systemen.** Im Repository liegt keine, und kein Test vergleicht Anforderungen in Zoll mit bekannten Werten.
- **Schreiben in Zoll fehlt.** Der Schreiber gibt immer mm und Radiant aus.

## PMI-Datensätze

`scx-qif` nutzt `scx_pmi_model` in `write.rs`, `write/requirements.rs`, `error.rs`, `read/model.rs`, `read/requirements.rs` und drei Testdateien. Bleiben die Datensätze in `scx-step`, ändern sich vor allem die Pfade zu `scx_step::pmi`. Die Abhängigkeit von `scx-step` besteht schon.
