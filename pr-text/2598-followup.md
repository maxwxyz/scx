Finding on #2598 (8f11dd5525), point 1, `grid.rs` `on_line`: real. A wrong body passes the full check. #1477 brings it in; the 0.3.0 release does not have it.

A wall is left out when its four sides lie on the hinge line. Only the sides are read, so a wall that bulges between them is left out too.

**Form A, three sections** at 0, 45 and 90 degrees about the x axis, 10 mm high, their hinge sides over x = 0 to 20, 1 to 20 and 2 to 20. In the middle section that side is a cubic with both inner control points 3 mm past the axis, at one and two thirds of its width.

- 8f11dd5525: 1474.670512 mm3, 5 faces, full check clean. That is the volume with a straight side. The middle section has 232.75 mm2, the body has 190 mm2 in its plane.
- Without the new path: refused as `Folded`.

**Form B, four sections** at 0, 30, 60 and 90 degrees, over x = 0 to 20, 1 to 19.5, 2 to 19 and 3 to 18.5, 10 mm high, both inner hinge sides 3 mm past the axis the same way.

- 8f11dd5525: 1403.279554 mm3, 5 faces, full check clean.
- Computed apart from the kernel over all four walls (divergence theorem, Gauss quadrature, the loft's spacing): 1378.239959 mm3, and 1403.279554 without the hinge wall. So exactly that wall's 25.039595 mm3 is missing.
- Without the new path: 1378.239959 mm3, 6 faces, and the full check finds faults.

Neither form has a right volume: the bulged wall runs from the hinge past the axis and back, so the body would be inside out or without thickness there. The right answer is a refusal as `Folded`.
