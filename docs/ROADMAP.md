# Roadmap

Delivery phases for Blink, the Todoist tray widget for Windows. Each phase is one card in
OpenBoard with the checklist below; this file is the source of truth and the
board mirrors it (see [OPENBOARD.md](OPENBOARD.md)).

Working rules, as in Luma:

- A phase moves to **In Progress** when work on it starts, and to **Done**
  only after its checklist is verified, not merely implemented.
- Each work session moves only its own phase card.
- Scope changes are edited here first, then reflected on the board.
- Features not in a phase are not built. If daily use proves a need, it is
  added to a phase or to the backlog below, explicitly.

## F0 — Definition

Close the product definition before any code.

- [x] Choose the final name: **Blink** (2027-01-01). Rename the repo to match.
- [x] Freeze the scope: Today, Upcoming, mini monthly calendar, complete,
      quick add, postpone, open in Todoist. Nothing else in v1.
      (Approved by Ivan, 2027-01-01.)
- [x] Mock-up of the popover panel (Today, Upcoming, Calendar,
      empty/offline), following the JustNotes design language.
      Visual direction approved by Ivan from a sketch (2027-01-01):
      dark theme only in v1, task actions on row hover/selection,
      priority without red, discreet sync indicator.
- [x] Decide the default global hotkey: **Ctrl+Alt+B** (2027-01-01).
- [x] Confirm the specification draft 0.2 as the working baseline.

## F1 — Decisions and API verification

Short phase. No throwaway prototypes: Ivan judged building two spikes a
waste of time for decisions the evidence already settles (2027-01-01).
Repository foundations (gitflow, CI/CD, TDD) start F2 instead of padding
this phase.

- [x] Decide the UI framework by study: native Win32 via the `windows`
      crate, as in JustNotes (DECISIONS.md D3, 2027-01-01).
- [x] Decide authentication for v1: personal token in Windows secure
      credential storage; OAuth only before any public distribution
      (DECISIONS.md D4, 2027-01-01).
- [x] Verify Todoist API v1 against a test account: incremental sync with
      `sync_token`, completing recurring tasks, floating dates vs datetimes,
      time zones, priority mapping, quick-add parsing, rate limits.
      Record findings in `docs/api-verification.md`.

## F2 — Resident core

Repository foundations first, then the application shell, without task
data yet.

- [x] Gitflow: merge F0 to `main`, create `develop`, work in `feature/*`
      branches, `hotfix/*` only when needed (DECISIONS.md D8).
- [x] CI/CD modelled on JustNotes: tests and clippy on push/PR, release
      build on tag, all in the repo.
- [x] TDD conventions in place: tests first for logic, UI verified
      visually against the approved mock-up.
- [x] Tray icon with context menu (open, refresh, settings, quit).
- [x] Popover panel: opens centred on screen, not movable by default;
      show/hide from tray and hotkey, `Esc` and outside click to hide,
      no taskbar or Alt+Tab presence. DPI-aware from the start.
- [x] Configurable global hotkey with conflict handling.
- [x] Optional launch at Windows startup.
- [x] Credential storage in Windows secure storage; connect-account flow.
- [x] Minimal settings surface (account, hotkey, startup).

## F3 — Synchronization

Data layer against the Todoist API v1.

- [x] Full sync on first run; incremental sync with persisted `sync_token`.
- [x] Local cache so the panel renders instantly on open.
- [x] Sync triggers: on open when stale, periodic while resident, manual.
- [x] Data model for Today (overdue separate) and Upcoming (grouped by day),
      with correct date/time-zone handling.
- [x] Error handling: offline, rate limit, invalid credential; stale state
      is visible in the UI.
- [x] Write path with confirmation and rollback on failure.

## F4 — Usable widget

First version worth using every day.

- [x] Today view: overdue group, today's tasks by time, priority visible
      without colour alone.
- [x] Complete a task from the panel, recurring tasks included.
- [x] Empty, loading, offline/stale and error states.
- [x] Visual design applied from the F0 mock-up (JustNotes language).
- [x] Header with date and last successful sync.

## F5 — Quick actions

- [x] Quick add input with natural-language parsing where supported.
- [x] Postpone a task to tomorrow in one action.
- [x] Upcoming view grouped by day.
- [x] Open a task in Todoist from the panel.
- [x] Mini monthly calendar with task dots; click a day to see its tasks.

## F6 — Windows polish

Implemented and verified with the author's real account on 2027-01-02:
F3, F4 and F5 above. Known caveats carried into F6: priority is shown by
an orange dot only (colour alone), and quick-add date detection must be
reworked (see DECISIONS.md D10).

- [ ] Read-only task detail view: click a task to see name, description,
      date and priority, with complete, postpone and open in Todoist
      actions. No editing. (Added 2027-01-02 at the author's request.)
- [ ] Quick-add: stop guessing dates from substrings; a task added from
      the panel is for today unless the text carries an explicit date
      (DECISIONS.md D10).

- [ ] Panel placement for every taskbar position and multi-monitor setups.
- [ ] DPI and text scaling. (Dark theme only in v1; no light theme.)
- [ ] Keyboard navigation with visible focus for common actions.
- [ ] Focus behaviour: panel takes focus on open, returns it on hide.
- [ ] Idle CPU and memory re-measured; no busy polling.

## F7 — Real use and release

- [ ] One week of daily use by the author; log every time Todoist had to be
      opened for something the widget should cover.
- [ ] Fix what the week of use reveals; explicitly reject the rest.
- [ ] Final RAM/latency measurements against the F1 targets.
- [ ] Packaging: installer or portable build, decided in DECISIONS.md.
- [ ] README with screenshots, licence chosen, repository renamed if pending.

## Backlog (only if real use demands it)

- Edit title/date/priority from the panel.
- Filter by project or label.
- Delete a task.
- Notifications for tasks due soon.
- OAuth for distribution to other users.
