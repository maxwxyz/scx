# scx-qif

Writes a part's model as a QIF 3.0 document (ISO 23952:2020), the XML format that joins a model,
what is required of it and what was measured.

## What it handles

- One part in mm or inches, with its surfaces, curves, vertices, edges, loops, faces, shells and
  bodies.
- Persistent identifiers, handed in by the caller. The kernel makes none.
- A note of what was left out, and a typed refusal where the document cannot hold the body.

It does not read QIF, and it writes no requirements and no measured results.

## Main entry points

- `write`: a `Part` to `Written`.
- `Header`, `Part`, `Body`, `LengthUnit`: what to write.
- `Uuid`, `Identified`, `EntityId`: the persistent identifiers.
- `QifError`, `LeftOut`, `LostIdentifier`: the typed refusals and notes.

## How it fits

- Builds on [scx-num](../scx-num/README.md), [scx-p21](../scx-p21/README.md),
  [scx-curve](../scx-curve/README.md), [scx-surface](../scx-surface/README.md),
  [scx-brep](../scx-brep/README.md) and [scx-step](../scx-step/README.md), and on the outside crate
  quick-xml.
- No other crate here depends on it; applications use it directly.

## More

- [Public items](../../docs/api/scx-qif.md). This page is generated and may lag behind the source.
