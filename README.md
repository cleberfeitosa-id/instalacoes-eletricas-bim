# Electrical BIM — OpenCAD Studio plugin

[Português](README.pt-BR.md) · **English**

A native electrical-design plugin for [OpenCAD Studio](https://github.com/HakanSeven12/OpenCADStudio),
built for Brazilian low-voltage installations (NBR 5410-oriented) and for
driving the whole design from AI clients, MCP or CI — not only from a GUI.

**Version 0.11.0** · GPL-3.0-only · macOS arm64 binary published as GitHub
Release assets · OpenCAD Studio 2026.49 (plugin API 46).

> The calculation core is experimental: it is not a conformity assessment and
> does not replace review by a licensed engineer. Verification points out
> pending items; it does not certify compliance.

---

## Why this project exists

Electrical design in CAD is usually a pile of disconnected text, exploded
symbols and manual spreadsheets. Commercial suites solve the workflow well;
this project is the open,
automation-first alternative. The plugin keeps the **drawing as the source of
truth** while making the model explicit:

- the project (boards, circuits, points, conduits, symbols) lives in one XRecord
  inside the DWG, migrated across schema versions;
- every assigned point stores its UUID, circuit and load data as XDATA on the
  entity itself;
- labels, unifilar/multifilar diagrams and conductor indications are **derived**
  from the model and can be regenerated;
- the same operations are exposed as **21 typed tools** so an AI agent, an MCP
  client or a CI job can build and check a project without the GUI.

## Features (0.11.0)

| Area | What it does |
|---|---|
| Project | default voltage, system, frequency, ambient temperature, utility, standard, conduit layers, **custom voltage-drop limit** |
| Boards | QD/QM with parent hierarchy, phases, own voltage, main breaker, declared DPS (type, In kA, Up kV, poles) |
| Circuits | kind, board, phase (R/S/T/auto), length, installation method A1–D, insulation, grouping, breaker, **declared demand factor**, **feeder link (`feeds_board_id`)**, declared DR (sensitivity/poles/current), switching (simple / three-way / four-way), conductor composition per function |
| Points | assigned by handles or selection, single entity or **grouped exploded symbol** (line + circle + hatch counts as one point), power, power factor, wet area, block/type recorded |
| Calculation | current (**with demand factor applied**), minimum section per circuit kind, corrected ampacity, breaker (10–100 A), voltage drop, **cumulative voltage drop over the feeder cascade**, per-circuit status; edits invalidate the result |
| Demand | per-board demand totals (`demand_totals`, `total_demand_w`) |
| Verification | 40+ rules with severity, target, action and reference (dimensioning, protection, phase balance, DR, DPS, switching, conduits, XDATA↔drawing links) |
| Conduits | **marked from layers/selection without asking for endpoints**: one run per entity, measured length, installation level from layer name, assigned circuit; **graduated fill limit by cable count (40/31/28%)** |
| Conductor indication | symbolic mark on the conduit: one tick per conductor, per-circuit label (phases/neutral/PE/returns/travellers + section) and conduit spec (material, Ø mm, trade inch size, level) |
| Diagrams | unifilar and multifilar (one line per conductor) on dedicated layers; components drawn from an internal vector library or from project block symbols |
| Delivery | CSV (summary, points, quantities) and Markdown report, plus full JSON export/import |
| Automation | 19 tools: `project_get/set`, `board_upsert`, `circuit_upsert/delete`, `point_assign/clear`, `conduit_mark/upsert/tag`, `calculate`, `verify`, `report_export`, `tag_points`, `diagram_draw`, `legend_draw`, `layers_ensure`, `symbols_set`, `import_layers`, `export_json/import_json` |

## Architecture

```
OpenCAD Studio host (2026.49, plugin API 46)
├── external process: electric-opencad-plugin (cdylib, Rust)
│   ├── panel + ribbon (ELEC_* commands)
│   ├── tools()/call_tool()  ← AI, MCP, CI
│   ├── electrical_model    ← project model, schema v8, migrations v1→v8
│   ├── checks              ← rule engine
│   ├── drafting            ← labels, unifilar/multifilar, conduit marks
│   ├── quantities          ← conductors, conduits, boxes, breakers
│   └── report              ← CSV / Markdown
└── electric-calculation    ← pure NBR 5410 tables 35/36/37 core
```

- **Persistence:** project JSON in XRecord `PROJECT` under dictionary
  `FEITOSA_ELEC`, split into 127-byte chunks; each point keeps XDATA
  `["2", uuid, circuit, kind, power, power factor, description]`.
- **Undo:** the host wraps every tool call in one undo step; the plugin also
  pushes labeled steps for its own commands.
- **Derived geometry:** `ELEC-ETIQUETAS`, `ELEC-UNIFILAR`, `ELEC-ELETRODUTOS`
  layers are cleared and redrawn, never mixed with user geometry.
- **Symbols:** project-level role → block mapping (`symbols_set`) or an internal
  vector library; `assets/simbolos-eletricos.dxf` ships 10 typical blocks with
  `CIRCUITO`, `POTENCIA`, `DESCRICAO` attributes.

### Driving it without a GUI

`OpenCADStudio --serve` reads one JSON request per line. One tool call:

```json
{"protocol":1,"request_id":"1","op":"plugin_call","document_id":2,
 "plugin":"com.feitosa.eletrico","tool":"board_upsert",
 "arguments":{"id":"QD1","name":"Main board","phases":1,"main_breaker_a":40}}
```

`plugins` lists every tool with its JSON Schema; the host validates arguments
before calling the plugin.

## Install

### From the Plugin Manager (recommended)

OpenCAD Studio → **Plugin Manager → Add repository** →
`cleberfeitosa-id/instalacoes-eletricas-bim`, pick release `v0.11.0`, install.

Each release must publish exactly two assets, which is what the manager reads:

- `plugin.toml`
- `libelectric_opencad_plugin-macos-aarch64.dylib`
  (`macos-x86_64`, `linux-x86_64.so`, `windows-x86_64.dll` for other platforms)

### From source

```sh
cd src/plugins/opencad-plugin
cargo build --release
DEST="$HOME/Library/Application Support/OpenCADStudio/plugins/com.feitosa.eletrico"
mkdir -p "$DEST"
cp plugin.toml target/release/libelectric_opencad_plugin.dylib "$DEST/"
```

First load of a third-party plugin requires approval in the Plugin Manager
(recorded in `plugins/plugin.lock.json`).

## Verified so far (real evidence, not claims)

- `cargo test`: **65 tests**; `cargo fmt --check` and
  `cargo clippy --all-targets` clean.
- Headless end-to-end on the host (isolated profile, `--serve`): new drawing →
  board with DPS → circuits with DR and three-way switching → 5 points →
  calculation OK → verification 0 errors/0 warnings → labels → unifilar (20
  entities) → multifilar (24) → four report files → save DWG → reopen in
  another process with model, calculation and layers intact; undo restores the
  previous diagram.
- Real project **JN24** (working copy; the original was not modified):
  conduits read from `EL-Condutos (Teto)` (lines, 4.00 m) and
  `EL-Condutos (Baixa)` (splines, 5.45 m); exploded symbols grouped into one
  point each; conductor indication (16 entities) and labels persisted after
  save/reopen; excluding a circuit after converting its symbol group into a
  block cleans the orphan link instead of refusing.

## Known limitations

1. **No panel snapshots for out-of-process plugins.** The host returns
   "Authenticated panel snapshots are not supported by this host"; the plugin
   mirrors panel actions via `HostNotification::PanelAction` for its *commands*.
   **Tools do not rely on the panel** — that is the recommended automation path.
2. **No block-definition API for plugins.** A plugin can insert block
   references but cannot create or inspect block definitions, nor write block
   attributes. The shipped DXF library therefore enters through the template or
   drawing, and `symbols_set` maps roles to blocks.
3. **No autorouting.** Conduits are marked from existing geometry; deciding
   which circuit runs through which conduit is still manual.
4. **GUI panel changes are not automated-tested.** The panel compiles and its
   control ids are tested for uniqueness, but layout/flow need a human pass.
5. **One platform built so far** (macOS arm64). Linux/Windows are untested.
6. **NBR 5410 core is experimental** — tables 35/36/37 implemented, not a
   conformity statement.

## Where help would move this forward

Concrete asks, roughly by impact:

1. **Host/plugin API work (Rust, OpenCAD Studio):** expose block definitions to
   out-of-process plugins — create/insert blocks from a file, read definitions,
   write block attributes. This unlocks a real symbol library with automatic
   `CIRCUITO`/`POTENCIA` attributes.
2. **Autorouting / graph work:** build a conduit network from marked polylines
   (connectivity via endpoints, boxes and boards), then assign circuits and
   conductors to runs. Graph algorithms + heuristics for electrical design.
3. **Symbol standards:** review/extend the DXF library against ABNT/IEC
   conventions, define attribute placeholders and layer conventions.
4. **NBR 5410 review:** check tables, correction factors, minimum sections and
   voltage-drop criteria; propose test vectors (input → expected result).
5. **IFC/DWG interoperability:** map electrical entities between IFC and the
   plugin model; report what survives round-trips.
6. **Cross-platform packaging & CI:** build matrix, release automation, code
   signing notes for macOS/Windows.
7. **Panel UX:** improve the out-of-process panel workflow (selection vs.
   editing, tables, inline validation).

Open an issue with the area you want to take; small PRs are welcome. The
Portuguese docs under `docs/` and `src/plugins/opencad-plugin/README.md` are the
detailed reference (they will be translated as the API settles).

## Build & test

```sh
cd src/plugins/opencad-plugin
cargo fmt --check
cargo test
cargo clippy --all-targets
./scripts/package-release.sh          # dist/ with plugin.toml + platform lib
python3 scripts/make_symbol_library.py
```

## Repository layout

- `src/plugins/opencad-plugin/` — plugin (Rust cdylib)
- `src/plugins/electric-calculation/` — pure calculation core
- `src/plugins/opencad-plugin/assets/simbolos-eletricos.dxf` — symbol library
- `docs/` — decisions, normative matrix, runtime proof (Portuguese)
- `references/` — reference IFC/DWG notes

## License

GPL-3.0-only, matching `ocs_plugin_api`.
