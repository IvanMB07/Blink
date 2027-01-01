# Todoist Widget for Windows

> **Working title.** The final name has not been chosen yet; see
> [docs/DECISIONS.md](docs/DECISIONS.md). The repository will be renamed once
> the name is decided.

A lightweight, resident Todoist widget for Windows, built with Rust. It lives
in the system tray and opens as a small popover panel — click the tray icon or
press a global hotkey, glance at today, complete or add a task, and it
disappears again. Think of the iPhone Todoist widget, but on the Windows
desktop.

It is a companion to Todoist, not a replacement for the official application.
Todoist remains the source of truth for all task data.

> **Status:** Planning and requirements definition. No application
> implementation has started.

## What it does

- Opens instantly from the system tray or a configurable global hotkey.
- Shows today's tasks at a glance, with overdue tasks kept clearly separate.
- Shows upcoming tasks grouped by day.
- Completes tasks, adds new ones quickly and postpones a task to tomorrow.
- Opens a task in Todoist when more than a glance is needed.
- Stays resident with minimal memory and CPU use.

## What it deliberately does not do

No full application window, no calendar view, no project navigation, no task
detail panel, no deletion, no multi-select and no drag-and-drop. Features are
only added when real daily use proves they are missed, not in advance.

## Technology direction

- Language: Rust.
- Platform: Windows 10/11.
- Data source: Todoist API v1, using incremental sync.
- UI framework: to be selected in Phase 1 by a measured spike
  (Slint vs native Windows UI).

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
