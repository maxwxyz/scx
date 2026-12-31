# Bericht zu #4102

**Commit:** `e29c587a3ad0e86799b6f3479cfacb3b9d659003`, direkt auf dem Claim-Commit `929583fa10` (`main` 40e3be1075, 0.10.0).
**Texte:** `pr-text/4102.md`, `pr-text/issue-upright-edge-under-boss.md`.

## Nachgestellt

Alle sechs Zeilen der Tabelle kommen auf 40e3be1075 so heraus wie im Issue, mit Rundungen genauso. Zusätzlich abgelehnt: die 60 mm hohe Stange, wenn sie schräg im Raum steht.

## Ursache

`crates/scx-blend/src/keep_features.rs`, `kept_in_steps`, zwei Stellen:

- `let depth = depth_of(sheet) + sheet.max_length()`: Die Säule unter dem Zapfen geht um die Tiefe der Fase plus die längste Seite ihres Kastens nach unten, hier 5 + 24 = 29 mm bei 24 mm Stange.
- Danach lehnte jede andere Blende ab, deren Kasten den der Säule trifft. Beide Kästen liegen entlang der Weltachsen, daher die Ablehnung der schrägen Stange.

Die Vermutung im Issue stimmt also: Es ist die Säule, und entschieden wurde über die Kästen.

## Lösung

Der Kasten lehnt nicht mehr ab. Er sagt nur noch, wo genauer nachzusehen ist: Säule minus geblendeter Körper wird in seine Teile zerlegt, zurückgelegt wird nur das Teil am Zapfenfuß. Diesen Schritt gab es schon (PF9565). Abgelehnt wird nur noch, wenn dieses Teil an eine Fläche der anderen Blende stößt.

Verworfen: die Säule zu kürzen. Das hätte die Tabelle auch gelöst, aber nicht die 10 mm hohe Stange, deren Wand beide Fasen ganz aufbrauchen, und nicht die Stufe in einer Bohrung unter dem Zapfen.

## Gegenbeispiel

Klotz, obere Kante mit 2 und die senkrechte Kante daneben mit 5 gerundet, Zapfen über beiden. Der Abtrag der senkrechten Rundung hängt mit dem der oberen zusammen, die Säule würde ihn bis zum Boden auffüllen. Bleibt `OtherRound`. Ohne die Ablehnung wird der Körper falsch gebaut, das ist ausprobiert.

Zwei zu große Blenden an der Stange selbst taugen nicht als Gegenbeispiel: Sie lehnt schon die Planung ab, je nach Höhe mit `TooLarge`, `IntoMaterial` oder `GapUnder`.

## Geprüft

- `cargo xtask lint`, Clippy für scx-blend mit allen Zielen
- 595 Tests aus 57 Dateien zu Zapfen, Pfosten und Wandfuß: 593 grün, 2 sind im Repo dauerhaft ignoriert
- alle 2635 Lib-Tests von scx-blend grün
- Mit dem alten Quelltext fallen vier der fünf neuen Tests, der fünfte hält die Ablehnung
- Mit 3984 (`788221f7b2`) ohne Konflikt zusammengeführt und getestet: neue Tests, `boss_over_rim_blend`, `rim_middle_over_edge` und `foot_touches_side` grün. Dort nichts geändert, der Versuchszweig ist gelöscht.

Keine Toleranz und keine Erwartung geändert.

## Nebenfund

Eine gerundete senkrechte Kante unter einem Zapfen wird unter ihm mit weggeschnitten, der Zapfen hängt über einer Lücke, der Check meldet nichts. Auf `main` 40e3be1075 bestätigt, bis 41,66 mm³ in den Beispielen. Text liegt bereit, nach Duplikaten habe ich nicht gesucht.

## Grenze

Netze bei Naht 0 Grad werden auf diesem `main` weiter wegen #3841 abgelehnt. Der neue Test prüft Netze deshalb nur bei 90 und 180 Grad.

## Offen für die Übertragung

`AGENTS.md` verlangt in jeder PR-Beschreibung, welche KI-Modelle mit Version was gemacht haben. Das steht nicht in `pr-text/4102.md`, weil ich Modellnamen nicht in PR-Texte schreiben darf. Code, Tests und Texte kommen aus dieser einen Sitzung, ohne Untersitzungen.
