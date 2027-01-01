# Decisions

Open decisions and, once taken, the reasoning behind them. A decision is only
closed here when it has been validated, not merely preferred.

## D1 — Product name

- **Status:** Decided, 2027-01-01: **Blink**.
- One English word in the style of Asoma/Vistazo: a blink is the quick glance
  the widget is built for — open, see the day, gone.
- Rejected along the way: "Todoist Desktop" (sounds official, uses the
  trademark), compound names such as TrayPeek/DayPeek (the author wanted a
  single word), Peeklist and DayPeek (existing apps), Glance/Glimpse/Peek
  (existing Windows tray/widget apps).
- The repository and local folder are renamed to Blink to match.

## D2 — Product shape

- **Status:** Decided, 2027-01-01.
- Resident tray widget with a popover panel, opened from the tray icon or a
  global hotkey, in the spirit of the iPhone Todoist widget.
- No full window, full calendar view, project navigation or detail panel. (Mini monthly calendar added to v1 scope by Ivan, 2027-01-01.) Features are
  added only when daily use proves they are missed.

## D3 — UI framework

- **Status:** Open (Phase F1 spike).
- Candidates: **Slint** (declarative, Fluent styling, tray support, stable
  1.x API; licence is GPLv3 / royalty-free / paid, not MIT/Apache) vs
  **native Windows UI** via the `windows` crate (lightest and most native,
  in line with JustNotes, but more manual work for panel layout).
- egui is not a candidate: its look is not native and tray/multi-window
  behaviour would need extra work.
- Decision criteria, measured on the author's machine: idle RAM, panel-open
  latency, binary size, effort to match the F0 mock-up, licence fit.

## D4 — Authentication

- **Status:** Open (validate in Phase F1).
- v1 for the author's own use: personal API token stored in Windows secure
  credential storage.
- Before any distribution to other users: OAuth 2.0 with the minimum scopes,
  which needs an app registration and a redirect flow suitable for a desktop
  app. A client secret must never be embedded in the binary.

## D5 — Synchronization strategy

- **Status:** Direction decided; details in Phase F3.
- Todoist API v1 incremental sync with a persisted `sync_token`; full sync
  only on first run or token invalidation. The legacy REST v2 and Sync v9
  APIs were shut down in February 2026 and must not be used.
- Cache renders instantly on open; sync on open when stale and periodically
  while resident, respecting rate limits.

## D6 — Default global hotkey

- **Status:** Decided (2027-01-01).
- Evaluated options:
  - **Ctrl+Alt+B**: Low conflict, mnemonic (B = Blink), does not conflict with Ivan's Alt+Space app launcher.
  - **Ctrl+Shift+B**: Medium conflict with VS Code (sidebar shortcut).
  - **Ctrl+Alt+Space**: High conflict — Ivan uses Alt+Space as app launcher.
  - **Win+Shift+B**: Native Windows display troubleshooting command, shows brief notification.
- **Recommendation:** **Ctrl+Alt+B** — mnemonic, does not conflict with system shortcuts or Ivan's launcher, and the B key naturally associates with the product name.
- **Decision:** **Ctrl+Alt+B**, confirmed by Ivan on 2027-01-01. Configurable in settings (F2).

## D7 — Packaging and licence

- **Status:** Open (Phase F7).
- Installer vs portable executable; licence choice interacts with D3
  (Slint's licence terms) and with the author's other projects
  (Stemal is GPL-3.0).
