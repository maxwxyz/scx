# `nist_ctc_01_is_a_drawing_and_a_curve` fails on main where the NIST files are there

Seen on main at 54e2907924 (30 December 2026), and the same at 059fb7f6dc. We did not run the commits between them.

**To reproduce**

```
cargo xtask corpus fetch nist-pmi
SCX_CORPUS_CACHE=<the cache> cargo test -p scx-step --test nets nist_ctc_01
```

**Expected** by the test, `crates/scx-step/tests/nets.rs:736`:

```
["drawn annotations, saved views", "curves"]
```

**Actual**

```
["drawn annotations, saved views"]
```

**Why CI is green.** Without `SCX_CORPUS_CACHE`, or without the file in it, the test says that it reads nothing and
passes. No workflow sets the variable.

**Since when.** 059fb7f6dc, "construction geometry and free curves that are read are anchors of the nets", is the first
commit that has this result. The test came with ff50907736. That commit and the last before 059fb7f6dc do not build
`scx-step` (E0204 and E0507 on `nets::Anchor`), so the test cannot be run on them, and there is no commit on main where
we have seen it pass.

**The test is wrong, not the code.** The second net was the curve set beside the solid (`#634`, which holds one point). An import reads that set as
free curves (#527), and since 059fb7f6dc a set that is read is an anchor and in no net, so that nothing is kept twice.
That commit changed the tests of its own that had a curve as an unused record to a surface. This one was left, as it
does not run in CI.

**Suggested fix.** Expect the one net, and check that `#634` is an anchor, by the code `Anchor::Curves`, so that the test
still covers it. The two counts below, 23 `DRAUGHTING_CALLOUT` and one `CAMERA_MODEL_D3`, are of the first net and stay.

We have only looked at this test. Others under `crates/scx-step/tests` skip themselves in the same way without the files,
so a job that fetches them would find the next one.
