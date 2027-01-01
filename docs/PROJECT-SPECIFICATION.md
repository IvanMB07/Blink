# Blink — Project Specification

- **Document status:** Draft 0.2 — **Baseline confirmed for F0**.
- **Project status:** Requirements and technical discovery
- **Target platform:** Windows 10 and Windows 11
- **Implementation language:** Rust
- **Data provider:** Todoist API v1

> Draft 0.1 described a full desktop client with a main window, calendar and
> project navigation. Draft 0.2 replaces that concept: the product, Blink, is a
> resident tray widget. Anything not listed here is out of scope until real
> use justifies it.

## 1. Product overview

A small resident application that lives in the Windows system tray. Clicking
the tray icon or pressing a global hotkey opens a compact popover panel,
similar in spirit to the iPhone Todoist widget: today's tasks at a glance,
the next few days one tab away, and a handful of quick actions. Pressing
`Esc`, clicking outside or pressing the hotkey again hides the panel. There
is no taskbar window and no full application window.

Todoist remains the authoritative source of task data. The widget is a fast
glance-and-act surface, not a task manager.

## 2. Product principles

1. **Glance first.** The panel answers "what do I have today?" immediately,
   from cache, without waiting for the network.
2. **Only what is used.** Every feature must earn its place through daily
   use. Unused features are not built "just in case".
3. **Resident and invisible.** Near-zero idle cost; it should be forgotten
   until the hotkey is pressed.
4. **Desktop-native character.** It should feel at home on Windows, following
   the minimal design language of JustNotes, not like a web page in a frame.
5. **Todoist remains authoritative.** Local data is a cache. A change is only
   shown as done once Todoist confirms it, or is clearly marked pending.
6. **One surface.** A single popover panel. No second window, no modes.

## 3. Target user and primary use cases

The initial target is a single user connecting their own Todoist account.

Primary use cases:

- Press the hotkey and see today's outstanding tasks, including what is
  overdue.
- Complete a task without opening Todoist.
- Add a task quickly, with natural-language date parsing where the API
  supports it.
- Postpone a task to tomorrow in one action.
- Check the next few days grouped by date.
- Jump from a task into Todoist for anything beyond a quick action.

Team collaboration, multi-account workflows and analytics are out of scope.

## 4. Product experience

### 4.1 Tray presence and popover behaviour

- A system-tray icon is the application's permanent presence.
- Left-click on the icon, or the global hotkey, toggles the popover panel.
- The panel anchors near the tray / taskbar corner and must behave correctly
  with the taskbar on any edge and on multi-monitor setups.
- `Esc`, clicking outside the panel, or pressing the hotkey again hides it.
- The panel does not appear in the taskbar or Alt+Tab.
- Right-click on the tray icon offers a minimal menu: open, refresh,
  settings, quit.

### 4.2 Panel layout

- **Header:** current date and a compact sync state indicator.
- **Tabs:** `Today` and `Upcoming`. No other views.
- **Today:** overdue tasks in their own clearly labelled group, then today's
  tasks ordered by time (tasks without a time grouped separately), with
  priority shown without relying on colour alone.
- **Upcoming:** future tasks grouped by day for the next few days.
- **Quick add:** a single input at the top or bottom of the panel.
- **Task row actions:** complete, postpone to tomorrow, open in Todoist.
  Nothing else until use proves a need.

Exact dimensions, typography and spacing are design decisions for Phase 0,
using JustNotes as the visual reference: minimal, clean, subtle separators,
limited colour used only for meaningful states.

### 4.3 Settings

Settings are kept to the minimum and may start as a small separate window or
a section of the panel:

- Todoist account connection.
- Global hotkey.
- Launch at Windows startup (optional, off by default).
- Theme: dark only in v1 (Ivan, 2027-01-01). No light theme and no
  following the Windows theme.

## 5. Functional requirements

| ID | Requirement | Phase |
|---|---|---|
| FR-001 | Tray icon toggles the popover panel; panel hides on `Esc`, outside click or hotkey. | F2 |
| FR-002 | Configurable global hotkey toggles the panel from any application. | F2 |
| FR-003 | Optional launch at Windows startup. | F2 |
| FR-004 | Secure storage of the Todoist credential; never in plaintext config or logs. | F2 |
| FR-010 | Incremental sync with the Todoist API v1 (`sync_token`), with a local cache for instant opening. | F3 |
| FR-011 | Today view: overdue group separate from today's tasks; time and priority visible. | F4 |
| FR-012 | Complete a task, including correct handling of recurring tasks. | F4 |
| FR-013 | Empty, loading, offline/stale and error states are explicit and honest. | F4 |
| FR-020 | Quick add of a task from the panel. | F5 |
| FR-021 | Postpone a task to tomorrow in one action. | F5 |
| FR-022 | Upcoming view grouped by day. | F5 |
| FR-023 | Open a task in Todoist from the panel. | F5 |
| FR-024 | Mini monthly calendar in the panel: dot on days with tasks; clicking a day shows that day's tasks below the calendar. | F5 |
| FR-030 | Correct panel placement for taskbar position, DPI scaling and multiple monitors. | F6 |
| FR-031 | Keyboard navigation for the common actions, with visible focus. | F6 |

Manual and automatic refresh are part of FR-010: sync on panel open and
periodically while resident, respecting API rate limits, with the last
successful sync visible in the header.

## 6. Non-functional requirements

### 6.1 Performance and resource use

Targets to validate in the Phase 1 spike and Phase 7 dogfooding; they are
goals, not yet measurements:

- Idle memory in the same order as other resident utilities of the author
  (Stemal idles at roughly 13 MB): aim below 40 MB, hard ceiling to be set
  after the spike.
- Panel visible in under 100 ms from hotkey press, rendered from cache.
- Effectively zero idle CPU; no busy polling.
- The UI never blocks on network requests.

### 6.2 Reliability and data consistency

- Todoist is the source of truth; the cache may be stale and must say so when
  sync fails.
- Failed writes are reported; the UI must not imply success before the API
  confirms it.
- Changes made in Todoist or another client are reconciled on the next sync.
- Recurring tasks, floating dates vs datetimes, time zones and priority
  mapping are explicitly tested against the API in Phase 1, not assumed.

### 6.3 Security and privacy

- The Todoist credential is stored in Windows secure credential storage,
  never in source code, logs or plaintext files.
- All communication with Todoist uses HTTPS.
- Logs avoid task content and credentials.
- Authentication starts with a personal API token for the author's own use.
  OAuth is required before distributing the app to other users; that decision
  is recorded in [DECISIONS.md](DECISIONS.md).

### 6.4 Accessibility and usability

- Keyboard operation for opening, completing and adding tasks.
- Priority and overdue state are never communicated by colour alone.
- Windows text and display scaling are respected.

## 7. Data and synchronization model

1. On startup, load the local cache so the first panel open is instant.
2. Sync incrementally with the Todoist API v1 using the stored `sync_token`;
   a full sync only happens on first run or when the token is invalidated.
3. Sync again when the panel opens if the data is older than a short
   threshold, and periodically while resident at a conservative interval.
4. Apply task actions through the API and reflect them as successful only
   after confirmation; on failure, revert the row and show the error.
5. Handle rate limiting, connectivity loss and authentication errors with
   visible, honest states.

The cache storage technology is an open decision for Phase 3; it must stay
small and simple.

## 8. Delivery phases

Phases F0–F7 are defined with checklists in [ROADMAP.md](ROADMAP.md) and
mirrored as cards in OpenBoard (see [OPENBOARD.md](OPENBOARD.md)). In short:
definition, technical spike, resident core, synchronization, usable widget,
quick actions, Windows polish, and real-world use plus release.

## 9. Out of scope

Unless daily use later justifies it, the product will not implement:

- A full application window or a replacement for Todoist.
- Full calendar or agenda views (the mini monthly calendar of FR-024 is in scope), project/section/label navigation or filtering.
- Task detail editing beyond quick add and postpone.
- Task deletion, multi-select, drag-and-drop, configurable sorting/grouping.
- Comments, attachments, activity feeds, karma or analytics.
- Multiple accounts, team features, mobile clients or cross-platform support.
- A local task database competing with Todoist as the source of truth.

## 10. Acceptance criteria for the first usable release

- The panel opens from tray and hotkey, instantly, showing cached data.
- Today and Upcoming reflect the connected Todoist account after sync.
- Completing, adding and postponing tasks is reflected in Todoist.
- Network failures and rejected changes are visible, never silent.
- Idle resource use is measured and within the ceiling set after the spike.
- The author uses it daily for at least a week without needing to open
  Todoist for the covered actions.

## 11. Baseline confirmation (F0)

Specification draft 0.2 is confirmed as the working baseline for F0.  
Minor ambiguities noted for future clarification (not blocking F0):

1. **Sync threshold:** §7 mentions "older than a short threshold" — exact interval to be set after Phase 1 spike.
2. **Cache technology:** §7 states storage technology is an "open decision" — will be chosen in Phase 3.
3. **Theme details:** Dark palette derivation from the JustNotes family is defined in the F0 mock-up (`docs/mockups/popover.html`), approved by Ivan on 2027-01-01; exact spacing and typography follow that mock-up.

## 11. Project independence

This is an independent, unofficial project. It is not developed, affiliated
with, endorsed by or maintained by Doist. Todoist and related product names
are trademarks of their respective owners. The product name, Blink, does not use
the Todoist trademark.
