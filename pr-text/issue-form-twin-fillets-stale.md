# The form-twin pass of the fillets does not match its count file on `main`

Tested on `main` at 40e3be1075 (0.10.0), the test profile, on a machine with 4 cores.

`t_fillets::form_twin_fillets` fails. It reruns every fillet call on the spline copy of its body, and compares the answers with `form_twin_fillets_count.txt`. CI runs it only on branches with `form-twin` in their name, so a change that makes an answer worse is not seen there. The count file was last changed on 2026-12-28.

37 calls differ from the file:

| Now | Calls |
| --- | --- |
| refused, recorded as `held` | 20 |
| refused, recorded as a body that differs (7) or is undecided (2) | 9 |
| undecided or invalid, recorded as `held` | 3 |
| stopped at the limit of 300 s, recorded as `held` | 2 |
| no line, as the call on the plain body does not build | 3 |

The two that are stopped may pass on a faster machine.

To see them:

```bash
SCX_FORM_TWIN_KEYS=32020-chamfer-ball-pocket-ends-meet-at-side-x-plus#4 cargo test -p scx-difftest --test diff form_twin_fillets
```

<details><summary>All 37</summary>

```text
32020-chamfer-ball-pocket-ends-meet-at-side-x-plus#4: differs volume 10388.13243149693 vs 10463.858401643209 (differ 7.573e1, band 6.518e-2) faces 8->9 edges 21->24 -> refuses geom_past_side_edge fits 3.2174055
32020-chamfer-ball-pocket-ends-meet-at-side-y-minus#4: differs volume 68733.5350271409 vs 69323.13265601877 (differ 5.896e2, band 2.415e-1) -> refuses geom_past_side_edge fits 6.4349111
32020-chamfer-ball-pocket-ends-meet-at-side-y-plus#4: differs volume 10422.7523325716 vs 10478.957507656838 (differ 5.621e1, band 6.524e-2) edges 21->22 -> refuses geom_past_side_edge fits 3.2174055
32020-chamfer-ball-pocket-ends-meet-beside-seam#4: differs volume 10388.13243149693 vs 10463.858401643189 (differ 7.573e1, band 6.518e-2) edges 21->22 -> refuses geom_past_side_edge fits 3.2174055
32426-round-rib-near-block-rim#0: held -> refuses BL16: blend_unrolled Concave
38749-chamfer-round-a-slanted-hole-rim#6: held -> refuses geom_past_side_edge fits 0.3949000
bt/17991-fillet-neck-underside-round-then-head-bottom-round-r8#8: refuses blend_crease -> no line: the base run does not build: blend_too_large
chamfer-slot-back-wall-across-a-rounded-groove-0-4#25: differs area 2609.262918108311 vs 2609.2430805857884 (differ 1.984e-2, band 1.144e-2) -> refuses geom_joint_past_rail
pt/pt-1510f1766c15e496#0: held -> invalid 1 undecided, first SsiRefused
pt/pt-1e2d8e1feaace6ae#0: held -> stopped after 300 s (wall limit)
pt/pt-30766d488d4148e4#0: held -> refuses geom_past_side_edge fits 1.4900000
pt/pt-31897917449c8f18#0: held -> refuses BL16: blend_unrolled TracedWall
pt/pt-3af10bc29d5fecdf#0: held -> refuses geom_past_side_edge fits 0.9900000
pt/pt-4637a29d1934c95a#0: held -> refuses blend_too_large
pt/pt-573cba3139902167#0: invalid 1 undecided, first SsiRefused -> refuses blend_end_face_stops
pt/pt-7250ec28dbb27d98#0: held -> refuses BL16: blend_unrolled TracedWall
pt/pt-877f051f11dac03a#0: held faces 6->7 edges 14->16 -> refuses blend_finish
pt/pt-8b48a432e594b060#0: held -> refuses geom_run_out
pt/pt-8d7d8d4e98d8552b#0: held -> refuses PF7628: blend_crossing_passes
pt/pt-91859d2837ab35f8#0: held -> refuses blend_crease
pt/pt-9b4caa5fb0e24b50#0: held -> invalid 1 undecided, first SsiRefused
pt/pt-9f5de007e06e2541#0: held -> refuses geom_past_side_edge fits 1.4900000
pt/pt-a07a0ddc624c7b7e#0: held -> stopped after 300 s (wall limit)
pt/pt-b54071a15ab651ab#0: held -> no line: the base run does not build: trace_chord_crosses (at t = 0 along the edge the chamfer's flat is not clear of one of its own faces before it reaches its far side: read at samples, it cross
pt/pt-b64f1088c62516f3#0: held -> refuses BL7n: geom_rib_needs_general
pt/pt-b6dbe384fadc2b72#0: held -> refuses geom_run_out
pt/pt-b77293b139cc8232#0: differs volume 10861.040033279698 vs 10853.74981815069 (differ 7.290e0, band 7.173e-2) faces 21->31 edges 48->76 -> refuses trace_rail
pt/pt-bb740b7d2ccb6979#0: held faces 6->7 edges 14->16 -> refuses blend_finish
pt/pt-bff6e1ecb2035e58#0: differs volume 10844.661657511107 vs 10836.65693818592 (differ 8.005e0, band 7.151e-2) faces 21->31 edges 48->76 -> refuses UnequalSizes
pt/pt-c8f98506ad72dd3d#0: invalid 2 undecided, first SsiRefused -> refuses trace_stalled
pt/pt-cd7e3bdbf56db433#0: held -> refuses blend_crease
pt/pt-d09793dc91925ffa#0: held -> refuses BL7n: geom_rib_trace
pt/pt-dc456489be4d7775#0: held faces 6->7 edges 14->16 -> refuses blend_finish
pt/pt-e9fb9f2b200ce2e3#0: held -> refuses BL16: blend_unrolled NotPlane
pt/pt-ecd5a13b40bcc7b0#0: held -> refuses blend_crease
pt/pt-f83c36b60ad650e8#0: held (base not Full-clean) -> invalid 2 findings, first CurveShape
t7073-chamfer-holds-its-setback-along-a-cut-across-an-s-wall#1: held (base not Full-clean) -> no line: the base run does not build: geom_run_out
```

</details>

**Expected.** Each of these is either a step back that should be found and corrected, or a new answer that is right and goes into the count file. I have not looked for the changes that caused them.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
