# New public names for #1433 (first task, and open shells that close only together)

Nothing public is renamed or removed. No signature changes.

## `scx-stitch`

**`Want::EachClosed`** (`Want` is `#[non_exhaustive]`)

> As `Want::Closed`, and each set of sheets that closes on its own is made a solid also where another sheet is left open and no solid is among them: several pieces read as one body, some of which close. A set that closes within one that stays open is a solid all the same, and the open one stays a sheet round it: an open sheet bounds nothing, so the solid is no hollow of it. The other way round, a sheet that stays open within a set that closes would lie in its material, and the stitch is refused (`StitchUnsupported::Nesting`).

Why: `Want::Closed` makes a solid only if everything closes. A cube in six open shells with a real sheet beside it in the same model would lose its volume.

## `scx-step`

Three variants of `Note` (`#[non_exhaustive]`, each `Copy` as the others):

**`Note::ShellsStayOpen { shell: u64, shells: usize, edges: usize }`**

> Open shells of a surface model were taken together, as they share edges or had their gaps closed (`ReadOptions::closing_gaps`), and have `edges` open edges still: they stay a surface and hold no material. Given too for one shell whose gaps were closed in part. A caller who expects a solid finds what is missing at the open edges (`scx_stitch::open_edges` of `Built::body`). Where they only lie on each other, `ReadOptions::closing_gaps` joins them; where it was asked for, a face is missing, or is farther off than the accuracy the file states. Where the budget ended the search for an edge's partner, `StitchReport::left` in `Built::stitch` has that edge, with the share it had.

`shell` is the first of the shells, `shells` how many they are, `edges` how many edges are open.

**`Note::OpenEdgesMeet { edge: u64, with: u64 }`**

> Two open edges of a surface model lie on each other within the file's accuracy, and the file writes them as two. The faces were not joined there, as the file doesn't say that they meet, and the body stays a surface. To join them, read the file with `ReadOptions::closing_gaps`: faces of several shells that close then are a solid. Names the first two found, and there may be more. Not given where the search for them ran out of budget, nor where one edge lies on several.

`edge` and `with` are the two `EDGE_CURVE`s.

**`Note::ClosedNotSolid { body: u64, face: Option<u64> Faces of a surface model close once their gaps are closed, and bound no solid: they enclose no volume, cross each other or hold another sheet, or one set of them lies in another and doesn't face as its hollow would. The body is the sheet of all its faces, joined. Its area and its faces can be used, its volume can't: a caller who needs a solid has to take out or turn the faces round `face` in the program that wrote the file. Where faces close as the file writes them and are a solid, they stay one, and the body is what it is without its gaps closed.

> Faces of a surface model close once their gaps are closed, and bound no solid: they enclose no volume, cross each other or hold another sheet, or one set of them lies in another and doesn't face as its hollow would. The body is the sheet of all its faces, joined.

`face` is a face where that was found, `None` where none is named.

## Behaviour without a new name

- Open shells of one `SHELL_BASED_SURFACE_MODEL` that share `EDGE_CURVE`s are read as one shell, also without `closing_gaps()`. On `main` such a body is refused.
- `ClosedModels::Surfaces` also holds for a model of several `OPEN_SHELL`s. A model of one `OPEN_SHELL` is read as before.
