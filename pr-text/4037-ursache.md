# #4037: cause, and the correction

Optimized builds, `R` 1.5, `end` -0.8, exact proofs. The times are from `main` at 40e3be1075 (0.10.0), the work units and the steps from 6a39924916 (0.9.0). Both give the same answers.

## Where the time goes

| `r` | Time | Work units | Answer |
| --- | --- | --- | --- |
| 1.0 | 0.21 s | 17,544 | builds |
| 1.1 | 0.32 s | 24,606 | too large, 0.4519 builds |
| 1.25 | 8.01 s | 267,060 | the march stalls |
| 1.4 | 0.02 s | 15,066 | too large, 0.4519 builds |

About 262,000 of the 267,060 units are one march of 65,536 spans.

## Cause

The issue says that the edge's own march creeps. **That is wrong.** That march takes two spans and ends where the ball leaves the front.

The slow one is the piece that rolls on from there to the end of the block: `onto_ends` (`plan.rs:1308`) calls `to_end` (`trace/roll_on.rs:1914`), which marches the piece in `Tracer::march_on`. The ball's path turns back at `x = ((R - r) - r cos 30) / sin 30`. Near that place the rate at which the sections change grows without limit, and the certified step is `CONTRACTION / rate` (`trace.rs:15552`). The steps shrink with the 1.5th power of the way left, so the march never arrives. It ends at `MAX_SPANS` (`trace.rs:233`).

1.1 is fast because its rail leaves the round first. 1.4 is fast because there is no station past the seam at all.

The refusal names no size because `insert.rs` looks for one after a roll-on that is not built (`RollOn`), but not after a stalled march. That is a decision (PF3955, `docs/04-decisions.md`), and it stays.

## Is the size known there?

Not at the march. But the size that the neighbours name is cheap: the height of the front at the end less the margin of 0.01 (0.4519 and 0.1632). It is built once before it is named. The largest size that builds is another one, `(R - end sin 30) / (1 + cos 30)`, 1.0182 here. Neither the neighbours nor this refusal name it.

## Correction

1. A certified leg asks at 64 spans, and each time the number has doubled, whether the spans it has left can reach its limit. If not, it reads the path ahead at samples. The leg ends there only if that read comes to a place with no way on, before a rail has left its face.
2. A roll-on to the end that stalls is refused as `RollOn`, as where there is no station. The size is then found and built on the way the neighbours take.

A leg that only slows down and passes goes on as before.

## Other pull requests

- #3711 changes the same function at another place. The code merges without a conflict. The only conflict is in `docs/research/88-pin-port-inventory.md`, and `main` has the same one with #3711 already.
- #3984 has no code on its branch yet (f7af496b5d is an empty commit), so there is nothing to compare.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
