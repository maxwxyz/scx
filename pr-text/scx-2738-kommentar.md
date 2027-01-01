Here are small public files for the third cause in this issue, "two edges meet across a pole, but the vertex is too far from the pole". They also show a close neighbour of it that is easier to hit: **the vertex is well within the accuracy the file states, and the body is still refused.**

Measured on `main` at `9dea5b59fa` (0.11.0), default read options. Lengths in mm, volumes in mm³.

**The shape.** Half a ball with radius 10 on a flat disc. Volume by hand: 2/3 · π · 10³ = 2094.395. The file states an accuracy of 0.005. The seam is a quarter circle from the rim to the top of the ball. Only the top vertex is moved, the curves and surfaces are exact.

| Ball face | Top vertex moved by | Result |
| --- | --- | --- |
| one face | 0 | solid, 2 faces, 2094.40 |
| one face | -0.0005 in x (past the pole) | solid, 2 faces, 2094.40 |
| one face | **+0.0005 in x (short of the pole)** | refused: `#52 needs step_waits_seamless, not built yet` |
| one face | **+0.004 in x** | refused, same message |
| one face | +0.006 in x | solid, 2 faces, 2094.40, the seam replaced (`SlitDropped`) |
| two faces | -0.0005 in x | solid, 3 faces, 2094.40 |
| two faces | **+0.0005 in x, or +0.0005 in y** | refused: `forward use of edge e5 ends 0.00070710678 mm from vertex v2, more than 0.00052 mm` |
| two faces | +0.0045 in x and y (0.0064 away) | refused with the message of this issue: `use 2 meets the use before across a pole, but the vertex there is too far from the pole for a collapsed edge to turn along the pole's line` |

On a plate with such a dome the refusal starts where the offset passes the resolution: 0.000004 builds, 0.00001 to 0.0049 is refused, 0.0051 builds again.

**Real shapes.** A plate with a dome (7 faces, 28515.52) is refused at +0.0001, +0.0005, +0.001 and +0.004 in x, and builds at -0.002 in x and +0.002 in y. A cast housing with 83 faces (127911.80) whose vertices are all moved at random by up to 0.0005, 0.001, 0.002 or 0.004 is refused in 8 of 12 files. `closing_gaps()` changes none of this.

**Where it comes from.** The seam's end is the vertex's foot on the circle.

- If the vertex lies past the pole, the circle runs over the pole by a hair. `split_at_poles` (`crates/scx-step/src/assemble/seam.rs:718`, the case at line 790) ends the edge at the pole, and all is well.
- If the vertex lies short of the pole, the circle stops before it. No case handles that. `at_poles` still counts the vertex as being at the pole, because it is within the accuracy, so no other seam is made. In uv the loop then winds once round the ball without reaching the pole's line: `PcurveWriteError::Winds` (`crates/scx-brep/src/pcurve.rs:1875`), which `crates/scx-step/src/assemble.rs:2557` reports as `Waits::Seamless`.
- With two faces, one meridian reaches the pole and the other stops short. Both end at one vertex, and the check of the ends refuses it.

**A trial, not a proposal to merge.** I gave `split_at_poles` the mirrored case: an end within the accuracy of a pole, but short of it, is moved along its curve onto the pole. Then all half balls in the table, the four plates and the eight housings came out as closed solids with the right face counts. Two faces with the top moved by 0.006 in x, more than the stated accuracy, are still refused. No other tests were run with it.

Files: `half-ball-xp0.0005.step` is below, the others differ only in the top vertex or in the second meridian.

<details><summary>half-ball-xp0.0005.step</summary>

```
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('small test'),'2;1');
FILE_NAME('half-ball-xp0.0005.step','',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1=APPLICATION_CONTEXT('automotive design');
#2=APPLICATION_PROTOCOL_DEFINITION('','automotive_design',2000,#1);
#3=PRODUCT_CONTEXT('',#1,'mechanical');
#4=PRODUCT('part','part','',(#3));
#5=PRODUCT_DEFINITION_FORMATION('','',#4);
#6=PRODUCT_DEFINITION_CONTEXT('part definition',#1,'design');
#7=PRODUCT_DEFINITION('design','',#5,#6);
#8=PRODUCT_DEFINITION_SHAPE('','',#7);
#9=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));
#10=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));
#11=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());
#12=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.005),#9,'distance_accuracy_value','');
#13=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#12))GLOBAL_UNIT_ASSIGNED_CONTEXT((#9,#10,#11))REPRESENTATION_CONTEXT('',''));
#21=CARTESIAN_POINT('',(0.0,0.0,0.0));
#22=DIRECTION('',(0.0,0.0,1.0));
#23=DIRECTION('',(1.0,0.0,0.0));
#24=AXIS2_PLACEMENT_3D('',#21,#22,#23);
#25=CIRCLE('',#24,10.);
#26=CARTESIAN_POINT('',(10.0,0.0,0.0));
#27=VERTEX_POINT('',#26);
#28=CARTESIAN_POINT('',(0.0005,0.0,10.0));
#29=VERTEX_POINT('',#28);
#30=CARTESIAN_POINT('',(0.0,0.0,0.0));
#31=DIRECTION('',(0.0,0.0,1.0));
#32=DIRECTION('',(1.0,0.0,0.0));
#33=AXIS2_PLACEMENT_3D('',#30,#31,#32);
#34=SPHERICAL_SURFACE('',#33,10.);
#35=CARTESIAN_POINT('',(0.0,0.0,0.0));
#36=DIRECTION('',(0.0,0.0,1.0));
#37=DIRECTION('',(1.0,0.0,0.0));
#38=AXIS2_PLACEMENT_3D('',#35,#36,#37);
#39=PLANE('',#38);
#40=CARTESIAN_POINT('',(0.0,0.0,0.0));
#41=DIRECTION('',(0.0,-1.0,0.0));
#42=DIRECTION('',(1.0,0.0,0.0));
#43=AXIS2_PLACEMENT_3D('',#40,#41,#42);
#44=CIRCLE('',#43,10.);
#45=EDGE_CURVE('',#27,#29,#44,.T.);
#46=EDGE_CURVE('',#27,#27,#25,.T.);
#47=ORIENTED_EDGE('',*,*,#46,.T.);
#48=ORIENTED_EDGE('',*,*,#45,.T.);
#49=ORIENTED_EDGE('',*,*,#45,.F.);
#50=EDGE_LOOP('',(#47,#48,#49));
#51=FACE_OUTER_BOUND('',#50,.T.);
#52=ADVANCED_FACE('',(#51),#34,.T.);
#53=ORIENTED_EDGE('',*,*,#46,.F.);
#54=EDGE_LOOP('',(#53));
#55=FACE_OUTER_BOUND('',#54,.T.);
#56=ADVANCED_FACE('',(#55),#39,.F.);
#57=CLOSED_SHELL('',(#52,#56));
#58=MANIFOLD_SOLID_BREP('',#57);
#59=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#58),#13);
#60=SHAPE_DEFINITION_REPRESENTATION(#8,#59);
ENDSEC;
END-ISO-10303-21;
```

</details>

<details><summary>half-ball-2faces-xyp0.006.step</summary>

```
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('small test'),'2;1');
FILE_NAME('half-ball-2faces-xyp0.006.step','',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1=APPLICATION_CONTEXT('automotive design');
#2=APPLICATION_PROTOCOL_DEFINITION('','automotive_design',2000,#1);
#3=PRODUCT_CONTEXT('',#1,'mechanical');
#4=PRODUCT('part','part','',(#3));
#5=PRODUCT_DEFINITION_FORMATION('','',#4);
#6=PRODUCT_DEFINITION_CONTEXT('part definition',#1,'design');
#7=PRODUCT_DEFINITION('design','',#5,#6);
#8=PRODUCT_DEFINITION_SHAPE('','',#7);
#9=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));
#10=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));
#11=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());
#12=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.005),#9,'distance_accuracy_value','');
#13=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#12))GLOBAL_UNIT_ASSIGNED_CONTEXT((#9,#10,#11))REPRESENTATION_CONTEXT('',''));
#21=CARTESIAN_POINT('',(0.0,0.0,0.0));
#22=DIRECTION('',(0.0,0.0,1.0));
#23=DIRECTION('',(1.0,0.0,0.0));
#24=AXIS2_PLACEMENT_3D('',#21,#22,#23);
#25=CIRCLE('',#24,10.);
#26=CARTESIAN_POINT('',(10.0,0.0,0.0));
#27=VERTEX_POINT('',#26);
#28=CARTESIAN_POINT('',(0.0045,0.0045,10.0));
#29=VERTEX_POINT('',#28);
#30=CARTESIAN_POINT('',(0.0,0.0,0.0));
#31=DIRECTION('',(0.0,0.0,1.0));
#32=DIRECTION('',(1.0,0.0,0.0));
#33=AXIS2_PLACEMENT_3D('',#30,#31,#32);
#34=SPHERICAL_SURFACE('',#33,10.);
#35=CARTESIAN_POINT('',(0.0,0.0,0.0));
#36=DIRECTION('',(0.0,0.0,1.0));
#37=DIRECTION('',(1.0,0.0,0.0));
#38=AXIS2_PLACEMENT_3D('',#35,#36,#37);
#39=PLANE('',#38);
#40=CARTESIAN_POINT('',(0.0,0.0,0.0));
#41=DIRECTION('',(0.0,-1.0,0.0));
#42=DIRECTION('',(1.0,0.0,0.0));
#43=AXIS2_PLACEMENT_3D('',#40,#41,#42);
#44=CIRCLE('',#43,10.);
#45=EDGE_CURVE('',#27,#29,#44,.T.);
#46=CARTESIAN_POINT('',(0.0,10.0,0.0));
#47=VERTEX_POINT('',#46);
#48=EDGE_CURVE('',#27,#47,#25,.T.);
#49=EDGE_CURVE('',#47,#27,#25,.T.);
#50=CARTESIAN_POINT('',(0.0,0.0,0.0));
#51=DIRECTION('',(1.0,0.0,0.0));
#52=DIRECTION('',(0.0,1.0,0.0));
#53=AXIS2_PLACEMENT_3D('',#50,#51,#52);
#54=CIRCLE('',#53,10.);
#55=EDGE_CURVE('',#47,#29,#54,.T.);
#56=ORIENTED_EDGE('',*,*,#48,.T.);
#57=ORIENTED_EDGE('',*,*,#55,.T.);
#58=ORIENTED_EDGE('',*,*,#45,.F.);
#59=EDGE_LOOP('',(#56,#57,#58));
#60=FACE_OUTER_BOUND('',#59,.T.);
#61=ADVANCED_FACE('',(#60),#34,.T.);
#62=ORIENTED_EDGE('',*,*,#49,.T.);
#63=ORIENTED_EDGE('',*,*,#45,.T.);
#64=ORIENTED_EDGE('',*,*,#55,.F.);
#65=EDGE_LOOP('',(#62,#63,#64));
#66=FACE_OUTER_BOUND('',#65,.T.);
#67=ADVANCED_FACE('',(#66),#34,.T.);
#68=ORIENTED_EDGE('',*,*,#49,.F.);
#69=ORIENTED_EDGE('',*,*,#48,.F.);
#70=EDGE_LOOP('',(#68,#69));
#71=FACE_OUTER_BOUND('',#70,.T.);
#72=ADVANCED_FACE('',(#71),#39,.F.);
#73=CLOSED_SHELL('',(#61,#67,#72));
#74=MANIFOLD_SOLID_BREP('',#73);
#75=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#74),#13);
#76=SHAPE_DEFINITION_REPRESENTATION(#8,#75);
ENDSEC;
END-ISO-10303-21;
```

</details>

🤖 Generated with [Claude Code](https://claude.com/claude-code)
