# Plan: rest of #649

Base: `main` at 54e2907924 with the two commits of #3155 (0cfe0e925f) on top. Nothing is pushed to that branch.

Disc R 15, H 5, bore R 5 with its axis 9.9 off the disc's. The wall between them is 0.1 thick at its thinnest, so two cuts
of 0.5 on the upper rims cross and come back to the flat. One commit a part.

**A. The two upper rims with rims below.** `rims_meet` and `returning_rims` count every round of the call. A round on the
lower flat therefore ends the test before the pair is looked at. The pair is to be told flat by flat: the rounds on one flat
are a pair and at most one hole clear of it, and the rounds of the other flat are clear of them in depth. A disc too low for
both depths is refused with the size that fits. Rounds and equal chamfers, every position of `RIM_SEAMS`, `Prove` and
`Sample`.

**B. Three chamfers in one call.** `bands_before` lets a pair past its contact only where nothing else is asked
(`chords.len() == 2`, `RimPair::asked`). A second hole r 2 at -8 is clear of the pair. All six orders of the picks.

**D. A seam right beside a crossing.** `arched_top_taken.rs` accepts one `SsiRefused` there. Find why the intersection is not
decided, and decide it. Then the test takes no undecided place.

**C. A third round that meets the bore's.** The answer depends on the seams today. One answer at every seam. Last, since it
builds on A.

## Volumes

Worked out again without the kernel (at each depth, the area inside the smaller disc and outside the larger bores; lens areas
and one integral over the depth). They agree with the issue in every digit given there.

| Rims | rounds 0.5 | chamfers 0.5 |
| --- | --- | --- |
| both above, the disc's below | 3130.120364306 | 3115.250645883 |
| both above, the bore's below | 3133.418232552 | 3122.853571506 |
| all four | 3128.581518865 | 3111.795836789 |
| three above, second hole r 2 at -8 | | 3062.160696097 |
