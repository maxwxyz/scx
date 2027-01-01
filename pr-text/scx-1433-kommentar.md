I ran the first task on `main` at `9dea5b59fa` (0.11.0). Lengths in mm, volumes in mm³.

**As the task is written, it is right by now.** A cube with sides of 10 as a `CLOSED_SHELL` and a square sheet beside it in one `SHELL_BASED_SURFACE_MODEL` comes in as two bodies: a solid with 6 faces and a volume of 1000, and a sheet with 1 face. A `CLOSED_SHELL` alone becomes a solid too, and so does one `OPEN_SHELL` whose faces close. So `t1` needs only its test.

**What still fails is the same part written as several open shells.** Some systems write one `OPEN_SHELL` per face. All files hold the same cube and state an accuracy of 0.005:

| The cube written as | Default | `closing_gaps()` |
| --- | --- | --- |
| solid, or one shell (closed or open) | solid, 1000 | the same |
| 6 open shells that share their edges | refused: `about edge e0, the fins on faces f0 and f4 name different shells between them` | sheet, 6 faces, no open edge, **no volume** |
| 2 open shells that share edges | refused, same message | sheet, 6 faces, no open edge, **no volume** |
| 6 open shells, each with edges of its own | open sheet, 24 open edges, only findings about pairs of vertices | sheet, 6 faces, no open edge, **no volume** |
| solid, each face with edges of its own | refused, same kind of message | solid, 1000 |

Three larger parts give the same picture: 7 faces with 47547.61, 20 faces with 45198.33 and a housing with 83 faces and 127911.80.

**Where it comes from**

- `model_closure` (`crates/scx-step/src/assemble.rs:2947`) asks each shell alone whether it closes. Shells that close only together stay sheets. If they share edges, the check of the sides then refuses the body (`crates/scx-brep/src/check.rs:386`).
- With `closing_gaps()` the faces are sewn completely, but `close` (`crates/scx-step/src/build.rs:458`) asks the stitch for what the file calls the body. For a surface model that is `Want::Sheets` (`assemble.rs:3996`), so a skin without an open edge stays a sheet. `model_closure` leaves the decision to the sewing (line 2971), and the sewing isn't asked.

**A trial, not a proposal to merge.** With `close` asking for a solid, all the surface models above with exact vertices came out as solids with the right volume. A part with a face missing was still refused as open.

**For the caller.** A solid made of a surface model can be told from one the file states: `ImportedBody::kind` is what the file says, `Built::kind` what was built. What is missing is a hint for an open surface model whose open edges lie on each other. Today it gets one `VerticesWithinCoincidence` finding per pair of vertices, which doesn't say that the part would close.

<details><summary>cube-shell-per-face-own-edges.step</summary>

```
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('small test'),'2;1');
FILE_NAME('cube-shell-per-face-own-edges.step','',(''),(''),'','','');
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
#22=VERTEX_POINT('',#21);
#23=CARTESIAN_POINT('',(0.0,10.0,0.0));
#24=VERTEX_POINT('',#23);
#25=CARTESIAN_POINT('',(0.0,0.0,0.0));
#26=DIRECTION('',(0.0,1.0,0.0));
#27=VECTOR('',#26,1.);
#28=LINE('',#25,#27);
#29=EDGE_CURVE('',#22,#24,#28,.T.);
#30=CARTESIAN_POINT('',(10.0,10.0,0.0));
#31=VERTEX_POINT('',#30);
#32=CARTESIAN_POINT('',(0.0,10.0,0.0));
#33=DIRECTION('',(1.0,0.0,0.0));
#34=VECTOR('',#33,1.);
#35=LINE('',#32,#34);
#36=EDGE_CURVE('',#24,#31,#35,.T.);
#37=CARTESIAN_POINT('',(10.0,0.0,0.0));
#38=VERTEX_POINT('',#37);
#39=CARTESIAN_POINT('',(10.0,0.0,0.0));
#40=DIRECTION('',(0.0,1.0,0.0));
#41=VECTOR('',#40,1.);
#42=LINE('',#39,#41);
#43=EDGE_CURVE('',#38,#31,#42,.T.);
#44=CARTESIAN_POINT('',(0.0,0.0,0.0));
#45=DIRECTION('',(1.0,0.0,0.0));
#46=VECTOR('',#45,1.);
#47=LINE('',#44,#46);
#48=EDGE_CURVE('',#22,#38,#47,.T.);
#49=CARTESIAN_POINT('',(0.0,0.0,0.0));
#50=DIRECTION('',(0.0,0.0,-1.0));
#51=DIRECTION('',(0.0,1.0,0.0));
#52=AXIS2_PLACEMENT_3D('',#49,#50,#51);
#53=PLANE('',#52);
#54=ORIENTED_EDGE('',*,*,#29,.T.);
#55=ORIENTED_EDGE('',*,*,#36,.T.);
#56=ORIENTED_EDGE('',*,*,#43,.F.);
#57=ORIENTED_EDGE('',*,*,#48,.F.);
#58=EDGE_LOOP('',(#54,#55,#56,#57));
#59=FACE_OUTER_BOUND('',#58,.T.);
#60=ADVANCED_FACE('',(#59),#53,.T.);
#61=CARTESIAN_POINT('',(0.0,0.0,10.0));
#62=VERTEX_POINT('',#61);
#63=CARTESIAN_POINT('',(10.0,0.0,10.0));
#64=VERTEX_POINT('',#63);
#65=CARTESIAN_POINT('',(0.0,0.0,10.0));
#66=DIRECTION('',(1.0,0.0,0.0));
#67=VECTOR('',#66,1.);
#68=LINE('',#65,#67);
#69=EDGE_CURVE('',#62,#64,#68,.T.);
#70=CARTESIAN_POINT('',(10.0,10.0,10.0));
#71=VERTEX_POINT('',#70);
#72=CARTESIAN_POINT('',(10.0,0.0,10.0));
#73=DIRECTION('',(0.0,1.0,0.0));
#74=VECTOR('',#73,1.);
#75=LINE('',#72,#74);
#76=EDGE_CURVE('',#64,#71,#75,.T.);
#77=CARTESIAN_POINT('',(0.0,10.0,10.0));
#78=VERTEX_POINT('',#77);
#79=CARTESIAN_POINT('',(0.0,10.0,10.0));
#80=DIRECTION('',(1.0,0.0,0.0));
#81=VECTOR('',#80,1.);
#82=LINE('',#79,#81);
#83=EDGE_CURVE('',#78,#71,#82,.T.);
#84=CARTESIAN_POINT('',(0.0,0.0,10.0));
#85=DIRECTION('',(0.0,1.0,0.0));
#86=VECTOR('',#85,1.);
#87=LINE('',#84,#86);
#88=EDGE_CURVE('',#62,#78,#87,.T.);
#89=CARTESIAN_POINT('',(0.0,0.0,10.0));
#90=DIRECTION('',(0.0,0.0,1.0));
#91=DIRECTION('',(1.0,0.0,0.0));
#92=AXIS2_PLACEMENT_3D('',#89,#90,#91);
#93=PLANE('',#92);
#94=ORIENTED_EDGE('',*,*,#69,.T.);
#95=ORIENTED_EDGE('',*,*,#76,.T.);
#96=ORIENTED_EDGE('',*,*,#83,.F.);
#97=ORIENTED_EDGE('',*,*,#88,.F.);
#98=EDGE_LOOP('',(#94,#95,#96,#97));
#99=FACE_OUTER_BOUND('',#98,.T.);
#100=ADVANCED_FACE('',(#99),#93,.T.);
#101=CARTESIAN_POINT('',(0.0,0.0,0.0));
#102=VERTEX_POINT('',#101);
#103=CARTESIAN_POINT('',(10.0,0.0,0.0));
#104=VERTEX_POINT('',#103);
#105=CARTESIAN_POINT('',(0.0,0.0,0.0));
#106=DIRECTION('',(1.0,0.0,0.0));
#107=VECTOR('',#106,1.);
#108=LINE('',#105,#107);
#109=EDGE_CURVE('',#102,#104,#108,.T.);
#110=CARTESIAN_POINT('',(10.0,0.0,10.0));
#111=VERTEX_POINT('',#110);
#112=CARTESIAN_POINT('',(10.0,0.0,0.0));
#113=DIRECTION('',(0.0,0.0,1.0));
#114=VECTOR('',#113,1.);
#115=LINE('',#112,#114);
#116=EDGE_CURVE('',#104,#111,#115,.T.);
#117=CARTESIAN_POINT('',(0.0,0.0,10.0));
#118=VERTEX_POINT('',#117);
#119=CARTESIAN_POINT('',(0.0,0.0,10.0));
#120=DIRECTION('',(1.0,0.0,0.0));
#121=VECTOR('',#120,1.);
#122=LINE('',#119,#121);
#123=EDGE_CURVE('',#118,#111,#122,.T.);
#124=CARTESIAN_POINT('',(0.0,0.0,0.0));
#125=DIRECTION('',(0.0,0.0,1.0));
#126=VECTOR('',#125,1.);
#127=LINE('',#124,#126);
#128=EDGE_CURVE('',#102,#118,#127,.T.);
#129=CARTESIAN_POINT('',(0.0,0.0,0.0));
#130=DIRECTION('',(0.0,-1.0,0.0));
#131=DIRECTION('',(1.0,0.0,0.0));
#132=AXIS2_PLACEMENT_3D('',#129,#130,#131);
#133=PLANE('',#132);
#134=ORIENTED_EDGE('',*,*,#109,.T.);
#135=ORIENTED_EDGE('',*,*,#116,.T.);
#136=ORIENTED_EDGE('',*,*,#123,.F.);
#137=ORIENTED_EDGE('',*,*,#128,.F.);
#138=EDGE_LOOP('',(#134,#135,#136,#137));
#139=FACE_OUTER_BOUND('',#138,.T.);
#140=ADVANCED_FACE('',(#139),#133,.T.);
#141=CARTESIAN_POINT('',(0.0,10.0,0.0));
#142=VERTEX_POINT('',#141);
#143=CARTESIAN_POINT('',(0.0,10.0,10.0));
#144=VERTEX_POINT('',#143);
#145=CARTESIAN_POINT('',(0.0,10.0,0.0));
#146=DIRECTION('',(0.0,0.0,1.0));
#147=VECTOR('',#146,1.);
#148=LINE('',#145,#147);
#149=EDGE_CURVE('',#142,#144,#148,.T.);
#150=CARTESIAN_POINT('',(10.0,10.0,10.0));
#151=VERTEX_POINT('',#150);
#152=CARTESIAN_POINT('',(0.0,10.0,10.0));
#153=DIRECTION('',(1.0,0.0,0.0));
#154=VECTOR('',#153,1.);
#155=LINE('',#152,#154);
#156=EDGE_CURVE('',#144,#151,#155,.T.);
#157=CARTESIAN_POINT('',(10.0,10.0,0.0));
#158=VERTEX_POINT('',#157);
#159=CARTESIAN_POINT('',(10.0,10.0,0.0));
#160=DIRECTION('',(0.0,0.0,1.0));
#161=VECTOR('',#160,1.);
#162=LINE('',#159,#161);
#163=EDGE_CURVE('',#158,#151,#162,.T.);
#164=CARTESIAN_POINT('',(0.0,10.0,0.0));
#165=DIRECTION('',(1.0,0.0,0.0));
#166=VECTOR('',#165,1.);
#167=LINE('',#164,#166);
#168=EDGE_CURVE('',#142,#158,#167,.T.);
#169=CARTESIAN_POINT('',(0.0,10.0,0.0));
#170=DIRECTION('',(0.0,1.0,0.0));
#171=DIRECTION('',(0.0,0.0,1.0));
#172=AXIS2_PLACEMENT_3D('',#169,#170,#171);
#173=PLANE('',#172);
#174=ORIENTED_EDGE('',*,*,#149,.T.);
#175=ORIENTED_EDGE('',*,*,#156,.T.);
#176=ORIENTED_EDGE('',*,*,#163,.F.);
#177=ORIENTED_EDGE('',*,*,#168,.F.);
#178=EDGE_LOOP('',(#174,#175,#176,#177));
#179=FACE_OUTER_BOUND('',#178,.T.);
#180=ADVANCED_FACE('',(#179),#173,.T.);
#181=CARTESIAN_POINT('',(0.0,0.0,0.0));
#182=VERTEX_POINT('',#181);
#183=CARTESIAN_POINT('',(0.0,0.0,10.0));
#184=VERTEX_POINT('',#183);
#185=CARTESIAN_POINT('',(0.0,0.0,0.0));
#186=DIRECTION('',(0.0,0.0,1.0));
#187=VECTOR('',#186,1.);
#188=LINE('',#185,#187);
#189=EDGE_CURVE('',#182,#184,#188,.T.);
#190=CARTESIAN_POINT('',(0.0,10.0,10.0));
#191=VERTEX_POINT('',#190);
#192=CARTESIAN_POINT('',(0.0,0.0,10.0));
#193=DIRECTION('',(0.0,1.0,0.0));
#194=VECTOR('',#193,1.);
#195=LINE('',#192,#194);
#196=EDGE_CURVE('',#184,#191,#195,.T.);
#197=CARTESIAN_POINT('',(0.0,10.0,0.0));
#198=VERTEX_POINT('',#197);
#199=CARTESIAN_POINT('',(0.0,10.0,0.0));
#200=DIRECTION('',(0.0,0.0,1.0));
#201=VECTOR('',#200,1.);
#202=LINE('',#199,#201);
#203=EDGE_CURVE('',#198,#191,#202,.T.);
#204=CARTESIAN_POINT('',(0.0,0.0,0.0));
#205=DIRECTION('',(0.0,1.0,0.0));
#206=VECTOR('',#205,1.);
#207=LINE('',#204,#206);
#208=EDGE_CURVE('',#182,#198,#207,.T.);
#209=CARTESIAN_POINT('',(0.0,0.0,0.0));
#210=DIRECTION('',(-1.0,0.0,0.0));
#211=DIRECTION('',(0.0,0.0,1.0));
#212=AXIS2_PLACEMENT_3D('',#209,#210,#211);
#213=PLANE('',#212);
#214=ORIENTED_EDGE('',*,*,#189,.T.);
#215=ORIENTED_EDGE('',*,*,#196,.T.);
#216=ORIENTED_EDGE('',*,*,#203,.F.);
#217=ORIENTED_EDGE('',*,*,#208,.F.);
#218=EDGE_LOOP('',(#214,#215,#216,#217));
#219=FACE_OUTER_BOUND('',#218,.T.);
#220=ADVANCED_FACE('',(#219),#213,.T.);
#221=CARTESIAN_POINT('',(10.0,0.0,0.0));
#222=VERTEX_POINT('',#221);
#223=CARTESIAN_POINT('',(10.0,10.0,0.0));
#224=VERTEX_POINT('',#223);
#225=CARTESIAN_POINT('',(10.0,0.0,0.0));
#226=DIRECTION('',(0.0,1.0,0.0));
#227=VECTOR('',#226,1.);
#228=LINE('',#225,#227);
#229=EDGE_CURVE('',#222,#224,#228,.T.);
#230=CARTESIAN_POINT('',(10.0,10.0,10.0));
#231=VERTEX_POINT('',#230);
#232=CARTESIAN_POINT('',(10.0,10.0,0.0));
#233=DIRECTION('',(0.0,0.0,1.0));
#234=VECTOR('',#233,1.);
#235=LINE('',#232,#234);
#236=EDGE_CURVE('',#224,#231,#235,.T.);
#237=CARTESIAN_POINT('',(10.0,0.0,10.0));
#238=VERTEX_POINT('',#237);
#239=CARTESIAN_POINT('',(10.0,0.0,10.0));
#240=DIRECTION('',(0.0,1.0,0.0));
#241=VECTOR('',#240,1.);
#242=LINE('',#239,#241);
#243=EDGE_CURVE('',#238,#231,#242,.T.);
#244=CARTESIAN_POINT('',(10.0,0.0,0.0));
#245=DIRECTION('',(0.0,0.0,1.0));
#246=VECTOR('',#245,1.);
#247=LINE('',#244,#246);
#248=EDGE_CURVE('',#222,#238,#247,.T.);
#249=CARTESIAN_POINT('',(10.0,0.0,0.0));
#250=DIRECTION('',(1.0,0.0,0.0));
#251=DIRECTION('',(0.0,1.0,0.0));
#252=AXIS2_PLACEMENT_3D('',#249,#250,#251);
#253=PLANE('',#252);
#254=ORIENTED_EDGE('',*,*,#229,.T.);
#255=ORIENTED_EDGE('',*,*,#236,.T.);
#256=ORIENTED_EDGE('',*,*,#243,.F.);
#257=ORIENTED_EDGE('',*,*,#248,.F.);
#258=EDGE_LOOP('',(#254,#255,#256,#257));
#259=FACE_OUTER_BOUND('',#258,.T.);
#260=ADVANCED_FACE('',(#259),#253,.T.);
#261=OPEN_SHELL('',(#60));
#262=OPEN_SHELL('',(#100));
#263=OPEN_SHELL('',(#140));
#264=OPEN_SHELL('',(#180));
#265=OPEN_SHELL('',(#220));
#266=OPEN_SHELL('',(#260));
#267=SHELL_BASED_SURFACE_MODEL('',(#261,#262,#263,#264,#265,#266));
#268=MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#267),#13);
#269=SHAPE_DEFINITION_REPRESENTATION(#8,#268);
ENDSEC;
END-ISO-10303-21;
```

</details>

🤖 Generated with [Claude Code](https://claude.com/claude-code)
