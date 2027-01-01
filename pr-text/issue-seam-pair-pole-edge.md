# STEP import with `closing_gaps()` refuses a ball face: the pole's edge "has no curve yet"

Lengths in mm, volumes in mm³. Seen on `main` at `9dea5b59fa` (0.11.0).

**What you do:** read the STEP file below with `ReadOptions::closing_gaps()`. It holds half a ball with radius 10 on a flat disc. Each face has edges and vertices of its own, as some systems write them, and the stated accuracy is 0.005. The rim is two arcs, from (10, 0, 0) to (0, 10, 0) and back. On the ball face these two vertices are a little off: (10, -0.0005, 0) and (-0.0005, 10, 0), so the first arc is longer at both ends.

**What comes out:** the body is refused with `closing gaps: f1: the pcurve writer refused the rerouted face`.

**What should come out:** a solid with 2 faces and a volume of 2/3 · π · 10³ = 2094.395.

| Vertices of the ball face's rim | Result |
| --- | --- |
| exact | solid, 2 faces, 2094.40 |
| first arc longer at both ends, by 0.0001, 0.0005 or 0.002 | refused |
| first arc shorter at both ends, by 0.0005 | solid, 2 faces, 2094.40 |
| only one of the two moved by 0.0005, either way | solid, 2 faces, 2094.40 |

**In a surface model** with one open shell per face nobody is told: the body comes in as an open sheet, as without `closing_gaps()`. `closing` (`crates/scx-step/src/build.rs:401`) drops the reason why the sewing failed. A larger part with 7 faces, one of them a ball face, does the same when its vertices are moved at random by up to 0.0005, 0.001 or 0.002.

**Cause:** `seam_pair` (`crates/scx-brep/src/pcurve.rs:4327`) straightens the ball's seam. It also moves the uses beside the seam and lists them as changed. At the top of the ball that neighbour is the edge of no length at the pole. `write_pcurves_projecting` then wants to certify every use in the list against its edge's curve. The pole's edge has none, so the writer returns `PcurveWriteError::Pending` (line 1105), which says "has no curve yet".

**A trial, not a proposal to merge:** I let `write_pcurves_projecting` pass over a use whose edge has no length. Then the three refused files came in as solids with 2 faces and 2094.40, and the larger part with 0.0005 was sewn without a gap. No other tests were run with it.

**Done when**

- The file below comes in as a solid with 2 faces and 2094.395, also for 0.0001 and 0.002, and with the seam in several places.
- A surface model whose sewing fails says why and names the face.

<details><summary>half-ball-rim-moved.step</summary>

```
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('small test'),'2;1');
FILE_NAME('half-ball-rim-moved.step','',(''),(''),'','','');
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
#25=PLANE('',#24);
#26=CARTESIAN_POINT('',(10.0,-0.0,0.0));
#27=VERTEX_POINT('',#26);
#28=CARTESIAN_POINT('',(-0.0,10.0,0.0));
#29=VERTEX_POINT('',#28);
#30=CARTESIAN_POINT('',(0.0,0.0,0.0));
#31=DIRECTION('',(0.0,0.0,1.0));
#32=DIRECTION('',(1.0,0.0,0.0));
#33=AXIS2_PLACEMENT_3D('',#30,#31,#32);
#34=CIRCLE('',#33,10.);
#35=EDGE_CURVE('',#27,#29,#34,.T.);
#36=CARTESIAN_POINT('',(0.0,0.0,0.0));
#37=DIRECTION('',(0.0,0.0,1.0));
#38=DIRECTION('',(1.0,0.0,0.0));
#39=AXIS2_PLACEMENT_3D('',#36,#37,#38);
#40=CIRCLE('',#39,10.);
#41=EDGE_CURVE('',#29,#27,#40,.T.);
#42=ORIENTED_EDGE('',*,*,#41,.F.);
#43=ORIENTED_EDGE('',*,*,#35,.F.);
#44=EDGE_LOOP('',(#42,#43));
#45=FACE_OUTER_BOUND('',#44,.T.);
#46=ADVANCED_FACE('',(#45),#25,.F.);
#47=CARTESIAN_POINT('',(10.0,-0.0005,0.0));
#48=VERTEX_POINT('',#47);
#49=CARTESIAN_POINT('',(-0.0005,10.0,0.0));
#50=VERTEX_POINT('',#49);
#51=CARTESIAN_POINT('',(0.0,0.0,0.0));
#52=DIRECTION('',(0.0,0.0,1.0));
#53=DIRECTION('',(1.0,0.0,0.0));
#54=AXIS2_PLACEMENT_3D('',#51,#52,#53);
#55=CIRCLE('',#54,10.);
#56=EDGE_CURVE('',#48,#50,#55,.T.);
#57=CARTESIAN_POINT('',(0.0,0.0,0.0));
#58=DIRECTION('',(0.0,0.0,1.0));
#59=DIRECTION('',(1.0,0.0,0.0));
#60=AXIS2_PLACEMENT_3D('',#57,#58,#59);
#61=CIRCLE('',#60,10.);
#62=EDGE_CURVE('',#50,#48,#61,.T.);
#63=CARTESIAN_POINT('',(0.0,0.0,10.0));
#64=VERTEX_POINT('',#63);
#65=CARTESIAN_POINT('',(0.0,0.0,0.0));
#66=DIRECTION('',(0.0,-1.0,0.0));
#67=DIRECTION('',(1.0,0.0,0.0));
#68=AXIS2_PLACEMENT_3D('',#65,#66,#67);
#69=CIRCLE('',#68,10.);
#70=EDGE_CURVE('',#48,#64,#69,.T.);
#71=CARTESIAN_POINT('',(0.0,0.0,0.0));
#72=DIRECTION('',(0.0,0.0,1.0));
#73=DIRECTION('',(1.0,0.0,0.0));
#74=AXIS2_PLACEMENT_3D('',#71,#72,#73);
#75=SPHERICAL_SURFACE('',#74,10.);
#76=ORIENTED_EDGE('',*,*,#56,.T.);
#77=ORIENTED_EDGE('',*,*,#62,.T.);
#78=ORIENTED_EDGE('',*,*,#70,.T.);
#79=ORIENTED_EDGE('',*,*,#70,.F.);
#80=EDGE_LOOP('',(#76,#77,#78,#79));
#81=FACE_OUTER_BOUND('',#80,.T.);
#82=ADVANCED_FACE('',(#81),#75,.T.);
#83=CLOSED_SHELL('',(#46,#82));
#84=MANIFOLD_SOLID_BREP('',#83);
#85=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#84),#13);
#86=SHAPE_DEFINITION_REPRESENTATION(#8,#85);
ENDSEC;
END-ISO-10303-21;
```

</details>

🤖 Generated with [Claude Code](https://claude.com/claude-code)
