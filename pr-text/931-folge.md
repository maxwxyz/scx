<!-- Title: fix(step): count a placement's parameters before reading them, and tell a target of another file (#931) -->

Two follow-ups to #3435, both from its review. Based on its head, `567430c905fb064a0d904c6437828f8f207bebe9`.

## A placement's parameters are counted before they are read

`placement` in `scx-step/src/external/points.rs` went through all direction parameters of a target and compared their number afterwards. Every name of the root that leads to one placement asks this again and pays one unit for it. So `M` names of a placement with `N` parameters read `M * N` values, which the budget did not see, and between the names' stop checks lay `N` reads.

The number is compared first now. A placement that has too many or too few is refused without a look at any of them, and one that has its count costs at most two looks per name. Points and directions had this order already.

The check tells the binding's own counter what it looks at (`Seen::Checked`), so the test decides by reads and budget, not by time: 300 names of a placement with 10 000 directions read none of them and use the same budget as with one direction too many. Before, that one alone gave 600 reads.

## A target of another file under a shared key is refused

`Root::resolve_from` in `scx-p21/src/links.rs` took a target for its own if its key had the same address at the same place among the documents. Two resolvers made with the same key text, but another file under it, passed that check. The lookup then went on in the wrong file: for a target of the first file, `#1` gave the second file's instance.

The instance is compared too now, by its address in the exchange this root has under the key. It belongs to one exchange alone. A target of another resolver over the same exchange, under the same key at the same place, still resolves: it is the same document.

`Delivery` only asks for targets of its own root, so no binding of a file came out wrong through this. It concerns callers of `scx-p21`.

## Tests

- `external::points::tests::a_placement_of_many_parameters_is_refused_by_their_count`
- `links::a_target_of_another_file_under_a_shared_key_is_refused`

Both fail at the head of #3435 (for the first, with the counter added in the old order).

- `cargo xtask lint`
- `scx-p21`: unit tests and `links`, 95 passed, one ignored. `scx-step`: unit tests, `solids` and `write`, 1341 passed.

Follow-up to #3435, for #931.
