# OpenBoard setup

The project is tracked in OpenBoard, as Luma was: one card per phase, with
the phase checklist inside the card. [ROADMAP.md](ROADMAP.md) is the source
of truth; the board mirrors it.

## Board structure

- **Board name:** the final product name once chosen in F0; until then,
  `Todoist Widget (working title)`.
- **Columns:** `To Do`, `In Progress`, `Done`.
- **Cards:** one per phase, titled exactly as in the roadmap:
  `F0 — Definition`, `F1 — Technical spike`, `F2 — Resident core`,
  `F3 — Synchronization`, `F4 — Usable widget`, `F5 — Quick actions`,
  `F6 — Windows polish`, `F7 — Real use and release`.
- Each card contains its phase checklist from ROADMAP.md as tasks.
- All cards start in `To Do`, except F0, which starts in `In Progress`.

## Working rules

- A session working on a phase moves only that phase's card: to
  `In Progress` when it starts, and to `Done` only after the checklist items
  are verified, not merely implemented.
- Checklist items are ticked as they are verified.
- If scope changes, ROADMAP.md is edited first and the board is updated to
  match; the board never diverges silently from the roadmap.
- The session summary for review includes one line stating the OpenBoard
  state of its card.

## Prompt for the OpenCode session that creates the board

Paste this into an OpenCode session with the OpenBoard MCP connected, from
the repository folder:

```text
Create the OpenBoard board for this project following docs/OPENBOARD.md and
docs/ROADMAP.md in this repository.

1. Discover the real OpenBoard MCP tools available to you; do not invent
   tool names. If the MCP is not available or anything is ambiguous, stop
   and ask me.
2. Create the board with columns To Do, In Progress and Done.
3. Create one card per phase (F0 to F7) with the exact titles from
   docs/OPENBOARD.md, and add each phase checklist from docs/ROADMAP.md as
   tasks inside its card.
4. Leave F0 in In Progress and every other card in To Do.
5. Do not modify any repository files.
6. Report back: board name, card IDs, column of each card and task count
   per card, so it can be verified against docs/ROADMAP.md.
```
