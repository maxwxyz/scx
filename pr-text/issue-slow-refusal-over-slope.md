# A round too large beside a rounded slope takes 8 s to be refused, and the refusal names no size

Seen on 4754f1ac73, which is #3156 with `main` 0.8.0 merged in. Not checked on `main` alone. #3416 does not change it.

**Shape.** A block 20 deep, its front at `y = -10` and its top at `z = 0`, from `x = -20` to `x = end`. Its underside slopes up along the front at 30 degrees. The edge between the front and the underside is rounded `R`, so that this round would come to the top at `x = 0`. The block ends shortly before that. The top edge of the front is then rounded `r`.

| `R` | `end` | `r` | Time | Answer |
| --- | --- | --- | --- | --- |
| 1.5 | -0.8 | 1.0 | 0.2 s | builds |
| 1.5 | -0.8 | 1.1 | 0.3 s | too large, 0.4519 builds |
| 1.5 | -0.8 | 1.25 | 8.1 s | the march stalls at t = 0.9547 |
| 1.5 | -0.8 | 1.4 | 0.02 s | too large, 0.4519 builds |
| 1.5 | -0.3 | 1.1 | 8.2 s | the march stalls at t = 0.9589 |
| 1.5 | -0.3 | 1.25 | 8.1 s | the march stalls at t = 0.9305 |
| 2.0 | -0.3 | 1.4 | 8.1 s | the march stalls at t = 0.9529 |

**What happens.** The ball rolls onto the round along the slope, and its path turns away from the edge there: at `x = ((R - r) - r cos 30) / sin 30` it runs square to the edge. For `R` 1.5 and `r` 1.25 that is `x = -1.665`, before the end of the block. The edge's own march creeps toward that point and stops at `MAX_SPANS`, after 65,536 sections. The refusal is right, as the ball has no way on. It names the stall, not the size that fits, as the sizes on either side of it do.

**Expected.** The same refusal in the time the neighbouring sizes take, with a size that builds.

`trace.rs` ends such a march early for runs past an edge's end (row PF7460), and says that a leg of the trace itself is not read so.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
