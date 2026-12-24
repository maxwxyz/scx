# Maintainers' decisions on tangency-labs/scx#436 (comment 8047453668, as updated 2026-12-24 22:21 UTC)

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

