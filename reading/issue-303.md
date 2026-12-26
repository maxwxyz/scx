# scx issue 303 (open)

## Surface fillet between two sheets of different length should end at the shorter sheet's boundary

A case found in another kernel (solidcore, via a SolidCraft user report), offered as a test for scx. It has **not been run on scx**.

**Build (mm):**
1. Sheet A: the line (0, 0) to (20, 0) in the XY plane, extruded 30 along +Z as a surface.
2. Sheet B: the line (0, 0) to (12, 16), extruded 20 along +Z as a surface. The two sheets meet in a V along the Z axis, and A is 10 longer.
3. Surface fillet between the two sheets, radius 2, trimming both.

**Expected:** the round runs where both sheets exist (z = 0 to 20) and ends at the shorter sheet's boundary.

**Seen in solidcore 0.69.1 (also 0.68.0):** refused with "the blend failed (status 1001): corner_edges_not_computed". The same happens with "extend until they meet" and with no trimming. If B is also 30 long, or is first extended by 10 to match A, the fillet builds.

**Commands:**
```json
{"commands":[{"command":"sketch.create","params":{"plane":"XY","name":"SA"}},{"command":"sketch.line","params":{"points":[[0,0],[20,0]],"infer":false}},{"command":"sketch.finish","params":{}},{"command":"surface.extrude","params":{"sketch":"SA","curves":["l1"],"distance":30}},{"command":"sketch.create","params":{"plane":"XY","name":"SB"}},{"command":"sketch.line","params":{"points":[[0,0],[12,16]],"infer":false}},{"command":"sketch.finish","params":{}},{"command":"surface.extrude","params":{"sketch":"SB","curves":["l1"],"distance":20}},{"command":"surface.fillet","params":{"a":{"body":"Body1","point":[14,0,10]},"b":{"body":"Body2","point":[9,12,10]},"radius":2}},{"command":"model.faces","params":{"body":"Body1"}}]}
```

