# Bericht zu den Bot-Hinweisen (Auftrag des PR-Managers)

Je PR ein Commit direkt auf dem Baum des genannten Kopfs, alle auf `claude/serene-cerf-oxtaxn`. Die Köpfe stimmten beim Holen mit den genannten überein. Den Wortlaut der Hinweise auf GitHub konnte ich nicht lesen, geprüft ist die Stelle, die der Auftrag nennt.

**Autor:** Die Commits tragen die Identität, die in dieser Umgebung eingestellt ist. Eine andere setze ich erst, wenn Max es selbst sagt.

| PR | Kopf | Commit |
|---|---|---|
| 2569 | `9aefc61996a755272a7a7141206bedfa5e0a8fb6` | `5a8bdb9bc6d8430dd93e8c22ec335455ff57ceb1`, dazu `fe4e5f3cf0d5bf0abb37afe730a1e25b52ef3c5a` (beide schon auf dem PR) |
| 2571 | `f0e8c531a60dd92203db837c20d7177d6d1a59d1` | `3459a87a2da7f7ef207e437caccdff056602f9fd` |
| 2574 | `e1638ed966a0d11186492f3e90143233dde1b6d7` | `bd4a7ceb3e126df52ab469d9bfb65c27e48c2e8b` |
| 2628 | `ff4f02508ed0b5afa03a40edc0726c6de5bdf88e` | `224dde287cdd9e1a267b68e3bc8ab40677dd27ce` |
| 2597 | `5a656d20104284c9699874c3e8bab64ebd1c59a1` | `67678e2734a667dfd4d4420ec9cd46130bf33293` (nur vorbereitet) |

## Hinweise

| Hinweis | Trifft zu? | Was gemacht wurde |
|---|---|---|
| 5094304849 (2569) | Ja | Die Fase wird an der Berührstelle auf einem zehnmal genaueren Netz gebaut, das Volumen bleibt bei jeder Nahtlage innerhalb 1e-4. Einzelheiten in `pr-text/2569-bericht.md`. |
| 5094321902 (2571) | Ja, kein falscher Körper | Die Länge, nach der sich ein geschlossenes Netz ohne gespeicherte Periode wiederholt, wird vom Netz gelesen. Vorher wurden 16 von 32 Nahtlagen abgelehnt (`AtSeam`), jetzt bauen alle 32 mit 2193.967366. |
| 5094307887, 5094307892, 5094307897, 5094307902 (2574) | Ja | Das Lesen der flachen Netze beim Löschen, bei Dach und Schräge und beim Schieben zahlt jetzt und lässt sich abbrechen, ein verbrauchtes Budget wird gemeldet. |
| 5094307904 (2574) | Ja | Treffen sich die Wände genau am Ende, wird die verbrauchte Endfläche gemeldet (`FaceUsedUp`). |
| 5094258586 (2628) | Ja | Unentschiedene Flächen gelten als Ablehnung dieses Wegs, die späteren Wege werden versucht. |
| 5094258590, 5094258593 (2628) | Ja | Alle Schritte und das Lesen der Vorsprünge laufen auf einem Budget und stehen im Bericht. |
| 5093618826 (2597) | Ja | Der Test liest Radius, Art und Ebene aus dem einen Knoten `Blend` des Quaders, nicht mehr aus dem eingegebenen Punkt. |

## Geprüft

- **2569:** siehe `pr-text/2569-bericht.md`.
- **2571:** 106 Tests bestanden, 1 ignoriert, Clippy und `cargo xtask lint` ohne Befund. difftest lief dafür nicht. Die Zeile zu `net_goal` in `ADDED_SINCE_CAPTURE` steht auf dem Kopf des PR schon.
- **2574:** scx-local `--lib` 693 und 313 Tests zu Schräge, Löschen und Dach, scx-offset `--lib` 611 und 421 ausgewählte (4 ignoriert), scx-brep 328, Clippy und lint ohne Befund.
- **2628:** scx-offset `--lib` 614 und 728 ausgewählte (16 ignoriert), Clippy und lint ohne Befund.
- **2597:** die beiden Tests zum Fall Kugel und Quader in `script.rs` bestanden, Format ohne Befund. Gegenprobe: gibt das Skript 0,95 mal den Radius weiter, scheitert der Test. Clippy lief dafür nicht.
- Die neuen Tests scheitern ohne die jeweilige Korrektur.

## Nicht geprüft

- Der ganze Arbeitsbereich und die Kisten oberhalb der geänderten: das macht die CI.
- 2628: nichts auf den PR-Zweig übertragen, 2597 gehört in den Folge-PR.
