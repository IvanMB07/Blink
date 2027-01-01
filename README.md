# Todoist Desktop

A lightweight, minimal desktop client for Todoist on Windows, built with Rust.

Todoist Desktop is intended to provide a quick overview of daily and upcoming tasks, with a small set of everyday task-management actions. It is a companion to Todoist, not a replacement for the official application.

> **Status:** Planning and requirements definition. No application implementation has started.

## Goals

- See what needs to be done today at a glance.
- Review upcoming tasks and plan across days.
- Access a calendar and a chronological daily agenda.
- Perform common task actions without opening the official Todoist app.
- Use either a full application window or a compact desktop window.
- Keep Todoist as the source of truth for task data.

## Planned experience

- **Full window:** navigation, planning views, project access and task details.
- **Compact window:** a reduced view for checking the plan quickly.
- **Task detail panel:** inspect and edit the selected task without cluttering the main list.
- **Windows integration:** system-tray access and optional startup behaviour.

## Technology direction

- Language: Rust.
- Platform: Windows 10/11.
- Data source: Todoist API.
- UI framework: to be evaluated and selected during technical design.

## Documentation

The initial product specification is maintained in [docs/PROJECT-SPECIFICATION.md](docs/PROJECT-SPECIFICATION.md).

## Project status

This repository currently contains planning documentation only. The architecture, UI framework, API integration details and implementation plan must be validated before development begins.

## Independence

Todoist Desktop is an independent, unofficial project. It is not affiliated with, endorsed by or maintained by Doist. Todoist is a trademark of its respective owner.
