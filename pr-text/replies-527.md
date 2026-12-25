# Replies for #527, findings at beaad5f9

Head: e4a8c6848be4372e74290d2e1cd2ed43d35627ce. Commits: dcbb004f, 11ae3baf, e4a8c684.

## 5054255131

Fixed in dcbb004f: the sense of every trimmed curve down to the basis is now combined with the edge's `same_sense`, so an edge on a `.F.` trimmed curve is the trimmed arc and not the other one. The test `an_edge_on_a_turned_trimmed_curve_is_the_trimmed_arc` covers nested trims, a replica and a surface curve.

## 5054255134

Fixed in 11ae3baf: a depth fault is no longer kept for the curve, so an inner curve that the set also lists by itself is made. What is followed again counts against `MAX_CURVES` again, and the test `a_curve_too_deep_in_one_is_made_by_itself` checks both.

## Checks at e4a8c684

- `scx-p21` and `scx-step`, whole: 1036 passed, 0 failed, 11 ignored.
- `scx-iges` and `scx-cadir`: 41 and 48 passed, 0 failed.
- Clippy for the workspace, format and `lint-static`: clean.
