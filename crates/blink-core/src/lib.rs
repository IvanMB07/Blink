//! Blink pure logic. No Windows, no network, no clock access: every
//! function takes "today" as a parameter so it is fully testable (TDD,
//! docs/DECISIONS.md D8/D9). The Win32 shell in the `blink` crate renders
//! what this crate computes.

mod hotkey;
pub use hotkey::Hotkey;

use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// A calendar date, proleptic Gregorian. Deliberately tiny: the shell
/// converts to/from Win32 `SYSTEMTIME`, the API layer to/from Todoist
/// strings. Ordering is chronological.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32, // 1..=12
    pub day: u32,   // 1..=31
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01 (Howard Hinnant's algorithm).
    pub fn to_days(self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = ((self.month + 9) % 12) as i64;
        let doy = (153 * mp + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = if month <= 2 { y + 1 } else { y } as i32;
        Self { year, month, day }
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days(self.to_days() + days)
    }

    /// Weekday, Monday = 0 .. Sunday = 6. 1970-01-01 was a Thursday.
    pub fn weekday_mon0(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    /// Parses a strict `YYYY-MM-DD` date, rejecting impossible dates.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let year = text[0..4].parse().ok()?;
        let month = text[5..7].parse().ok()?;
        let day = text[8..10].parse().ok()?;
        let date = Self::new(year, month, day);
        (date.month == month && date.day == day && (1..=12).contains(&month))
            .then_some(date)
            .filter(|d| Self::from_days(d.to_days()) == *d)
    }

    pub fn format(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A task due value already normalised to the user's local calendar:
/// a local date and, when the task has one, local minutes since midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    pub date: Date,
    pub minutes: Option<u16>,
}

fn parse_clock(text: &str) -> Option<(u16, u16, u16)> {
    let mut parts = text.split(':');
    let hour: u16 = parts.next()?.parse().ok()?;
    let minute: u16 = parts.next()?.parse().ok()?;
    let second: u16 = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() || hour >= 24 || minute >= 60 || second >= 60 {
        return None;
    }
    Some((hour, minute, second))
}

/// Parses an ISO-8601 instant (`...Z` or with `+HH:MM` / `-HH:MM` offset)
/// into Unix seconds. Seconds are truncated to whole seconds.
pub fn parse_iso_instant(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date_part, rest) = text.split_once('T').or_else(|| text.split_once(' '))?;
    let date = Date::parse(date_part)?;
    let (clock_part, offset_secs) = if let Some(clock) = rest.strip_suffix('Z') {
        (clock, 0i64)
    } else if let Some((clock, sign, off)) = split_offset(rest) {
        let (oh, om) = off.split_once(':')?;
        let oh: i64 = oh.parse().ok()?;
        let om: i64 = om.parse().ok()?;
        let delta = oh * 3600 + om * 60;
        if sign == '+' {
            (clock, delta)
        } else {
            (clock, -delta)
        }
    } else {
        // Naive local datetime: no offset, not an instant.
        return None;
    };
    // Ignore fractional seconds, keep HH:MM:SS.
    let clock = clock_part.split('.').next()?;
    let (h, m, s) = parse_clock(clock)?;
    Some(
        date.to_days() * 86_400 + i64::from(h) * 3600 + i64::from(m) * 60 + i64::from(s)
            - offset_secs,
    )
}

fn split_offset(rest: &str) -> Option<(&str, char, &str)> {
    let idx = rest.rfind(['+', '-'])?;
    let sign = rest[idx..].chars().next()?;
    Some((&rest[..idx], sign, &rest[idx + 1..]))
}

/// Normalises any Todoist `due.date` form (floating date, naive local
/// datetime, or UTC/offset instant such as quick-add) to a local `Due`.
/// `utc_to_local` maps Unix seconds to local `(Date, minutes)`; the shell
/// supplies Windows' own time-zone conversion and tests a deterministic one.
pub fn normalize_due(raw: &str, utc_to_local: &dyn Fn(i64) -> (Date, u16)) -> Option<Due> {
    let text = raw.trim();
    if let Some(date) = Date::parse(text) {
        return Some(Due {
            date,
            minutes: None,
        });
    }
    if let Some(instant) = parse_iso_instant(text) {
        let (date, minutes) = utc_to_local(instant);
        return Some(Due {
            date,
            minutes: Some(minutes),
        });
    }
    let (date_part, rest) = text.split_once('T').or_else(|| text.split_once(' '))?;
    let date = Date::parse(date_part)?;
    let clock = rest.split('.').next()?;
    let (h, m, _) = parse_clock(clock)?;
    Some(Due {
        date,
        minutes: Some((h * 60 + m).min(23 * 60 + 59)),
    })
}

/// Naive local datetime string accepted by Todoist for `due_datetime`.
pub fn format_naive_datetime(date: Date, minutes: u16) -> String {
    format!(
        "{}T{:02}:{:02}:00",
        date.format(),
        minutes / 60,
        minutes % 60
    )
}

/// Task priority as shown in the panel. Todoist API values are 1 (normal)
/// to 4 (highest); only `High` gets the orange dot in the UI (approved
/// sketch, 2027-01-01: no red, no grey dots on normal tasks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Normal,
    Medium,
    High,
}

impl Priority {
    pub fn from_todoist(value: u8) -> Self {
        match value {
            4 => Priority::High,
            3 => Priority::Medium,
            _ => Priority::Normal,
        }
    }

    pub fn shows_dot(self) -> bool {
        self == Priority::High
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub due: Option<Date>,
    /// Minutes since midnight, when the task has a time.
    pub due_minutes: Option<u16>,
    pub priority: Priority,
    pub completed: bool,
    /// Todoist recurring tasks advance their date on completion instead of
    /// disappearing.
    pub recurring: bool,
}

/// Today view: overdue tasks in their own group, then today's.
/// Tasks without a date and future tasks are not shown here.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TodayView<'a> {
    pub overdue: Vec<&'a Task>,
    pub today: Vec<&'a Task>,
}

fn by_time_then_title(tasks: &mut Vec<&Task>) {
    tasks.sort_by(|a, b| {
        a.due
            .cmp(&b.due)
            .then(
                a.due_minutes
                    .unwrap_or(u16::MAX)
                    .cmp(&b.due_minutes.unwrap_or(u16::MAX)),
            )
            .then(a.title.cmp(&b.title))
    });
}

pub fn today_view(tasks: &[Task], today: Date) -> TodayView<'_> {
    let mut view = TodayView::default();
    for task in tasks.iter().filter(|t| !t.completed) {
        match task.due {
            Some(due) if due < today => view.overdue.push(task),
            Some(due) if due == today => view.today.push(task),
            _ => {}
        }
    }
    by_time_then_title(&mut view.overdue);
    by_time_then_title(&mut view.today);
    view
}

/// Upcoming view: future tasks grouped by day, days ascending.
/// Today and overdue belong to the Today view, not here.
pub fn upcoming_view(tasks: &[Task], today: Date) -> Vec<(Date, Vec<&Task>)> {
    let mut groups: BTreeMap<Date, Vec<&Task>> = BTreeMap::new();
    for task in tasks.iter().filter(|t| !t.completed) {
        if let Some(due) = task.due {
            if due > today {
                groups.entry(due).or_default().push(task);
            }
        }
    }
    groups
        .into_iter()
        .map(|(day, mut day_tasks)| {
            by_time_then_title(&mut day_tasks);
            (day, day_tasks)
        })
        .collect()
}

/// Days of the given month that have at least one open task: the dots
/// under the mini calendar.
pub fn calendar_dots(tasks: &[Task], year: i32, month: u32) -> BTreeSet<u32> {
    tasks
        .iter()
        .filter(|t| !t.completed)
        .filter_map(|t| t.due)
        .filter(|due| due.year == year && due.month == month)
        .map(|due| due.day)
        .collect()
}

/// Tasks due on one day, for the list under the mini calendar.
pub fn tasks_on(tasks: &[Task], day: Date) -> Vec<&Task> {
    let mut result: Vec<&Task> = tasks
        .iter()
        .filter(|t| !t.completed && t.due == Some(day))
        .collect();
    by_time_then_title(&mut result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, due: Option<Date>, minutes: Option<u16>) -> Task {
        Task {
            id: id.to_string(),
            title: id.to_string(),
            due,
            due_minutes: minutes,
            priority: Priority::Normal,
            completed: false,
            recurring: false,
        }
    }

    #[test]
    fn date_roundtrip_and_weekday() {
        // 2026-12-24 was a Thursday (Mon0 = 3).
        let d = Date::new(2026, 12, 24);
        assert_eq!(Date::from_days(d.to_days()), d);
        assert_eq!(d.weekday_mon0(), 3);
        assert_eq!(d.add_days(1), Date::new(2026, 12, 25));
        assert_eq!(Date::new(2026, 12, 31).add_days(1), Date::new(2027, 1, 1));
        assert_eq!(Date::new(2028, 2, 28).add_days(1), Date::new(2028, 2, 29));
    }

    #[test]
    fn today_view_separates_overdue() {
        let today = Date::new(2026, 12, 24);
        let tasks = vec![
            task("ayer", Some(Date::new(2026, 12, 23)), Some(19 * 60)),
            task("hoy-tarde", Some(today), Some(15 * 60 + 30)),
            task("hoy-manana", Some(today), Some(10 * 60)),
            task("manana", Some(Date::new(2026, 12, 25)), None),
            task("sin-fecha", None, None),
        ];
        let view = today_view(&tasks, today);
        assert_eq!(view.overdue.len(), 1);
        assert_eq!(view.overdue[0].id, "ayer");
        assert_eq!(
            view.today.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["hoy-manana", "hoy-tarde"]
        );
    }

    #[test]
    fn completed_tasks_are_hidden() {
        let today = Date::new(2026, 12, 24);
        let mut done = task("hecha", Some(today), None);
        done.completed = true;
        let tasks = vec![done];
        assert!(today_view(&tasks, today).today.is_empty());
        assert!(upcoming_view(&tasks, today).is_empty());
        assert!(calendar_dots(&tasks, 2026, 12).is_empty());
    }

    #[test]
    fn upcoming_groups_by_day_ascending() {
        let today = Date::new(2026, 12, 24);
        let tasks = vec![
            task("sabado", Some(Date::new(2026, 12, 27)), None),
            task("manana", Some(Date::new(2026, 12, 25)), Some(9 * 60)),
            task("hoy", Some(today), None),
        ];
        let groups = upcoming_view(&tasks, today);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, Date::new(2026, 12, 25));
        assert_eq!(groups[1].0, Date::new(2026, 12, 27));
    }

    #[test]
    fn calendar_dots_only_that_month() {
        let tasks = vec![
            task("a", Some(Date::new(2026, 12, 8)), None),
            task("b", Some(Date::new(2026, 12, 8)), None),
            task("c", Some(Date::new(2026, 12, 26)), None),
            task("d", Some(Date::new(2027, 1, 2)), None),
        ];
        assert_eq!(calendar_dots(&tasks, 2026, 12), BTreeSet::from([8, 26]));
    }

    #[test]
    fn priority_mapping_and_dot() {
        assert_eq!(Priority::from_todoist(4), Priority::High);
        assert_eq!(Priority::from_todoist(3), Priority::Medium);
        assert_eq!(Priority::from_todoist(1), Priority::Normal);
        assert!(Priority::High.shows_dot());
        assert!(!Priority::Medium.shows_dot());
        assert!(!Priority::Normal.shows_dot());
    }

    #[test]
    fn untimed_tasks_sort_after_timed_ones() {
        let today = Date::new(2026, 12, 24);
        let tasks = vec![
            task("sin-hora", Some(today), None),
            task("tarde", Some(today), Some(15 * 60)),
            task("pronto", Some(today), Some(10 * 60)),
        ];
        let view = today_view(&tasks, today);
        assert_eq!(
            view.today.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["pronto", "tarde", "sin-hora"]
        );
    }

    #[test]
    fn parses_dates_and_rejects_impossible_ones() {
        assert_eq!(Date::parse("2027-01-02"), Some(Date::new(2027, 1, 2)));
        assert_eq!(Date::parse("2027-02-29"), None);
        assert_eq!(Date::parse("2028-02-29"), Some(Date::new(2028, 2, 29)));
        assert_eq!(Date::parse("2027-1-2"), None);
        assert_eq!(Date::new(2027, 1, 2).format(), "2027-01-02");
    }

    #[test]
    fn normalizes_floating_date_and_naive_local_datetime() {
        let never = |_| panic!("floating/naive values must not use the UTC converter");
        assert_eq!(
            normalize_due("2027-01-02", &never),
            Some(Due {
                date: Date::new(2027, 1, 2),
                minutes: None
            })
        );
        assert_eq!(
            normalize_due("2027-01-02T09:30:00", &never),
            Some(Due {
                date: Date::new(2027, 1, 2),
                minutes: Some(9 * 60 + 30)
            })
        );
    }

    #[test]
    fn normalizes_utc_and_offset_instants_to_local_time() {
        let expected = Date::new(2027, 1, 2).to_days() * 86_400 + 8 * 3600 + 30 * 60;
        let converter = |secs: i64| {
            assert_eq!(secs, expected);
            (Date::new(2027, 1, 2), 9 * 60 + 30)
        };
        assert_eq!(
            normalize_due("2027-01-02T08:30:00Z", &converter),
            Some(Due {
                date: Date::new(2027, 1, 2),
                minutes: Some(9 * 60 + 30)
            })
        );
        assert_eq!(
            normalize_due("2027-01-02T09:30:00+01:00", &converter),
            Some(Due {
                date: Date::new(2027, 1, 2),
                minutes: Some(9 * 60 + 30)
            })
        );
        assert_eq!(parse_iso_instant("not-a-date"), None);
    }

    #[test]
    fn formats_naive_datetime_for_todoist() {
        assert_eq!(
            format_naive_datetime(Date::new(2027, 1, 3), 9 * 60 + 5),
            "2027-01-03T09:05:00"
        );
    }
}
