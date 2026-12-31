# A round too large beside a rounded slope takes 8 s to be refused, and the refusal names no size

Tested on `main` at 6a39924916 (release 0.9.0), optimized build, each size once. Lengths are in millimetres.

**Shape.** A block 20 deep, its front at `y = -10` and its top at `z = 0`, from `x = -20` to `x = end`. Its underside slopes up along the front at 30 degrees. The edge between the front and the underside is rounded `R`, so that this round would come to the top at `x = 0`. The block ends shortly before that. The top edge of the front is then rounded `r`.

| `R` | `end` | `r` | Time | Answer |
| --- | --- | --- | --- | --- |
| 1.5 | -0.8 | 1.0 | 0.21 s | builds |
| 1.5 | -0.8 | 1.1 | 0.33 s | too large, 0.4519 builds |
| 1.5 | -0.8 | 1.25 | **8.87 s** | the march stalls at t = 0.9547 |
| 1.5 | -0.8 | 1.4 | 0.02 s | too large, 0.4519 builds |
| 1.5 | -0.3 | 1.0 | 0.27 s | too large, 0.1632 builds |
| 1.5 | -0.3 | 1.1 | **8.23 s** | the march stalls at t = 0.9589 |
| 1.5 | -0.3 | 1.25 | **8.24 s** | the march stalls at t = 0.9305 |
| 1.5 | -0.3 | 1.4 | 0.02 s | too large, 0.1632 builds |
| 2.0 | -0.3 | 1.1 | 0.17 s | builds |
| 2.0 | -0.3 | 1.25 | 0.26 s | too large, 0.1632 builds |
| 2.0 | -0.3 | 1.4 | **8.25 s** | the march stalls at t = 0.9529 |

The whole message for `R` 1.5, `end` -0.8, `r` 1.25: `a chain of ask 0: along the edge the march stalls at t = 0.9546946218523963: its step has shrunk to 0.0000000000024017456896826048 and the leg takes too many spans`

**What happens.** The ball rolls onto the round along the slope, and its path turns away from the edge there: at `x = ((R - r) - r cos 30) / sin 30` it runs square to the edge. For `R` 1.5 and `r` 1.25 that is `x = -1.665`, before the end of the block. The edge's own march creeps toward that point and stops at `MAX_SPANS`, after 65,536 sections. The refusal is right, as the ball has no way on. But it names the stall, while the refusals just below and above it name a size that builds.

**Expected.** The same refusal in the time the neighbouring sizes take, with a size that builds. A test counts the work, not the time.

`trace.rs` ends such a march early for runs past an edge's end (row PF7460), and says that a leg of the trace itself is not read so.

**Neighbours.** #2630 has the same message on another shape, a closed crease, and expects the round to build there. #1700 and #2037 are about refusals that name no size for other reasons.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
