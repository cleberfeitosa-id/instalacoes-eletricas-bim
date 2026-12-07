# Handoff — Instalações Elétricas BIM

Workspace: `/Users/xuxi/Projetos/instalacoes-eletricas-bim`  
Hermes project/board: `instalacoes-eletricas-bim` / `p_24f2aa7d`  
Kanban card: `t_ee5f19bf` — currently blocked because it was created as a worktree before the repository had a `HEAD`; the bootstrap commit now exists (`590c9ae`). Check the card before changing its state.

## User-approved reference files
- `references/originals/JN24_BLO_PB_ELE_IL&TO_Realista-IFC4X3.ifc`
- `references/originals/JN24_BLO_PB_ELE_IL&TO.dwg`
- Originals were copied without modification and are Git-ignored. The OpenCAD DWG-to-DXF derivative is in `references/processed/` and is Git-ignored too.

## Findings so far
- IFC declared schema IFC4X3_ADD2; header identifies IfcOpenShell/Bonsai 0.8.6 alpha builds. It has two storeys (Superior, Térreo), 299 IfcFlowTerminal and 661 IfcCableCarrierSegment. IFC has Circuito properties attached to elements, but no explicit IfcDistributionSystem/IfcDistributionCircuit entities were found. Do not treat vendor properties as normalized circuit semantics without mapping/validation.
- Earlier partial count found 8 circuit labels on a narrow IfcFlowTerminal subset. Whole-file IfcOpenShell Pset extraction then found 44 distinct Circuito descriptions across storeys/panels; these are labels, not verified unique electrical circuits. QD1 and QD2 appear as panel labels. Reconcile before documenting counts.
- DWG read as AutoCAD 2018/2019/2020 and OpenCAD produced a DXF derivative, but layer/entity inspection script did not complete (Python import/command error). Re-run with a reliable parser such as OpenCAD itself or install/use ezdxf only if already available.
- OpenCAD Studio IFC2PLAN did not complete in headless CLI; it opened a modal and waited for input. Do not claim successful geometry extraction. A Rust `ocs_io::ifc_plan` probe may still be running under process id/session `proc_48c69ca5c30b`; inspect before re-running.
- Desktop automation (`computer_use`) unavailable due missing cua-driver app; no permissions changed.

## Project constraints
- Do not begin production electrical calculations or claim NBR 5410 compliance. Still need validated 3–5 circuit cases, applicable editions and utility requirements, lawful access to standards, and independent engineering review.
- Keep electrical model/calculation core independent of CAD/viewer; OpenCAD Studio and That Open/web-ifc remain candidates, not selected architecture.
- Project has bootstrap commit `590c9ae`; originals and derivatives remain excluded from Git.

## Suggested next steps
1. Verify Pset-to-element mapping and reconcile circuit label counts by panel/storey.
2. Inspect DXF layers/entities and document actual round-trip limitations.
3. Try IFC2PLAN via the Rust library probe only if prior process result can be recovered; otherwise mark as blocked by UI input rather than keep retrying.
4. Add a concise evidence report to `docs/`, update the Kanban card with verified findings, then request the user's missing engineering inputs.
