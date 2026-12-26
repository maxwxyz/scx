# SolidCraft issue 36419

## Fillet: blend two faces of a solid across an intervening face

## What I want to do

Pick two faces on the same solid and set a radius even when a narrow face separates them. Fillet should replace the intervening strip with a round tangent to both selected faces where that construction is unambiguous.

This is the kernel follow-up from [the discussion about adjacent faces](https://github.com/tangency-labs/solidcraft/issues/36397#issuecomment-7943144969). [The first change](https://github.com/tangency-labs/solidcraft/pull/36398) deliberately refuses this case because the two faces share no edge.

## Small example

1. Make a 40 × 30 × 10 mm block.
2. Chamfer the 40 mm edge between the front and top by 1 mm.
3. Pick the original front and top faces, then ask for a 2 mm round between them.

The expected result is six planes and one quarter cylinder. The volume is 12,000 − 40 × (4 − π) ≈ 11,965.663706 mm³. For this simple example, healing the chamfer first with Delete Face and rounding the restored edge gives that volume. The goal is to select the supports directly and keep the result editable as the design changes.

An ambiguous path between the faces or a radius that cannot fit should give a reason and leave the body unchanged. Opposite parallel faces on a plain box should never cause the tool to guess which intervening walls to remove.


**Second case:** two bosses on a plate with a gap between them, straight or tapered, where the round adds material instead of replacing a strip. Suggested behaviour and check values are in [this comment](https://github.com/tangency-labs/solidcraft/issues/36419#issuecomment-8086799220), the kernel part is tangency-labs/scx#610.


---
### Comment by bherbruck

Thank you for splitting this out with an example that has an exact volume to check against. I have marked it as a kernel feature request, P3. It comes after https://github.com/tangency-labs/solidcraft/pull/36398, which covers faces that share an edge. It is open for anyone to take.


---
### Comment by github-actions[bot]

Claimed by @maxwxyz through #36441. The claim lapses after 14 days without pushes.


---
### Comment by maxwxyz

There is a second case that belongs here: **two bosses on a plate with a gap between them**. Their walls share no edge and there is no narrow strip to replace. The round has to add material and fill the gap, and the plate stays.

![Two tapered bosses today, two straight bosses joined by two 10 mm rounds, two tapered bosses joined by one 14 mm round](https://github.com/user-attachments/assets/5ddf204f-f07b-4019-adc5-4768eec1c823)

### Today

Tested with SolidCraft 0.73.0 on macOS (`solidcraft-cli`).

| Try | Reply |
|---|---|
| Fillet, Between faces, on both boss walls, straight or tapered | the two faces must share an edge |
| Surface Fillet on the two bosses as separate bodies | one of `a` and `b` must be a surface body |
| Surface Fillet on two cylinder surfaces of the same size | the first surface does not reach the other one: extend it to meet |

For straight bosses you can sketch the web by hand with two tangent arcs and extrude it. For tapered bosses I found no such way, because the round is a saddle and not an extrusion. #36441 covers the strip case of this issue, a straight chamfer between two flat faces, and refuses other gaps on purpose.

### Suggested behaviour

1. **Pick.** Fillet gets two fields, **Side 1** and **Side 2**, when **Between faces** is on. Each takes one face or several that run on smoothly.
2. **Size.** The ball has to reach across, so the radius starts above half the gap. A smaller value gives a message with the smallest radius that works.
3. **Different radii.** Three cases are useful:
   - bosses of different size or height with one round between them,
   - one radius in front and another behind,
   - a radius that changes from the plate to the top.
4. **Which side.** Two bosses can have a round in front and one behind. By default both are made and the space between them is filled. A point picked near one of them sets the radius of that one.
5. **Ends.** The round stops at the plate and at the lower top face. A plane or face can be picked as another limit.
6. **Afterwards** the new edges at the plate and at the top are normal edges, so a second Fillet can round them. Changing a boss, its taper or the distance updates the round.
7. **No guessing.** Opposite walls of a plain box or faces with other walls between them give a reason and leave the body unchanged, as already written above.

### Numbers to check against

| Bosses on the plate, height 30 mm | Radius | Expected |
|---|---|---|
| straight, ⌀30 and ⌀30, axes 40 mm apart | 10 mm on both sides | adds 3748.963723 mm³ |
| straight, ⌀30 and ⌀30, axes 40 mm apart | 10 mm in front, 8 mm behind | adds 3178.667999 mm³ |
| straight, ⌀30 and ⌀20, axes 35 mm apart | 10 mm on both sides | adds 3043.741623 mm³ |
| straight, ⌀30 and ⌀30, axes 40 mm apart | 5.8 mm on both sides | refused, the smallest radius is above 5.833 mm |
| tapered, ⌀50 to ⌀20, axes 60 mm apart | 14 mm | one face, lowest point of the saddle 7.305 mm above the plate, adds about 1596.91 mm³ |
| tapered, ⌀32 to ⌀20, axes 40 mm apart | 8 mm | front and back meet in a ridge 10.956 mm above the plate, in the middle of the gap |

The first row matches a sketched web in 0.73.0, which measures 3748.963723 mm³. The others are calculated.

The last two rows show why tapered bosses need their own test. The round runs up in front, over the gap and down behind as one face. With little taper and a large radius it crosses itself and has to be trimmed to a ridge.

### Order

The kernel part is in tangency-labs/scx#610, with the formulas. Straight bosses could come first, because both rounds are plain cylinders there. Hold lines (#30367) would be a later way to set the size.

