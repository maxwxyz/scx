Where the field path of `scx_ssi` reads a proved saddle square on its field made again about
the square (`Cell::about` in `general/zeros.rs`, rows PF2043 and PF2415) and that remade field
lies within its exact band everywhere (row PF2450): the band, `L (shift + delta)` with the
piece's gradient bound `L` and form shift and the larger of the piece net's and the remade
net's `delta` (`Bounds::exact_over` in `general/field.rs`), is how far the exact surfaces'
field may be from the computed one. Inside it the exact field may be zero anywhere in the
square, so the saddle, the graph and the crossings read from the remade field are the net's,
not the exact surfaces'. Where a common tangency of the two surfaces is proved with an
indefinite relative curvature and a reach that holds the square's box (`touch_end`: Krawczyk's test on the tangency
system, the relative second fundamental form's determinant proved negative over its box), two
branches cross there: nothing is owed, unless a tangent floor joins the answer, which reads
the node's arms otherwise. Elsewhere (a tangent floor ending at the node; a tangency the test
cannot isolate) the
answer keeps what the remade field gives, as the pin's march reads its node from samples
(`compute_singularity_point`), and is Sampled. Owed: the exact surfaces' branch count at such
a node.
