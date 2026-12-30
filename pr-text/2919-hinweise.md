# The two hints on PR 2919, `crates/scx-offset/src/boss_foot.rs`

- **Line 400, faces of the refusal in id order: right, fixed.** A foot's rounds came before its corners, and one round could be told twice; `no_place` now tells each face once in id order (`a_foot_with_no_place_is_told_in_id_order`, which fails on 22a6f30583).
- **Line 422, the work of `gate()` missing in the report: right, fixed.** On the issue's boss the report held 1213 of the 3495 units that putting the foot back took; `put_back` now adds the check's work as the offset by winding number does (`a_foot_put_back_is_paid_for_with_its_check`, which fails on 22a6f30583).

Commit: `1e28b2493391f2d4855301a0654a200addc3b758`, directly on 22a6f30583. Checked: both tests fail there, the 20 tests of the foot, clippy and `cargo xtask lint`.
