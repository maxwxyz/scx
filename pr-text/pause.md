# Pause, Stand 31.12.2026

Alle Läufe sind beendet, nichts läuft weiter. Alle Commits unten liegen auf dem Sitzungszweig.

## PR 3984 (Issue 3841): fertig, ein letzter Lauf fehlt

**Kopf für den Entwurf:** `4fbf7bb2178dfd5adcb8f75ffdad116e1b9638c6`

- **Fertig:** der rote Test aus der CI ist mit unverändertem Erwartungswert grün. Ursache war 3641 zusammen mit main 0.10.0, nicht 3841.
  Text und Bericht (`3841.md`, `3841-bericht.md`) sind auf diesem Stand.
- **Geprüft auf e4e1ce05d9** (gleicher Code, nur eine Testliste war älter): Lint mit Clippy sauber. `wider_than_the_open_end` und alle
  Module mit `pipe` oder `rim` im Namen, 677 Tests: 666 bestanden, 10 ignoriert, rot nur die veraltete Liste in `sc_d3_ball_rims`. Mit
  der neuen Liste lief dieses Modul auf 2a78bb16f3 durch, 15 von 15.
- **Rot:** nichts bekannt.
- **Nicht gelaufen:** Lint und `sc_d3_ball_rims` auf genau 4fbf7bb217 (abgebrochen), der ganze Lauf von scx-blend (CI).
- **Nächster Schritt:** Kopf auf den Entwurf nehmen, CI abwarten.
- **Befund zur CI:** gemeldet war nur ein roter Test in tests (1/4). `sc_d3_ball_rims` war auf 788221f7b2 noch grün, ihn hat erst der Fix
  betroffen, weil eine bisher abgelehnte Rundung jetzt richtig gebaut wird.

## PR 3641 (Issue 3605): braucht den Fix, sobald er auf 0.10.0 gesetzt wird

- **Fertig:** Kopf `dce653dddbd21910de124159c49a4898e9011064`, unverändert.
- **Rot:** zusammen mit main 40e3be1075 fällt
  `wider_than_the_open_end::a_blend_of_a_leaning_pipe_s_rim_wider_than_its_wall`.
- **Nächster Schritt:** `2a78bb16f39f198a8bc51f265a2d82312a34fb3e` übernehmen. Das ist 3641 mit main 40e3be1075, dem Fix und dem Eintrag im
  Kugeltest, ohne 3841. Derselbe Commit steckt in 3984.
- **Befund:** main allein hat den Fehler auch, an anderen Nähten (Rundung 4 am schrägen Rohr, Naht 1,9 rad abgelehnt, 0 gebaut).

## PR 4086 (Issue 3981): Zwischenstand, noch nicht einreichen

**Kopf:** `a9f9386db45fc7d723335f11aef3ce631d2482ba`, zwei Commits auf dem Claim-Commit 1cd3cc5899.

- **Fertig:** die Tabelle aus dem Issue neu gemessen, sie gilt auf main 40e3be1075 unverändert. Die Änderung in `overflow_first`, sechs
  Tests in `foot_past_side_beside_blend`. Lint mit Clippy sauber.
- **Verglichen mit main:** 2544 Aufrufe an 21 Formen, gebaut 1168 vorher, 2175 jetzt; 1438 Aufrufe an 14 Formen, 1018 vorher, 1313 jetzt.
  Keiner verloren, kein anderes Volumen, kein Befund.
- **Rot:** nichts bekannt.
- **Offen:** die betroffenen Module liefen nur zum Teil (1330 Tests, beim Abbruch 602 bestanden, 5 ignoriert, keiner rot). Unit-Tests
  fehlen. Die jetzige Fassung lief noch nicht zusammen mit 3641 und 3841, nur die erste.
- **Nächster Schritt:** auf a9f9386db4 die Module mit foot, feet, boss, post, overflow, first, pocket, crease, side, both, two_, bore oder
  past im Namen ganz laufen lassen, dazu die Unit-Tests; dann 4fbf7bb217 probeweise dazunehmen und dieselben Fuß- und Randmodule laufen
  lassen; danach `3981-bericht.md` schreiben und die zwei Vermerke in `3981.md` auflösen.
- **Befunde:** die erste Fassung (3d7d4ad62e) verlor 24 Aufrufe, die main baut: Fuß und Bohrungsrand, beide über die Platte hinaus. Mit
  dem zweiten Commit sind sie wieder da. Fuß und Bohrung in einem gemeinsamen Ask werden jetzt auch gebaut, vorher `TooLarge`.
- Die Messprogramme liegen in `3981-work`, als Beispiele von `scx-blend` zu bauen.

## Unterbrochener Vergleich zum Fix am Rohrende (gehört zu 3641 und 3984)

Löcher (Kugeln, Bohrung, Kegel, schräge Bohrung), deren Rand über die Plattenseite hinaus verrundet wird, mit und ohne den Fix. Bis zum
Abbruch 356 Aufrufe auf beiden Seiten, nur die drei Kugeln:

- 313 gebaut ohne, 338 mit Fix. Keiner verloren, kein Befund. Alle 25 neuen haben das Volumen derselben Form auf Ebenen.
- 11 schon gebaute Körper haben ein anderes Volumen, alle ohne Promotion und auf Netzen: vorher 1e-6 bis 4e-6 zu wenig abgetragen, jetzt
  der Sollwert (Fase 1 an der schrägen Kugel: 15.7327983 vorher, 15.7328212 jetzt und auf Ebenen).
- **Nicht verglichen:** Bohrung, Kegel, schräge Bohrung. Programm: `3981-work/probe_holes_past_a_side.rs`.

## Übrige PRs

620, 664, 2571, 2615, 2672, 3235, 3573, 3592, 3593 und 3594: von mir aus fertig und übergeben, nichts offen, seither nichts geändert.
Issue 2742: nur Notizen in `2742-work`, kein PR.

Fremde Fehler sind gemeldet (4101, 4102, 4103), neue sind nicht dazugekommen.
