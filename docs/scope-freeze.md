# Scope Freeze Proposal — Blink v1

**Date:** 2027-01-01  
**Status:** Proposal awaiting Ivan's approval  
**Basis:** docs/PROJECT-SPECIFICATION.md (Draft 0.2), docs/ROADMAP.md, docs/DECISIONS.md, docs/OPENBOARD.md

## 1. Inconsistencies and scope creep identified

### 1.1 Specification vs. Roadmap F0 checklist
- **F0 item 2:** "Freeze the scope: Today, Upcoming, complete, quick add, postpone, open in Todoist. Nothing else in v1."
- **Specification §9 (Out of scope):** Already covers the same ground — no full window, no calendar, no project navigation, no task deletion, no multi-account.
- **Result:** No conflict; specification reinforces the roadmap freeze.

### 1.2 Specification §5 (Functional requirements) vs. Roadmap phases
- **FR-001 / FR-002** (tray icon toggle, configurable hotkey) map to **F2** (Resident core).
- **FR-003** (launch at startup) maps to **F2**.
- **FR-010** (incremental sync) maps to **F3** (Synchronization).
- **FR-011–FR-013** (Today view, complete tasks, states) map to **F4** (Usable widget).
- **FR-020–FR-023** (quick add, postpone, open in Todoist) map to **F5** (Quick actions).
- **FR-030–FR-031** (panel placement, keyboard navigation) map to **F6** (Windows polish).
- **Result:** Mapping is consistent; no feature is assigned to the wrong phase.

### 1.3 Out-of-scope overlap
- Specification §9 lists: "A local task database competing with Todoist as the source of truth."
- Roadmap §9 (Backlog) lists: "OAuth for distribution to other users."
- **Result:** Complementary, not overlapping. Specification focuses on data model; roadmap focuses on distribution.

### 1.4 Mock-up scope vs. v1 commitments
- Mock-up includes four states: Today, Upcoming, quick-add focused, empty/offline.
- All four are explicitly in the F0 checklist and F1–F5 roadmap phases.
- **Result:** No scope creep; mock-up is consistent with commitments.

### 1.5 Hotkey decision (D6)
- Evaluated four options; **Ctrl+Alt+B** recommended.
- No scope impact, but hotkey must be user-configurable (F2 feature).

## 2. Proposed final v1 scope wording

> **Blink es un widget de bandeja residente para Windows que muestra una panelíble popover con Today y Upcoming views, quick add, y acciones complet/pospone/abrir en Todoist.**  
> **No incluye ventana completa, calendario, navegación de proyectos, eliminación de tareas, filtros por etiqueta, múltiples cuentas, OAuth, ni base de datos local compitiendo con Todoist.**  
> **El panel sigue el lenguaje visual de JustNotes: esquemas oscuros y claros de la misma familia, sin uso de color para comunicar estado priority salvo el acento naranja incidental.**

## 3. Items that remain open decisions (pending Ivan)
- D6: Confirmación del hotkey por defecto
- D3: Elección del framework UI (Slint vs.native Windows) en Phase F1
- D7: Formato de packaging y licencia en Phase F7
- D4: Validación de autenticación en Phase F1

## 4. Recommendation
The scope freeze wording above should be approved. It formalizes what is already implicitly agreed upon in the specification and roadmap, without introducing new restrictions. No features need to be removed — only confirmed as out of scope.

---

*Propuesta presentada en la fase F0. Aprobar para pasar a F1 (Technical spike).*