# Notes on three review comments (follow-up to the landed head)

- `rail_turns.rs`, `clear`: right. The difference of two sections was taken with the weights of the first only, and a section laid in has mixed weights. It is now taken over the product of both weights, and a test has two sections whose control points say the opposite of their curves.
- `rail_turns.rs`, `straight_on`: right. Two sections were refused as crossing by control points that stand out past their curves. They are now refused only where the curves themselves, halved to shorter pieces, go back; a test has such a bow.
- `space.rs`, the filter of the held sections: right. The indices already count the sections given, and were read as rows once more after sections were laid in, so a held section behind a corner was dropped or named as another. The second step is gone; a test holds a section before and behind a corner.
