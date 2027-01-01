# Todoist API v1 verification (F1)

Verified 2027-01-01 against a throwaway test account (no relation to the
developer's real account), using `POST /api/v1/sync` and the REST task
endpoints. Test tasks were created, completed, postponed and deleted.

## Findings

- **Full sync**: `POST /sync` with `sync_token=*` returns 200 with
  `items`, `projects`, `user`, `sync_token`, `full_sync`,
  `full_sync_date_utc`, `sync_status`, `temp_id_mapping`.
- **Incremental sync**: reusing the returned `sync_token` with no changes
  returns 200, zero items and `full_sync=false`. The design assumption
  (incremental sync, full only on first run or token invalidation) holds.
- **Floating date**: creating with `due_date=YYYY-MM-DD` yields
  `due.date` as a plain date, `timezone=null`, `is_recurring=false`.
- **Date-time**: creating with `due_datetime` yields `due.date` as a naive
  local datetime (`YYYY-MM-DDTHH:MM:SS`), `timezone=null`. Blink must treat
  it as local wall-clock time.
- **Quick add**: `POST /tasks/quick` parses Spanish input
  ("mañana a las 9 p1") correctly: content stripped of tokens,
  `priority=4` (p1 maps to API priority 4), due returned in UTC
  (`...Z`) with `timezone=Europe/Madrid`. Note the difference: quick-add
  datetimes come back timezone-aware in UTC, plain creates come back naive.
  Normalise both to local date + optional local time in blink-core.
- **Priorities**: API 4 = p1 (highest), 3 = p2, 2 = p3, 1 = p4/normal.
  Matches the `Priority` mapping already in blink-core (only 4 shows a dot).
- **Completing a normal task**: `POST /tasks/{id}/close` returns 204;
  the task then has `checked=true` and `completed_at` in UTC.
- **Completing a recurring task**: close returns 204, `checked` stays
  `false` and `due.date` advances to the next occurrence. Blink must not
  remove a recurring task from the list on completion; it should re-sync
  and show the new date.
- **Postpone**: updating `due_date` to tomorrow works via
  `POST /tasks/{id}`; note it drops any time component (due becomes a
  floating date). Decide in F5 whether postponing a timed task keeps the
  time (send `due_datetime` instead).
- **Rate limits**: no rate-limit headers on a plain `GET /tasks`.
  Keep request volume modest anyway (sync on open + on action, no polling).
- **Delete**: `DELETE /tasks/{id}` returns 204 (not used in v1 scope).

## Consequences for F3

- Sync engine: full sync once, then incremental with stored `sync_token`;
  persist the token with the cache.
- Date model: floating date, naive local datetime, and UTC datetime with
  timezone all occur; normalise at the API boundary.
- Completion is optimistic only for non-recurring tasks; recurring tasks
  need the server response (or a follow-up sync) to show the next date.
