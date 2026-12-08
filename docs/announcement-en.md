# Sharing / forum announcement (English)

Two ready-to-post versions. Keep the issue links: they make it easy for people
to pick a task.

Legal framing used here: AltoQi Builder (formerly QiBuilder) is named only as a **workflow
reference** (nominative use). There is no affiliation, endorsement or
compatibility claim, and no proprietary data, symbols, tables or code were
copied. The calculation core is experimental and built from legitimately
obtained references.

---

## Long version (forum thread)

**Open-source electrical design inside CAD: an OpenCAD Studio plugin looking for
contributors**

Most electrical design work still ends up as exploded symbols, text labels and
a spreadsheet. I am building an open-source alternative where the **drawing is
the source of truth** and the electrical model is explicit, inside
[OpenCAD Studio](https://github.com/HakanSeven12/OpenCADStudio).

The workflow target is the one commercial suites do well — AltoQi **Builder**
(formerly QiBuilder) is the reference I benchmark against (no affiliation, no
compatibility claim,
just the workflow): boards, circuits, points, conduits, load calculation,
verification, diagrams and quantities in one place.

What exists today (v0.8.0, GPL-3.0, Rust):

- **Model in the DWG:** project (boards, circuits, points, conduit runs,
  symbol mapping) in one XRecord; each point keeps its circuit and load as XDATA
  on the entity. Schema v7 with automatic migration.
- **Calculation and verification:** NBR 5410-oriented core (tables 35/36/37,
  correction factors, minimum sections, voltage drop) with 40+ verification
  rules and a per-circuit status.
- **Conduits marked from layers, not forms:** select the path (or scan
  configured layers); length comes from geometry, level from the layer name,
  circuit from the current selection. Conductor indication is **symbolic** — one
  tick per conductor, per-circuit label, conduit spec (material, Ø, trade size).
- **Diagrams:** unifilar and multifilar derived from the model, with a built-in
  vector symbol library or your own blocks (role → block mapping per project).
- **Automation first:** 19 typed tools behind `plugin_call`, so an AI agent, MCP
  client or CI job can build and check a project headlessly with
  `OpenCADStudio --serve`. Labels, reports (CSV + Markdown) and JSON
  export/import included.
- **Evidence, not claims:** 65 tests, fmt/clippy clean; end-to-end on a real
  6 MB project (circuits with DR and three-way switching, exploded symbols
  grouped into single points, conduits measured from lines and splines,
  save/reopen intact, undo restoring the previous diagram).

Where help would move it forward — issues are scoped and ready:

1. Host API: expose **block definitions and attribute writes** to
   out-of-process plugins — https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues/1
2. **Autorouting foundation:** build a conduit graph from marked polylines and
   assign circuits — https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues/2
3. **Symbol library review** (ABNT/IEC) and attribute placeholders —
   https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues/3
4. **NBR 5410 review** of the calculation core plus test vectors —
   https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues/4
5. **Cross-platform builds / CI** producing the release assets the Plugin
   Manager expects — https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues/5

Repo: https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim
Release (macOS arm64): https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/releases/tag/v0.8.0
Plugin Manager: add repository `cleberfeitosa-id/instalacoes-eletricas-bim`, pick v0.8.0.

The calculation core is explicitly experimental: it is not a conformity
assessment and does not replace review by a licensed engineer. Standards are
only encoded from legitimately obtained references; no copyrighted tables or
proprietary symbols are reproduced.

If you work with CAD internals, graph algorithms, electrical standards or Rust
plugin architectures, any of the five issues is a good entry point. Comments
with corrections are welcome even without a PR.

---

## Short version (Reddit / Discord / Rust communities)

**Open-source electrical design plugin for OpenCAD Studio — need contributors**

I am building a GPL-3.0 Rust plugin that puts the electrical model inside the
DWG: boards, circuits, points, conduit runs, NBR 5410-oriented calculation,
verification rules, unifilar/multifilar and quantities. Workflow reference is
AltoQi Builder, formerly QiBuilder (no affiliation, no compatibility claim). 19 typed tools let
AI/MCP/CI drive it headlessly; 65 tests; validated end-to-end on a real 6 MB
project.

Looking for help with: block/attribute support in the host plugin API,
conduit-graph autorouting, symbol library review (ABNT/IEC), NBR 5410
calculation review, and cross-platform CI.

Repo: https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim
Issues: https://github.com/cleberfeitosa-id/instalacoes-eletricas-bim/issues
