# Stand bei der Pause, 31.12.2026

Es läuft nichts mehr. Alle Commits liegen auf `claude/vibrant-cerf-d00g0k`.

## Offen

1. **4114 (#4102), Nachtest auf `c5e229b050`:** nicht gelaufen. Der Bau war begonnen und ist abgebrochen, es gibt kein Ergebnis. Meine Läufe gelten für `e29c587a3a`. Mit dem Merge kam in `keep_features.rs` viel von `main` dazu (1288 Zeilen neu, 57 weg), ohne Konflikt. Deshalb zählt hier die CI, besonders `bar_ends_under_boss`, `boss_over_rim_blend` und die Lib-Tests von scx-blend.

2. **Folge zu 931, `f3f73c0340`:** 3435 ist gelandet, der Commit passt aber nicht mehr ohne Konflikte auf `main` (`points.rs`, `points/tests.rs`, `links.rs` der Tests).
   - Der zweite Punkt, das fremde Ziel mit gleichem Schlüssel, ist auf `main` schon anders gelöst (`5ad85fe106`, `Found::resolve`). Dieser Teil entfällt.
   - Der erste Punkt fehlt auf `main` noch: `placement` in `crates/scx-step/src/external/points.rs` liest alle Richtungsparameter, bevor es ihre Anzahl prüft. Nur diesen Teil mit seinem Test neu aufsetzen und `931-folge.md` darauf kürzen.

3. **Nebenfund zu 4102**, senkrechte Kante unter einem Zapfen: Text in `issue-upright-edge-under-boss.md`, das Issue legt die Projektzentrale an. Gebaut ist nichts.

## Zum Weitermachen

Zuerst die CI von 4114 lesen, dann Punkt 2.
