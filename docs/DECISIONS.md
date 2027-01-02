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

- **Status:** Decided, 2027-01-01: **native Windows UI (Win32) via the
  `windows` crate**, as in JustNotes. Decided by study, not by building two
  throwaway prototypes: Ivan judged that a waste of time for a decision the
  evidence already settles.
- Idle RAM decides: a resident tray widget lives all day in the tray.
  Win32 residents in the author's own family (Stemal, JustNotes) sit around
  13 MB; a Slint desktop app with a graphics renderer sits in the tens of
  MB (Slint's own comparison example reports 73 MiB on macOS).
- Licence: Slint is GPLv3 or royalty-free with mandatory attribution on
  desktop. Not a blocker, but Win32 carries no such obligation.
- The panel is fully custom-drawn either way (approved sketch, dark theme,
  hover actions), so Slint's declarative advantage is small here, and tray,
  global hotkey and popover behaviour (Esc, outside click, no Alt+Tab)
  would be Win32 code regardless.
- The author already has the Win32 patterns from JustNotes and Stemal.
- egui was never a candidate: its look is not native and tray/multi-window
  behaviour would need extra work.
- Idle RAM and panel-open latency are still measured on the real app in
  F2/F6 against the targets in the specification.

## D4 — Authentication

- **Status:** Decided, 2027-01-01: personal token for v1.
- v1 for the author's own use: personal API token stored in Windows secure
  credential storage.
- Before any distribution to other users: OAuth 2.0 with the minimum scopes,
  which needs an app registration and a redirect flow suitable for a desktop
  app. A client secret must never be embedded in the binary.

## D5 — Synchronization strategy

- **Status:** Decided and implemented in F3 (2027-01-02). HTTP via `ureq`
  with rustls/webpki roots (native-tls/Schannel failed on the author's PC);
  local JSON cache in `%APPDATA%\Blink\cache.json`, atomic write, no token
  stored; errors classified (offline, TLS, timeout, invalid token, HTTP)
  and logged to `blink.log` without task data.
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
- Installer vs portable executable; licence choice sits with the author's
  other projects (Stemal is GPL-3.0).

## D8 — Gitflow, CI/CD and TDD

- **Status:** Decided, 2027-01-01.
- Simple gitflow: `main` stable, `develop` integration, `feature/*` per
  phase, `hotfix/*` only when needed. F0 merges to `main`; `develop` is
  created from `main`.
- CI/CD modelled on JustNotes (`ci.yml` + `release.yml`): tests and clippy
  on push/PR, release build on tag. Everything runs in the repo.
- TDD as in the author's other projects: tests first for logic (sync,
  Today/Upcoming grouping, calendar); the UI is verified visually against
  the approved mock-up.

## D9 — F2 resident core decisions

- **Status:** Decided, 2027-01-01.
- Order of work: repository foundations, minimal resident (tray, single
  instance, empty panel), panel face with fake data from the sketch,
  configurable hotkey, credentials, minimal settings and startup.
- Crate layout: `blink-core` for pure, testable logic (grouping, calendar,
  priorities) and `blink` for the Win32 shell. TDD on the logic; the UI is
  verified visually against the approved mock-up.
- The panel shows fake data during F2 so the Win32 drawing is validated
  against the sketch before real data arrives in F3/F4.
- Settings live as another view inside the panel, not a separate window.
- **The panel opens centred on screen and cannot be moved by default.**
  The product idea is see it, act, close it; it is not a window to arrange.
  (Supersedes the earlier tray-anchored placement; multi-monitor and
  taskbar-position handling in F6 now means choosing which screen to
  centre on.)
- DPI awareness is done properly from the start, not deferred to F6.
- The Todoist token is pasted in settings, with a link to where to get it,
  and stored in Windows secure credential storage; never in a plain-text
  config file.

## D10 — Quick-add date behaviour

- **Status:** Decided by Ivan, 2027-01-02; implementation pending in F6.
- A task added from the panel is for **today** by default. That is the
  point of the widget: capture something for today in one glance, the way
  the phone widget is used. Day-to-day Todoist management happens with
  Muse or ChatGPT, not in Blink.
- If the text carries an explicit date («mañana», «lunes 10:00»), that
  date wins.
- The current substring heuristic (`quick_add_has_date`, e.g. matching
  «mar» inside «llamar» or «marcar») is wrong and must be replaced with
  word-boundary matching before F5 is considered formally closed.
