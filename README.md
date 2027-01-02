# Blink

Your Todoist day, in a blink, from the Windows tray.

A lightweight, resident Todoist widget for Windows, built with Rust. It lives
in the system tray and opens as a small popover panel — click the tray icon or
press a global hotkey, glance at today, complete or add a task, and it
disappears again. Think of the iPhone Todoist widget, but on the Windows
desktop.

It is a companion to Todoist, not a replacement for the official application.
Todoist remains the source of truth for all task data.

> **Status:** Functional widget in daily use by the author (2027-01-02).
> Resident core, Todoist sync, Today/Upcoming/calendar views and quick
> actions are implemented and merged into `develop`. Remaining work is
> Windows polish (F6) and release preparation (F7); see docs/ROADMAP.md.

## What it does

- Opens instantly from the system tray or a configurable global hotkey.
- Shows today's tasks at a glance, with overdue tasks kept clearly separate.
- Shows upcoming tasks grouped by day.
- Completes tasks, adds new ones quickly and postpones a task to tomorrow.
- Opens a task in Todoist when more than a glance is needed.
- Stays resident with minimal memory and CPU use.

## What it deliberately does not do

No full application window, no full calendar, no project navigation, no task
editing, no deletion, no multi-select and no drag-and-drop. A mini monthly
calendar with task dots is included; a small read-only task detail view
(name and description) is planned for F6. Features are
only added when real daily use proves they are missed, not in advance.

## Technology direction

- Language: Rust.
- Platform: Windows 10/11.
- Data source: Todoist API v1, using incremental sync.
- UI: native Win32 via the `windows` crate, Direct2D/DirectWrite rendering
  (DECISIONS.md D3). Dark theme only.

## Documentation

- [docs/PROJECT-SPECIFICATION.md](docs/PROJECT-SPECIFICATION.md) — product
  specification, scope and requirements.
- [docs/ROADMAP.md](docs/ROADMAP.md) — delivery phases F0–F7 with checklists;
  the source of truth mirrored in OpenBoard.
- [docs/DECISIONS.md](docs/DECISIONS.md) — open decisions and their options.
- [docs/OPENBOARD.md](docs/OPENBOARD.md) — how the OpenBoard board is created
  and kept in sync with the roadmap.

## Independence

This is an independent, unofficial project. It is not affiliated with,
endorsed by or maintained by Doist. Todoist is a trademark of its respective
owner.
