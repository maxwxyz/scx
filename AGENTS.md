# Working in SCX

Start with the [project notes](docs/README.md). Follow the reading order there
for decisions, status and research. Use the [architecture](docs/01-architecture.md)
and [testing guide](docs/02-testing.md) for the crates you change.

## Sending a pull request for review

**Ready for review puts a PR in the review and landing queue.** A draft stays
out of the queue even when every CI check passes.

1. Keep work in progress in draft. For a design discussion, keep the prototype
   in draft and say which decision you want feedback on in the PR description.
2. When the change is tested and intended to land, record the checks you ran,
   any limitations and any prerequisite PRs. Choose **Ready for review** on
   GitHub or run `gh pr ready <number>`. If the author asked to keep it in
   draft, leave it there.
3. For a stack, mark the base ready first, then each completed dependent PR.
   They can all enter review together. The maintainers land the base first.
4. Confirm the handoff with `gh pr view <number> --json state,isDraft,url`.
   Expect `OPEN` and `isDraft: false` for a PR awaiting review.

Maintainers integrate your change with their current main on a landing branch
and run CI there. They gate the combined main before publishing it. You can
submit without waiting for GitHub's `main` to catch up. If an earlier change already landed, identify overlapping commits
and any regression tests worth retaining in the PR description.

See the [maintainer's explanation of the workflow](https://github.com/tangency-labs/scx/pull/234#issuecomment-7923399810).
