# Bericht zu #4037 (Entwurf 4052)

**Commit:** d1c4972ab4ad1a58651f693d99ed875efc4ed123, linear auf dem Kopf 40f5743897 (Merge von main 40e3be1075, darauf ein Commit). PR-Text: `4037.md`, Ursache: `4037-ursache.md`.

**Ergebnis.** Auf 0.10.0 bestand der Fehler unverändert. Release-Bau, vorher und nachher: 8,01 / 8,29 / 7,96 / 7,97 s werden 0,14 / 0,08 / 0,14 / 0,08 s. Alle vier Zeilen nennen jetzt dieselbe Größe wie ihre Nachbarn, und sie baut. Volumen und Zeiten der bauenden Größen sind gleich.

**Mein Issue-Text war in einem Punkt falsch:** Es kriecht nicht der Marsch der Kante selbst, sondern das Stück, das bis zum Blockende weiterrollt. Im PR-Text steht es richtig.

**Geänderte Erwartung, bitte ansehen:** `pt-13a20d764d5c5b14#0` war als namenloser Stall geführt und wird jetzt als zu groß abgelehnt, mit 0.19140522729780002. Die aufgezeichnete Referenz nennt 0.19140522729779996, und `Sample` antwortete schon vorher so. Die Zählzeile und der Test `a_stalled_march_lands_the_same_every_run_and_on_any_worker_count` sind angepasst.

**Grenze.** Genannt wird eine Größe, die baut, nicht die größte. Im Beispiel baut es bis 1.018, genannt wird 0.4519, wie bei den Nachbarn. Das Issue verlangt die Übereinstimmung mit den Nachbarn.

**3711 (cb12172a28):** im Code konfliktfrei, und zusammengemischt laufen die neuen Tests beider Änderungen. Die Doku 88 steht im Konflikt, denselben hat main mit 3711 schon ohne diese Änderung. **3984:** Der Zweig enthält erst den leeren Claim-Commit.

**Nebenfunde, beide auch auf reinem main 40e3be1075:**
- `issue-round-onto-wider-spline-round.md`: Eine Rundung, die auf eine Spline-Rundung mit etwas Überstand rollt, wird abgelehnt.
- `issue-form-twin-fillets-stale.md`: 37 Aufrufe des Zwillingslaufs landen schlechter als in der Zähldatei. Die CI führt ihn nur auf Wunsch aus.

**Nicht gelaufen:** rund 4.900 der 6.675 Integrationstests von scx-blend, weil sie hier etwa 5 Stunden brauchen. Das bleibt der CI.
