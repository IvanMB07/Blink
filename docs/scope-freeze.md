# Scope Freeze — Blink v1

**Date:** 2027-01-01
**Status:** Approved by Ivan (2027-01-01), with one addition: mini monthly calendar (see §2)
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
- Evaluated four options; **Ctrl+Alt+B confirmed by Ivan (2027-01-01)**.
- No scope impact, but hotkey must be user-configurable (F2 feature).

## 2. Approved v1 scope wording

> "Blink v1 is a resident Windows tray widget that opens a small popover panel with Today and Upcoming views, a mini monthly calendar with a dot on days that have tasks (clicking a day shows that day's tasks below the calendar), quick add, and three task actions: complete, postpone to tomorrow, and open in Todoist. It does not include a full window, a full calendar view, project navigation, task deletion, label filters, multiple accounts, OAuth, or a local database competing with Todoist as the source of truth. The panel follows the JustNotes visual language in a dark theme only (no light theme in v1), with a single orange accent used sparingly; task priority is visible without relying on colour alone."

## 3. Items that remain open decisions (pending Ivan)
- D3: UI framework choice (Slint vs. native Windows) in Phase F1
- D7: Packaging format and license in Phase F7
- D4: Authentication validation in Phase F1

## 4. Recommendation
Approved by Ivan on 2027-01-01 with the mini monthly calendar as the only addition. Everything else stays out of scope until daily use justifies it.

---
*Approved in F0 (2027-01-01). Visual direction (mock-up) is deferred and does not block F1.*
## Addendum — 2027-01-02

F1 decisions are closed (Win32 native, personal token, gitflow/CI/TDD;
see DECISIONS.md D3, D4, D8). F3, F4 and F5 are implemented and merged
into `develop` (PR #3), verified with the author's real account. One
scope addition approved by Ivan on 2027-01-02: a small read-only task
detail view (name and description, no editing), to be built in F6.
Quick-add date behaviour is recorded in DECISIONS.md D10.
