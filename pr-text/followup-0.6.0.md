# Notes of the bot reviews, checked against scx 0.6.0

Checked against the code of the release commit `623d5272bd`. "Open" means that the note still applied there. Each fix is one commit on that tree.

| PR | Note | Place | On 0.6.0 | Fix |
|---|---|---|---|---|
| #2620 | 5093305953 | `scx-boolean/src/analytics.rs` | Open | `a03fa29550`, text in `2620-060.md` |
| #2620 | 5093305961 | `scx-local/src/error.rs`, `motion.rs` | Open in the message, the doc comment was corrected in part | `a03fa29550`, text in `2620-060.md` |
| #2620 | 5093305971 | `scx-offset/src/direct/pull.rs`, `draft.rs` | Solved in `on_planes`, open in `closed` and in `between_nets` | `a03fa29550`, text in `2620-060.md` |
| #2628 | 5094258586 | `scx-offset/src/bosses.rs` | Open | `c82ff307e3`, text in `2628-060.md` |
| #2628 | 5094258590, 5094258593 | `scx-offset/src/bosses.rs` | Solved, the split is on one budget and its report says all of it | none |
| #2596 | 5092624244 | `scx-blend/src/rim_after_rim.rs` | Solved, `names_none` refuses the ask by its place | none |
| #2596 | 5092624247, 5092624254 | `scx-blend/src/rim_after_rim.rs` | Solved, the cut by the plane and the check of the room are on the budget and in the report | none |
| #2593 | 5092944659 | `scx-prismatic/src/hole.rs` | Open, a hole is refused | `d85a01b64b`, text in `2593-060.md` |
| #2593 | 5092944653 | `scx-bodyq/src/crease.rs` | Open | `d85a01b64b`, text in `2593-060.md` |
| #2593 | 5092944664 | `scx-prismatic/src/opening.rs` | Solved, the other face at an edge is read off a list | none |
| #2593 | 5092944669 | `scx-prismatic/tests/sc_b25_hole.rs` | Open | `d85a01b64b`, text in `2593-060.md` |
| #2629 | 5094566044 | `scx-blend/src/insert/seam_exit.rs` | Solved, `last_exit` keeps what is owed over all pieces of the seam and returns it with the exit, and `way_of` reads the seam again from its foot where no exit is found | none |

Not changed: #2596 and #2629, whose notes are all solved in the release.
