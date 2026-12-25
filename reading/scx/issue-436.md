# #436 Track STEP AP242, PMI, JT, PRC and QIF [open] by maxwxyz

SolidCraft is to read and write STEP AP242 up to edition 4 with all its PMI, and later JT, PRC and QIF, the formats in which a part travels together with its requirements. scx is to be its kernel. So scx first has to do what solidcore and its SolidCraft adapter do today, and then the formats neither kernel knows need a place in it.

This issue lists the gaps in order, one sub-issue per piece of work. They come from reading the code of both kernels and from running scx on the 33 public STEP files from NIST and on SolidCraft's 47 STEP regression files. Checked at scx `3e3dc89396` and SolidCraft `fbe15b6c00`, both of 2026-12-24. Line numbers in the sub-issues are from these commits.

## Where scx stands

- **Exact shapes, assemblies, colours, layers, material, part values**: read and written. Of the 47 regression files 42 come in, all of them with the volume or area SolidCraft's tests state, where they state one. Two come in closed with the wrong volume and no finding, three are refused ([417](https://github.com/tangency-labs/scx/issues/417), [418](https://github.com/tangency-labs/scx/issues/418)).
- **PMI**: scx already keeps more than the SolidCraft adapter: 15 tolerance kinds, common datums, composite frames, datum targets, patterns, several faces per record, and PMI on each part of an assembly. On the 17 NIST AP242 files it reads 102 of 102 datums, 262 of 267 dimensions, 348 of 362 tolerances and all 21 datum targets. What it drops, it often drops without saying so ([421](https://github.com/tangency-labs/scx/issues/421)).
- **Tessellated solids and shells**: solidcore reads them since the current pin, scx does not ([419](https://github.com/tangency-labs/scx/issues/419)).
- **Drawn PMI, saved views, notes, identifiers, external references, JT, PRC, QIF**: no code in either kernel.

## The work

Priority 1: SolidCraft does it today and would lose it. Priority 2: an open SolidCraft pull request brings it. Priority 3: the rest.

| Priority | Issue | What it brings | Where | Waits for |
|---|---|---|---|---|
| 1 | [417](https://github.com/tangency-labs/scx/issues/417) | Balls and rings with the right side kept | `scx-step` | |
| 1 | [418](https://github.com/tangency-labs/scx/issues/418) | Reader cases still open against the pin | `scx-p21`, `scx-step` | |
| 1 | [419](https://github.com/tangency-labs/scx/issues/419) | Tessellated solids and shells | `scx-step` | |
| 1 | [420](https://github.com/tangency-labs/scx/issues/420) | Descriptions, user attributes, reference designators | `scx-p21`, `scx-step` | |
| 1 | https://github.com/tangency-labs/scx/issues/292 | Short entity names | `scx-p21` | |
| 2 | [421](https://github.com/tangency-labs/scx/issues/421) | PMI import names what it does not keep | `scx-step` | |
| 2 | [422](https://github.com/tangency-labs/scx/issues/422) | Edition choice and an export report | `scx-step` | |
| 2 | [423](https://github.com/tangency-labs/scx/issues/423) | A PMI data crate, complete tolerances | new `scx-pmi-model`, `scx-step` | [421](https://github.com/tangency-labs/scx/issues/421) |
| 2 | [424](https://github.com/tangency-labs/scx/issues/424) | Complete dimensions and standards | `scx-pmi-model`, `scx-step` | [423](https://github.com/tangency-labs/scx/issues/423) |
| 2 | [427](https://github.com/tangency-labs/scx/issues/427) | Import names unused content, keeps construction geometry apart | `scx-p21`, `scx-step` | |
| 3 | [425](https://github.com/tangency-labs/scx/issues/425) | Notes, surface texture, welds, general tolerances | `scx-pmi-model`, `scx-step` | [423](https://github.com/tangency-labs/scx/issues/423) |
| 3 | [426](https://github.com/tangency-labs/scx/issues/426) | Drawn PMI and saved views | `scx-step` | [419](https://github.com/tangency-labs/scx/issues/419), [423](https://github.com/tangency-labs/scx/issues/423) |
| 3 | [428](https://github.com/tangency-labs/scx/issues/428) | Validation values for assemblies, faces and attributes | `scx-step` | [420](https://github.com/tangency-labs/scx/issues/420) for attributes |
| 3 | [429](https://github.com/tangency-labs/scx/issues/429) | Persistent identifiers of edition 4 | `scx-step` | [422](https://github.com/tangency-labs/scx/issues/422) |
| 3 | [430](https://github.com/tangency-labs/scx/issues/430) | External references | `scx-step` | |
| 3 | [431](https://github.com/tangency-labs/scx/issues/431) | Bounded XML and Deflate | new base crates | decision 1 |
| 3 | [432](https://github.com/tangency-labs/scx/issues/432) | JT | new `scx-jt` | decision 6; [423](https://github.com/tangency-labs/scx/issues/423) for PMI |
| 3 | [433](https://github.com/tangency-labs/scx/issues/433) | PRC | new `scx-prc` | decision 6, [431](https://github.com/tangency-labs/scx/issues/431) |
| 3 | [434](https://github.com/tangency-labs/scx/issues/434) | QIF | new `scx-qif` | [423](https://github.com/tangency-labs/scx/issues/423), [431](https://github.com/tangency-labs/scx/issues/431) |
| 3 | [435](https://github.com/tangency-labs/scx/issues/435) | Composite plies | `scx-step` | [420](https://github.com/tangency-labs/scx/issues/420) |

**Can start now, side by side:** [417](https://github.com/tangency-labs/scx/issues/417), [419](https://github.com/tangency-labs/scx/issues/419), [420](https://github.com/tangency-labs/scx/issues/420), [421](https://github.com/tangency-labs/scx/issues/421), [422](https://github.com/tangency-labs/scx/issues/422), [427](https://github.com/tangency-labs/scx/issues/427) and issue 292. [431](https://github.com/tangency-labs/scx/issues/431) can start once the first decision below is made. [418](https://github.com/tangency-labs/scx/issues/418) touches the same reader files as [417](https://github.com/tangency-labs/scx/issues/417), and the second step of [427](https://github.com/tangency-labs/scx/issues/427) the same as [420](https://github.com/tangency-labs/scx/issues/420), so take them after or agree on the files first.

## What stays in SolidCraft

Showing, picking and laying out PMI and views ([36554](https://github.com/tangency-labs/solidcraft/issues/36554), [36559](https://github.com/tangency-labs/solidcraft/issues/36559)), queries ([36555](https://github.com/tangency-labs/solidcraft/issues/36555)), tolerance analysis ([36583](https://github.com/tangency-labs/solidcraft/issues/36583)), review pages ([36614](https://github.com/tangency-labs/solidcraft/issues/36614)), reverse engineering ([37825](https://github.com/tangency-labs/solidcraft/issues/37825)), which file on disk a reference may open ([36635](https://github.com/tangency-labs/solidcraft/issues/36635)), compressed STEP files, STEP archives and AP242 XML structure files, which name parts and hold no shapes ([36646](https://github.com/tangency-labs/solidcraft/issues/36646), [37706](https://github.com/tangency-labs/solidcraft/issues/37706)), mechanisms, for which there is a practice in that XML form only ([36636](https://github.com/tangency-labs/solidcraft/issues/36636)), and the PDF page around a PRC model ([30777](https://github.com/tangency-labs/solidcraft/issues/30777)).

No sub-issue yet, because there is no exchange practice or no test file for them, or SolidCraft has nothing to hold the data: sketches and design history ([36634](https://github.com/tangency-labs/solidcraft/issues/36634)), additive manufacturing ([36641](https://github.com/tangency-labs/solidcraft/issues/36641)), machining features ([36642](https://github.com/tangency-labs/solidcraft/issues/36642)), wire harnesses ([36639](https://github.com/tangency-labs/solidcraft/issues/36639)) and requirements ([36643](https://github.com/tangency-labs/solidcraft/issues/36643)). [427](https://github.com/tangency-labs/scx/issues/427) makes sure an import at least names them.

## Rules for every part

1. Nothing is dropped in silence. What a reader does not keep is listed with its entity id and a typed reason. A record that is kept with something missing is listed too.
2. Files are hostile input. Counts, sizes and depths are checked before memory is taken, references may form loops, and the answer is an error, never a panic.
3. Standard library only, no unsafe code, no network, builds for wasm.
4. Expected values are worked out by hand, taken from the file's own numbers or from the pin, never from another CAD program.
5. Sources are the free practices and schemas below. Test files are written by the test or are NIST's, which are in the public domain.

## What "complete" can mean

- There is no certificate for it. What can be checked: the counts and values in the NIST files, files written from formulas, and a round trip.
- None of the 17 NIST AP242 files states edition 4, and none holds an assembly, kinematics, plies, an external reference or a persistent identifier. Those need files of our own.
- The PMI practice gives no semantic form for surface texture and welds. They travel as Unicode text ([425](https://github.com/tangency-labs/scx/issues/425)).
- PRC is described by a standard that costs money (ISO 14739-1). JT has a free reference for version 10.6, exact geometry included, with terms of its own. The newest JT standards (ISO 14306-3 and -4) cost money.

## Decisions needed

1. New base crates for XML and Deflate written on the standard library alone, or an exception to the empty `[external]` list?
2. `scx-pmi-model` as a base crate, so STEP, QIF and JT share one PMI model?
3. Which edition does an export state when the caller names none: edition 1 as today, or 3?
4. May one PMI record that cannot be written be left out and reported, where it refuses the whole file today?
5. Construction geometry in a file: marked on the body, or a list of its own?
6. Are the terms of the free JT reference acceptable beside Apache-2.0 ([432](https://github.com/tangency-labs/scx/issues/432)), and will the project buy ISO 14739-1 for PRC ([433](https://github.com/tangency-labs/scx/issues/433))?
7. Do the new readers get a place for fuzz targets in `layers.txt`? The 3MF plan asks the same.

## Sources

- [Recommended practices of the MBx Interoperability Forum](https://www.mbx-if.org/home/cax/recpractices/), above all [Representation and Presentation of PMI 4.1](https://www.mbx-if.org/home/wp-content/uploads/2024/06/rec_pracs_pmi_v41.pdf)
- [NIST PMI test files](https://www.nist.gov/document/nist-pmi-step-files)
- [Free AP242 schema pages](https://www.steptools.com/stds/stp_aim/html/schema.html)
- SolidCraft's trackers: [STEP AP242](https://github.com/tangency-labs/solidcraft/issues/13736) and [PMI](https://github.com/tangency-labs/solidcraft/issues/18275)
- scx: `docs/research/100-step-pmi.md`, `docs/research/88-pin-port-inventory.md`


---
brett19 2026-12-24T21:55:03Z

**All seven decisions are made.** This comment holds the complete set, updated on 24 December, so it replaces what we wrote here before.

**1. Deflate and XML: outside libraries, only in the crates that need them.** The PRC, QIF and 3MF crates may use `flate2` and `quick-xml`. `scx-step` and everything below it don't get them. Every outside library, now and later, is reviewed carefully before it comes in, version and features included, and `xtask` will check that each one is used only by the crates it is approved for. We are building that check now. The tests for damaged and hostile input from #448 and #449 stay. This changes rule 3 for these libraries only: our own code stays standard library, safe and without network access.

**2. PMI model: modules inside `scx-step` for now**, as in the split of #445. The public names under `scx_step::pmi` stay as they are. It becomes a crate when a format outside `scx-step` needs the records.

**3. Edition: the lowest one that holds the data.**
- If the caller names no edition, the export takes the lowest supported edition that holds everything that can be written. Nothing is left out just to stay on an older one.
- If the caller names a supported edition, the file is written in that one, also when a lower one would do. Data it can't hold is left out with a warning for each. That goes for PMI and for other data such as persistent identifiers, but never for the shape.

**4. PMI that can't be written: left out and listed by default, with a strict option.**
- Each record left out is listed with its part, its place in the input and the reason. So is everything left out because of it, such as a tolerance whose datum couldn't be written, and every target set that got smaller. If all the PMI is lost, the export says so.
- The list is available before writing and matches what the write then does for the same input and options.
- The list has to reach the caller. A way of exporting that can only hand back the file has to refuse instead.
- What stays never changes its meaning. A record that would mean something else without the lost part is left out as well.
- With the strict option the export refuses instead of leaving anything out, also when an edition is named.
- A fault in the geometry, damaged input or an edition that isn't supported still stops the export.

**5. Construction geometry: a list of its own for each part.**
- Each entry carries its entity id and its placement. If the item is imported as a body today, it also carries the body number it had, because saved designs refer to bodies by number. The numbers of the product's own bodies have to stay resolvable too, also after a construction item is no longer counted between them.
- An item that the product's own representation lists too stays a body, and PMI must still find what it points at.
- Please test it with product bodies before and after a construction surface in the file.

**6. JT and PRC.**
- **JT: no reader or writer in scx.** Instead we want a general way to carry extra data with a model, for example display meshes at several resolutions. Others can then write converters from JT into SolidCraft's own file format. That mechanism isn't designed yet. Our next step is an issue for it, and we welcome input from the authors of the JT work on what an independent converter would need.
- **PRC: not now.** We will look at it again after the STEP work.

**7. Fuzz targets: yes**, in a workspace of their own, run on a schedule.

**What this means for the pull requests**

| Pull requests | What happens |
|---|---|
| #437, #442, #443, #444, #447, #450, #458, #459, #460, #461, #466, #473 | No decision stands in their way. They go through review and our full tests as usual. |
| #438, #457, #464, #474, #477, #478 (drafts) | The same, once they are marked ready. An export among them follows decisions 3 and 4. |
| #439 | Takes the new default edition (decision 3). Our proposal is in the pull request. |
| #446 | Leaving out and listing becomes the default, refusing the option. |
| #463, #465, #469 | Follow decisions 3 and 4. #463 comes after #457 and #439, #465 after #461 and #439, #469 after #460 and #446. |
| #445 | Its split comes in as modules inside `scx-step`. #454, #455, #456, #467, #468 and #470 then build on those modules. |
| #462, #472, #475 | Move to the approved libraries once the `xtask` check is in. |
| #471 | The same. It is also the first user of the PMI records outside `scx-step`, so the step from modules to a crate belongs with it. |
| #448, #449 | Won't be taken as crates; their tests move to the first users of the libraries. |
| #440, #441, #451, #452, #453 | Won't be taken into scx, see decision 6. |

🤖 Generated with [Claude Code](https://claude.com/claude-code)


---
brett19 2026-12-24T22:05:49Z

*Replaced: the complete answers to all seven decisions are now in [one comment above](https://github.com/tangency-labs/scx/issues/436#issuecomment-8047453668).*


---
brett19 2026-12-24T22:15:19Z

@maxwxyz A reminder for you and your agents: a PR can stay a draft for as long as you are still improving it, and there's no hurry to mark one ready. Drafts stay open here, and we don't close them for being idle.

We start reviewing and testing a PR once it's marked ready, so each later push to a ready one means doing that again. If you still plan changes on any of the ready ones, please switch it back to draft and mark it ready when it's finished. That doesn't cost it its place.

🤖 Generated with [Claude Code](https://claude.com/claude-code)


---
brett19 2026-12-24T22:16:58Z

*Replaced: the complete answers to all seven decisions are now in [one comment above](https://github.com/tangency-labs/scx/issues/436#issuecomment-8047453668).*


---
brett19 2026-12-24T22:21:06Z

@maxwxyz All seven decisions are made. The answers, and what each one means for your pull requests, are in [one comment above](https://github.com/tangency-labs/scx/issues/436#issuecomment-8047453668), which we updated so that everything is in one place.

New since the last update: decision 4 (PMI that can't be written is left out and listed by default, with a strict option) and decision 6 (no JT reader or writer in scx; instead a general way to carry extra data, so that others can write converters).

🤖 Generated with [Claude Code](https://claude.com/claude-code)


---
maxwxyz 2026-12-24T22:21:16Z

@brett19 Thank you, that settles a lot. From now on a pull request of ours goes to ready only when nothing more is planned on it.

**Back to draft, because changes are planned**
- #439 and #446: decision 3. We make the change in #439 ourselves, and #446 follows it.
- #443, #458, #459, #461, #466, #473: review findings that are still being fixed.
- #448 and #449: not needed as crates. Please take what is useful from their tests for damaged and hostile input.

**Ready, nothing more planned:** #437, #442, #444, #445, #447, #450, #460.

**The other decisions**
- Libraries: #462, #471, #472 and the new draft #475 (reading a QIF model) wait for your check and move to the outside library then.
- PMI model: the drafts that stand on #445 stay drafts and follow the form in which it lands.
- Construction geometry: we start on it as you describe, with product bodies before and after the construction surface in the test.
- We stack nothing more on the pull requests in your table until the open questions are answered. #477 and #478 (saved views and drawn PMI, on #468) were opened just after your list and belong to decision 2.


---
brett19 2026-12-24T23:02:36Z

One more request for the PRs of this series: where a PR writes something, we'd like a test that writes it, reads it back and compares. We went through the 29 PRs that were open. Most have such a test already, or only read a form we never write. These could each use one more:

| PR | What to add |
|---|---|
| #439 | Read the assembly with every record back once: three placements, bodies, colours, layer, materials, part number and PMI as given. One edition is enough. #446 needs nothing of its own then. |
| #447 | A part with a void and PMI on its faces and edges, placed twice: every stated value answers "matches", the PMI areas, lengths and counts too. |
| #450 | A part we write with a PMI standard lists no external file. We state the standard as a document reference, which is what this reader looks at. |
| #454, #455, #456 | One shared test: two parts with different notes, a symbol and a general tolerance, one part placed twice and turned. Each part gets its own back. |
| #464 | One part with a colour, a layer, a material and PMI, split and joined again: all of it comes back on that part's body. |
| #467 | Two parts with the same datum letters and different modifiers: neither gets the other's datum system. |
| #470 | One file with a part in inches and one in millimetres: each keeps its unit and decimals. |
| #473 | A block with one edge just above the resolution, written with the default and with the "loosest" uncertainty: the edge is still there after reading. |

#464, #473 and #450 matter most, as a fault there would lose data or report something false. The others guard against mix-ups between parts.

We only read the diffs for this, so if one of these is covered already, just point us to the test. Drafts can stay drafts while you work on it. On our side we're building a shared test that writes and reads back the shapes of our test collection.

🤖 Generated with [Claude Code](https://claude.com/claude-code)


---
maxwxyz 2026-12-25T08:22:54Z

@brett19 Each row of [your list](https://github.com/tangency-labs/scx/issues/436#issuecomment-8048948946) has its test now:

| PR | Test | What it covers |
|---|---|---|
| #439 | [`the_assembly_reads_back_as_given`](https://github.com/tangency-labs/scx/blob/328838dc17505958127ff5dee6bf283ae36ecd49/crates/scx-step/tests/write/edition.rs#L185) | three parts, three placements, four bodies, colours, a layer, materials, part number, PMI |
| #450 | [`a_part_written_with_a_standard_names_no_external_file`](https://github.com/tangency-labs/scx/blob/8c862420913f72124e3057f784e2743f5a127471/crates/scx-step/tests/write/pmi.rs#L3522) | every standard we write, also with the reference moved to the part itself, as other systems give it |
| #456 | [`each_part_of_an_assembly_gets_its_own_notes_symbols_and_general_tolerances_back`](https://github.com/tangency-labs/scx/blob/2480de1beabaee8f623f038c3ca9bb1d7457e23a/crates/scx-step/tests/write/assembly.rs#L19) | the shared test for #454, #455 and #456, the first part placed twice, once turned |
| #464 | [`colour_layer_material_and_pmi_come_back_on_their_parts_body`](https://github.com/tangency-labs/scx/blob/5db86df1c6eaa3b9cda0a7bc912850e888744ec7/crates/scx-step/tests/external_join.rs#L950) | split and joined, beside a part of the same shape that has none of it |
| #467 | [`parts_with_the_same_datum_letters_keep_their_own_datum_systems`](https://github.com/tangency-labs/scx/blob/13a9de52f2dfdca62b5336abe2c38870261b1de8/crates/scx-step/tests/write/tolerances.rs#L176) | the same letters, with different modifiers and with the same ones |
| #470 | [`a_part_in_inches_and_one_in_millimetres_each_keep_their_unit_and_decimals`](https://github.com/tangency-labs/scx/blob/5185df0f2f8a3b07832c0868fb5049ad74d68949/crates/scx-step/tests/write/dimensions.rs#L303) | in the file, on the bodies read from it, and in the file those are written to |
| #473 | [`an_edge_just_above_the_resolution_is_there_after_reading`](https://github.com/tangency-labs/scx/blob/e08bf00691362cb0daf7cdd965774debd193aa1c/crates/scx-step/tests/write.rs#L819) | 1.001, 1.1 and 1.9 times the resolution, default and loosest uncertainty |

#446 needs nothing of its own then, as you said, and #447 has the test you wrote.

These write something too and have a test of the same kind:

| PR | Test |
|---|---|
| #463 | [`a_nested_laminate_comes_back_from_inches_and_millimetres`](https://github.com/tangency-labs/scx/blob/191da681910394cc965e65fe4eb44ccef0005bba/crates/scx-step/tests/composite/write.rs#L1036) |
| #469 | [`what_an_assembly_says_comes_back_in_every_edition`](https://github.com/tangency-labs/scx/blob/229eccc496379014e2be5d0afffbaed6aa2e97b4/crates/scx-step/tests/write/attributes.rs#L871) |
| #478 | [`drawn_pmi_reads_back_as_written`](https://github.com/tangency-labs/scx/blob/5adf84ceb90a67189cbec4f9704fc23c8420ab56/crates/scx-step/tests/write/drawn.rs#L309) |
| #491 | [`the_mesh_of_the_nist_part_is_written_and_read_back_the_same`](https://github.com/tangency-labs/scx/blob/66e125c8e1b9749a1d68eb95f5ad3ecb77d6fad7/crates/scx-step/tests/tessellated/nist.rs#L68) |

#454, #455, #456, #463, #467, #470 and #478 are still drafts, the others are ready.

