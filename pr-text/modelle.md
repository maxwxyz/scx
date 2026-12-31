# Models used in this session

For the rule in `AGENTS.md` of 2026-12-31: which model did what, for each pull request this session worked on. Taken from the
session's own records of 2026-12-26 to 2026-12-31, which name the model of every reply. It covers this session only. Other sessions
may have worked on the same pull requests.

**No model is named here.** The setup of this session does not let it write a model's name or version into files, commit messages or
pull request texts, apart from the co-author line it is given. The names are in the session's chat.

## In short

- **Main model:** one and the same for every reply of the session. It wrote all code, all tests and all texts, and checked the review
  notes. No smaller model stood in for it at any time.
- **Subagents:** seven, none on the main model. All were smaller models: six on one ("small A"), one on another ("small B").
- **What they did:** read public web pages and report on them. They had no tool but the one that fetches a page, so none could read
  or change a file of the repository.
- **Code or tests by a smaller model:** none, so there is no place to name.
- **Reviews by a model:** none were started by this session.

## For each pull request

| PR | Work of the main model | Subagents |
|---|---|---|
| 683 | code and tests for review notes; the first version is not from this session | small A read the pull request with its review notes |
| 715 | code, tests, text | small A read issues 562 and 705, and pull requests 683 and 715 |
| 726 | code, tests, text | none of its own; built on what was read for 715 |
| 730 | code, tests, text | small A read issue 638 and pull request 661, for a remark on a sweep that crosses itself |
| 764 (issue 753) | code, tests, text | none |
| 3304 (issue 705, trees and copies) | code, tests, text | small A read the schema's rules for these solids |
| 3306 (issue 933) | code, tests, text | small A read issues 933 and 939 |
| 3392 (issue 705, turned planes) | code, tests, text | small A read the maintainer's answer on issue 705 |
| 3393 (issue 3335) | test, text | none |
| 3421 (issue 939) | code, tests, text | small A read issues 933 and 939; small B read the schema of the locally refined splines |
| 3435 (issue 931) | code, tests, text | none |
| 3205 (issue 2742) | code, tests, text | none |
| 3494 (issue 3475) | code, tests, text | none |
| 3420 | two review notes checked; the fixes are in 3494, nothing was committed here | none |

## Where a smaller model's reading went into the code

The code follows these pages, but the main model had them only through a subagent's report. It read the schema pages itself on
2026-12-31 and compared them with the code:

- **3421:** order and number of the attributes of the curve, the surface, their rational forms and the local function; the five kinds
  of refinement; a scale factor of at most one for surfaces alone; the bound on a function's knots. All agree. The text of 3421 says
  the schema was read from the public listing. It should add that a smaller model read it first.
- **3304:** what a `CSG_SHAPE_REPRESENTATION` may hold and copy, what an operand and a tree may be, `SOLID_REPLICA`,
  `BOXED_HALF_SPACE` and `BOX_DOMAIN`. All agree.

**Not read again:** the issues, pull requests and the maintainer's answer that small A reported on. Its reports were partly in its own
words. This matters most for 3392, whose conditions come from the answer on issue 705. They should be held against the original.

## A sentence for the texts

Put the names in where the brackets are.

- **764, 3393, 3435, 3205, 3494:** "[main model] wrote the code, the tests and this text. No subagents were used."
  For 3393 leave out "the code".
- **683, 715, 730, 3306, 3392:** "[main model] wrote the code, the tests and this text. A subagent on [small A] read public issue and
  pull request pages. It wrote no code and no tests." For 683 say "the fixes for the review notes" in place of "the code".
- **726:** the sentence of 715, as it builds on the same reading.
- **3304:** "[main model] wrote the code, the tests and this text. A subagent on [small A] read public schema pages. [main model] later
  compared them with the code itself. The subagent wrote no code and no tests."
- **3421:** "[main model] wrote the code, the tests and this text. Subagents on [small A] and [small B] read the issue and the public
  schema pages. [main model] later compared the schema pages with the code itself. The subagents wrote no code and no tests."
