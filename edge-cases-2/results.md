# Results at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

What `cargo run --release` prints, unchanged but for the headings. "right" in the volume column: within 1e-8 of the expected value.

## cone-cut

| stump, kept | volume | seams of 24 without a mesh at chord [0.05, 0.02, 0.01, 0.005, 0.002, 0.001] |
|---|---|---|
| R5 to R1, 8 high, under z = 4 + 0.5 x | 199.502627 | [0, 0, 14, 10, 12, 14] seam 60°, chord 0.001: Defect(Refinement { face: FaceIndex(0) }), check clean |
| R5 to R1, 8 high, over z = 4 + 0.5 x | 60.202365 | [0, 0, 0, 0, 23, 24] seam 0°, chord 0.001: Defect(Refinement { face: FaceIndex(3) }), check clean |
| R5 to R2, 8 high, under z = 3 + 0.5 x | 177.619996 | [0, 0, 0, 0, 0, 0]  |
| R5 to R2, 8 high, over z = 3 + 0.5 x | 149.105640 | [0, 0, 8, 8, 10, 10] seam 30°, chord 0.01: Defect(Refinement { face: FaceIndex(3) }), check clean |
| R5 to R2, 8 high, under z = 4 + 0.5 x | 222.733085 | [0, 0, 0, 0, 0, 0]  |
| R5 to R2, 8 high, over z = 4 + 0.5 x | 103.992551 | [0, 0, 0, 6, 6, 8] seam 60°, chord 0.005: Defect(Refinement { face: FaceIndex(3) }), check clean |
| R10 to R5, 20 high, under z = 8 + 0.5 x | 1992.864173 | [0, 0, 0, 0, 2, 6] seam 15°, chord 0.001: Defect(Refinement { face: FaceIndex(0) }), check clean |
| R10 to R5, 20 high, over z = 8 + 0.5 x | 1672.327256 | [0, 0, 0, 0, 0, 24] seam 0°, chord 0.001: Defect(Refinement { face: FaceIndex(3) }), check clean |
| R10 to R7, 20 high, under z = 8 + 0.5 x | 2183.318817 | [0, 0, 0, 0, 0, 0]  |
| R10 to R7, 20 high, over z = 8 + 0.5 x | 2403.406457 | [0, 0, 0, 0, 12, 4] seam 30°, chord 0.001: Defect(Refinement { face: FaceIndex(3) }), check clean |
| R5 to R4, 8 high, under z = 4 + 0.5 x | 279.295507 | [0, 0, 0, 0, 0, 0]  |
| R5 to R4, 8 high, over z = 4 + 0.5 x | 231.736898 | [0, 0, 0, 0, 0, 0]  |
| R5 to R5, 8 high, under z = 4 + 0.5 x | 314.159265 | [0, 0, 0, 0, 0, 0]  |
| R5 to R5, 8 high, over z = 4 + 0.5 x | 314.159265 | [0, 0, 0, 0, 0, 0]  |

planes z = c + k x, c 2 to 6, k 0.1, 0.25, 0.5, 0.75, 1, twelve seams, both parts

| stump | bodies | without a mesh at chord 0.05, 0.01, 0.002 |
|---|---|---|
| R5 to R0.5, 8 high | 600 | [0, 42, 185] |
| R5 to R1, 8 high | 600 | [0, 50, 169] |
| R5 to R2, 8 high | 600 | [0, 6, 103] |
| R5 to R3, 8 high | 600 | [0, 2, 22] |
| R5 to R4, 8 high | 600 | [0, 0, 0] |
| R5 to R5, 8 high | 600 | [0, 0, 0] |

## small-loop

| handles, size, the loop's height and width | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| (11, 10), (-1, 10), times 1: 0.9783 x 0.20851 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.2, 10), (-0.2, 10), times 1: 0.2184 x 0.01971 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.1, 10), (-0.1, 10), times 1: 0.1108 x 0.00702 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.05, 10), (-0.05, 10), times 1: 0.0558 x 0.00249 | a refusal | 149.250000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.02, 10), (-0.02, 10), times 1: 0.0224 x 0.00063 | a refusal | 149.700000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.01, 10), (-0.01, 10), times 1: 0.0112 x 0.00022 | a refusal | 149.850000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.001, 10), (-0.001, 10), times 1: 0.0011 x 0.00001 | a refusal | 149.985000000 | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 208 triangles |
| (11, 10), (-1, 10), times 0.1: 0.0978 x 0.02085 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.5, 10), (-0.5, 10), times 0.1: 0.0523 x 0.00762 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.2, 10), (-0.2, 10), times 0.1: 0.0218 x 0.00197 | a refusal | 1.470000000 | finds 2: LoopsCross { face: FaceId(0), a: EdgeId(0), b: EdgeId(0), witness: Point3 { x: 0.5, y: 0.7281553399947369, z: 5.0 }, depth: Bracket { lower: 0.0016143... | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.1, 10), (-0.1, 10), times 0.1: 0.0111 x 0.00070 | a refusal | 1.485000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.05, 10), (-0.05, 10), times 0.1: 0.0056 x 0.00025 | a refusal | 1.492500000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.1, 10), (-0.1, 10), times 10: 1.1084 x 0.07019 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.05, 10), (-0.05, 10), times 10: 0.5583 x 0.02491 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.02, 10), (-0.02, 10), times 10: 0.2243 x 0.00632 | a refusal | 14970.000000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.01, 10), (-0.01, 10), times 10: 0.1123 x 0.00223 | a refusal | 14985.000000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.005, 10), (-0.005, 10), times 10: 0.0562 x 0.00079 | a refusal | 14992.500000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.05, 10), (-0.05, 10), times 100: 5.5831 x 0.24907 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.01, 10), (-0.01, 10), times 100: 1.1233 x 0.02234 | a refusal | refused: Touching { a: SegmentRef { in_loop: Outer, segment: 1 }, b: SegmentRef { in_loop: Outer, segment: 1 } } | | | |
| (10.005, 10), (-0.005, 10), times 100: 0.5621 x 0.00790 | a refusal | 1499250.000000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |
| (10.001, 10), (-0.001, 10), times 100: 0.1125 x 0.00071 | a refusal | 1499850.000000000 | finds 6: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | Defect(Crossing { face: FaceIndex(0) }) |

## tight-curve

| shape, its smallest radius of curvature | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| ellipse 100 x 1.2, 5 high: 0.01440 | 1884.955592154 | right | clean | kept | 1052 triangles |
| ellipse 100 x 1.05, 5 high: 0.01103 | 1649.336143135 | right | clean | kept | 1052 triangles |
| ellipse 100 x 0.95, 5 high: 0.00903 | 1492.256510455 | right | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 1052 triangles |
| ellipse 100 x 0.5, 5 high: 0.00250 | 785.398163397 | right | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 1052 triangles |
| ellipse 100 x 0.1, 5 high: 0.00010 | 157.079632679 | right | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 1052 triangles |
| ellipse 10 x 0.11, 5 high: 0.00121 | 17.278759595 | right | clean | kept | 380 triangles |
| ellipse 10 x 0.09, 5 high: 0.00081 | 14.137166941 | right | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 380 triangles |
| ellipse 1000 x 11, 5 high: 0.12100 | 172787.595947439 | right | clean | kept | 3108 triangles |
| ellipse 1000 x 9, 5 high: 0.08100 | 141371.669411541 | right | finds 4: CurveShape { edge: EdgeId(0), test: Radius, at: 0.0 } | kept | 3108 triangles |
| rod R5, 10 high, elliptical dome 0.06 high: 0.00072 | 788.539756051 | right | clean | kept | 5958 triangles |
| rod R5, 10 high, elliptical dome 0.04 high: 0.00032 | 787.492558500 | right | finds 1: CurveShape { edge: EdgeId(3), test: Radius, at: 0.0 } | kept | 5958 triangles |
| rod R50, 10 high, elliptical dome 0.6 high: 0.00720 | 81681.408993335 | right | clean | kept | 50580 triangles |
| rod R50, 10 high, elliptical dome 0.4 high: 0.00320 | 80634.211442138 | right | finds 1: CurveShape { edge: EdgeId(3), test: Radius, at: 0.0 } | kept | 50580 triangles |
| rod R50, 10 high, elliptical dome 0.1 high: 0.00020 | 79063.415115343 | right | finds 1: CurveShape { edge: EdgeId(3), test: Radius, at: 0.0 } | kept | 50788 triangles |

## steep-top

| the top falls by, asked as | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| 30°, `move_faces` (turn) | 711.324865405 | right | clean | kept | 12 triangles |
| 30°, `draft_faces` | 711.324865405 | right | clean | kept | 12 triangles |
| 44.99°, `move_faces` (turn) | 500.174502471 | right | clean | kept | 12 triangles |
| 44.99°, `draft_faces` | 500.174502471 | right | clean | kept | 12 triangles |
| 45°, `move_faces` (turn) | 500.000000000 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| 45°, `draft_faces` | 500.000000000 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| 45.01°, `move_faces` (turn) | 499.825497529 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| 45.01°, `draft_faces` | 499.825497529 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| 60°, `move_faces` (turn) | 288.675134595 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| 60°, `draft_faces` | 288.675134595 | refused: Refused(Replace(GapDoesNotClose { faces: [FaceId(1), FaceId(4)], cause: EdgeVanishes { edge: EdgeId(4) } })) | | | |
| lowered by 4.99, `move_faces` | 251.000000000 | right | clean | kept | 12 triangles |
| lowered by 4.99, `offset_faces` | 251.000000000 | right | clean | kept | 12 triangles |
| lowered by 5, `move_faces` | 250.000000000 | right | clean | kept | 8 triangles |
| lowered by 5, `offset_faces` | 250.000000000 | right | clean | kept | 8 triangles |
| lowered by 6, `move_faces` | 160.000000000 | right | clean | kept | 8 triangles |
| lowered by 6, `offset_faces` | 160.000000000 | right | clean | kept | 8 triangles |

## long-screw

| turns, rise a turn | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| 3, 1.5 | 103.672557568 | right | clean | kept | 2244 triangles |
| 15, 1.5 | 518.362787842 | right | clean | kept | 11580 triangles |
| 15.9, 1.5 | 549.464555113 | right | clean | kept | 12276 triangles |
| 16, 1.5 | 552.920307032 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 12356 triangles |
| 16.1, 1.5 | 556.376058951 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 12428 triangles |
| 20, 1.5 | 691.150383790 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 15436 triangles |
| 40, 1.5 | 1382.300767580 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 30852 triangles |
| 3, 2 | 103.672557568 | right | clean | kept | 2388 triangles |
| 15, 2 | 518.362787842 | right | clean | kept | 11868 triangles |
| 15.9, 2 | 549.464555113 | right | clean | kept | 12572 triangles |
| 16, 2 | 552.920307032 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 12652 triangles |
| 16.1, 2 | 556.376058951 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 12732 triangles |
| 20, 2 | 691.150383790 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 15820 triangles |
| 40, 2 | 1382.300767580 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 31620 triangles |
| 3, 5 | 103.672557568 | right | clean | kept | 2284 triangles |
| 15, 5 | 518.362787842 | right | clean | kept | 11372 triangles |
| 15.9, 5 | 549.464555113 | right | clean | kept | 12060 triangles |
| 16, 5 | 552.920307032 | right | clean | kept | 12132 triangles |
| 16.1, 5 | 556.376058951 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 12220 triangles |
| 20, 5 | 691.150383790 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 15172 triangles |
| 40, 5 | 1382.300767580 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(1)) })) | 30332 triangles |
| bar R6 less a square groove, 15, 2 | 3326.946620152 | right | clean | kept | 12240 triangles |
| bar R6 less a square groove, 20, 2 | 4285.132379496 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(65)) })) | 16210 triangles |
| bar R6 less a square groove, 40, 2 | 8117.875416876 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(125)) })) | 32122 triangles |
| bar R6 less a V groove with a flat root, 15, 2 | 3492.403833241 | right | clean | kept | 12166 triangles |
| bar R6 less a V groove with a flat root, 20, 2 | 4505.741996949 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(48)) })) | 16114 triangles |
| bar R6 less a V groove with a flat root, 40, 2 | 8559.094651780 | right | clean | Mass(Unsupported(NoBox { at: Face(FaceId(88)) })) | 31916 triangles |
| bar R6 less a V groove with a sharp root, 15, 2 | 3560.471674068 | right | clean | kept | 12856 triangles |
| bar R6 less a V groove with a sharp root, 20, 2 | 4596.499118052 | right | clean | kept | 17036 triangles |
| bar R6 less a V groove with a sharp root, 40, 2 | 8740.608893988 | right | clean | kept | 33784 triangles |

## run-out

| groove | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| both ends in the bar, 3 turns | 1253.495468782 | right | clean | kept | 8242 triangles |
| 2.5 turns, over the last half 1.2 outward: it leaves the bar | 1280.635338651 | right | undecided 11: SsiRefused { a: FaceId(0), b: FaceId(8), cause: Procedural { operand: 1 } } | kept | 10164 triangles |
| 2.5 turns, over the last half 1 outward: it ends at its wall | 1279.151808787 | right | undecided 11: SsiRefused { a: FaceId(0), b: FaceId(8), cause: Procedural { operand: 1 } } | kept | 10446 triangles |
| 2.5 turns, over the last half 0.9 outward: it stays in it | 1278.266926856 | right | undecided 10: SsiRefused { a: FaceId(0), b: FaceId(8), cause: Procedural { operand: 1 } } | kept | 10412 triangles |
| through both ends, the bar's seam at 0° | 1149.822911214 | right | undecided 2: SsiRefused { a: FaceId(2), b: FaceId(22), cause: Procedural { operand: 1 } } | kept | 14278 triangles |
| through both ends, the bar's seam at 37° | 1149.822911214 | right | clean | kept | 14274 triangles |

## high-dome

| rod R5, 10 high, spherical dome | expected | volume | full check | contract | mesh |
|---|---|---|---|---|---|
| 5 high | 1047.197551197 | right | clean | kept | 6284 triangles |
| 20 high | 5759.586531581 | right | clean | kept | 21818 triangles |
| 40 high | 35866.516128483 | right | clean | kept | 42450 triangles |
| 45 high | 50265.482457437 | right | finds 1: SurfaceFlaw { face: FaceId(3), flaw: Folds, basis: Sampled { owed: SurfaceHealth } } | kept | 50260 triangles |
| 50 high | 68198.740521678 | right | finds 1: SurfaceFlaw { face: FaceId(3), flaw: Folds, basis: Sampled { owed: SurfaceHealth } } | kept | 54248 triangles |
| 100 high | 528311.164578684 | right | finds 1: SurfaceFlaw { face: FaceId(3), flaw: Folds, basis: Sampled { owed: SurfaceHealth } } | kept | 112128 triangles |
