# New public names for #1433 (first task, and open shells that close only together)

Nothing public is renamed or removed. No signature changes.

## `scx-stitch`

**`Want::EachClosed`** (`Want` is `#[non_exhaustive]`)

> As `Want::Closed`, and each set of sheets that closes on its own is made a solid also where another sheet is left open and no solid is among them: several pieces read as one body, some of which close.

Why: `Want::Closed` makes a solid only if everything closes. A cube in six open shells with a real sheet beside it in the same model would lose its volume.

## `scx-step`

Three variants of `Note` (`#[non_exhaustive]`, each `Copy` as the others):

**`Note::ShellsStayOpen { shell: u64, shells: usize, edges: usize }`**

> Open shells of a surface model were taken together, as they share edges or had their gaps closed (`ReadOptions::closing_gaps`), and have open edges still: they are a sheet, no solid. Given too for one shell whose gaps were closed in part.

`shell` is the first of the shells, `shells` how many they are, `edges` how many edges are open.

**`Note::OpenEdgesMeet { edge: u64, with: u64 }`**

> Two open edges of a surface model lie on each other within the file's accuracy, and the file writes them as two. The faces were not joined there, as the file doesn't say that they meet: `ReadOptions::closing_gaps` joins them. Names the first two found, and there may be more. Not given where the search for them ran out of budget, nor where one edge lies on several.

`edge` and `with` are the two `EDGE_CURVE`s.

**`Note::ClosedNotSolid { body: u64, face: Option<u64> }`**

> Faces of a surface model close once their gaps are closed, and bound no solid: they enclose no volume, cross each other or hold another sheet, or one set of them lies in another and doesn't face as its hollow would. The body is the sheet of all its faces, joined.

`face` is a face where that was found, `None` where none is named.

## Behaviour without a new name

- Open shells of one `SHELL_BASED_SURFACE_MODEL` that share `EDGE_CURVE`s are read as one shell, also without `closing_gaps()`. On `main` such a body is refused.
- `ClosedModels::Surfaces` also holds for a model of several `OPEN_SHELL`s. A model of one `OPEN_SHELL` is read as before.
