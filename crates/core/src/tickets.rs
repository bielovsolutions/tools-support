// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Ticket counter. Days start at 00:00 Moscow time whatever the PC's time zone.

use crate::i18n::trf;
use chrono::{DateTime, Datelike, Days, FixedOffset, NaiveDate, Timelike, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Moscow has no daylight saving time.
const MOSCOW_OFFSET_SECONDS: i32 = 3 * 3600;
/// Past days that can still be corrected by hand.
pub const EDITABLE_DAYS: u64 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Norms {
    pub mon_thu: u32,
    pub friday: u32,
    pub weekend: u32,
}

impl Default for Norms {
    fn default() -> Self {
        Self {
            mon_thu: 1000,
            friday: 120,
            weekend: 140,
        }
    }
}

impl Norms {
    fn sanitize(&mut self) {
        for norm in [&mut self.mon_thu, &mut self.friday, &mut self.weekend] {
            *norm = (*norm).min(MAX_COUNT);
        }
    }

    pub fn for_date(&self, date: NaiveDate) -> u32 {
        match date.weekday() {
            Weekday::Fri => self.friday,
            Weekday::Sat | Weekday::Sun => self.weekend,
            _ => self.mon_thu,
        }
    }
}

/// Far above any real day; keeps sums of days within a number.
pub const MAX_COUNT: u32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    pub count: u32,
    /// Norm that was in force that day, so later changes don't rewrite history.
    pub norm: u32,
    /// Tickets per Moscow hour, for the chart on the home screen.
    pub hours: [u32; 24],
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TicketError {
    #[error("{}", trf!("Исправить можно только сегодня и {} дней назад", EDITABLE_DAYS))]
    DayNotEditable,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    days: BTreeMap<NaiveDate, Day>,
    pub norms: Norms,
}

pub fn moscow(now: DateTime<Utc>) -> DateTime<FixedOffset> {
    let offset = FixedOffset::east_opt(MOSCOW_OFFSET_SECONDS).expect("valid offset");
    now.with_timezone(&offset)
}

pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

impl Ledger {
    /// Brings values from a hand-edited or imported file back into range.
    pub fn sanitize(&mut self) {
        for day in self.days.values_mut() {
            for value in day.hours.iter_mut().chain([&mut day.count, &mut day.norm]) {
                *value = (*value).min(MAX_COUNT);
            }
        }
        self.norms.sanitize();
    }

    /// Days on which something was counted or corrected.
    pub fn days_recorded(&self) -> usize {
        self.days.len()
    }

    /// A day as it should be shown, whether or not anything was counted.
    pub fn day(&self, date: NaiveDate) -> Day {
        self.days.get(&date).cloned().unwrap_or_else(|| Day {
            count: 0,
            norm: self.norms.for_date(date),
            hours: [0; 24],
        })
    }

    /// The seven days of the week that contains `date`, Monday first.
    pub fn week(&self, date: NaiveDate) -> [(NaiveDate, Day); 7] {
        let monday = week_start(date);
        std::array::from_fn(|i| {
            let date = monday + Days::new(i as u64);
            (date, self.day(date))
        })
    }

    /// How many weeks before the current one the records begin.
    pub fn weeks_back(&self, today: NaiveDate) -> u64 {
        let first = self.days.keys().next().map_or(today, |day| *day);
        let days = (week_start(today) - week_start(first)).num_days();
        u64::try_from(days / 7).unwrap_or(0)
    }

    /// Adds (+1) or removes (-1) tickets today; never drops below zero.
    pub fn add(&mut self, now: DateTime<Utc>, delta: i32) -> u32 {
        let now = moscow(now);
        let hour = now.hour() as usize;
        let day = self.entry(now.date_naive());
        let count = day.count.min(MAX_COUNT) as i32;
        let applied = delta.clamp(-count, MAX_COUNT as i32 - count);
        day.count = day.count.saturating_add_signed(applied);
        if applied > 0 {
            day.hours[hour] = day.hours[hour].saturating_add(applied as u32);
        } else {
            // Remove from the latest hours first.
            let mut left = applied.unsigned_abs();
            for slot in day.hours[..=hour].iter_mut().rev() {
                let taken = left.min(*slot);
                *slot -= taken;
                left -= taken;
            }
        }
        day.count
    }

    pub fn reset_today(&mut self, now: DateTime<Utc>) {
        let day = self.entry(moscow(now).date_naive());
        day.count = 0;
        day.hours = [0; 24];
    }

    pub fn set(&mut self, now: DateTime<Utc>, date: NaiveDate, count: u32) -> Result<(), TicketError> {
        let today = moscow(now).date_naive();
        if date > today || date < today - Days::new(EDITABLE_DAYS) {
            return Err(TicketError::DayNotEditable);
        }
        self.entry(date).count = count.min(MAX_COUNT);
        Ok(())
    }

    /// Changes the norms from today on.
    pub fn set_norms(&mut self, now: DateTime<Utc>, mut norms: Norms) {
        norms.sanitize();
        self.norms = norms;
        let today = moscow(now).date_naive();
        if let Some(day) = self.days.get_mut(&today) {
            day.norm = norms.for_date(today);
        }
    }

    fn entry(&mut self, date: NaiveDate) -> &mut Day {
        let norm = self.norms.for_date(date);
        self.days.entry(date).or_insert_with(|| Day {
            count: 0,
            norm,
            hours: [0; 24],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(iso: &str) -> DateTime<Utc> {
        iso.parse().unwrap()
    }

    fn date(iso: &str) -> NaiveDate {
        iso.parse().unwrap()
    }

    #[test]
    fn day_changes_at_moscow_midnight() {
        let mut ledger = Ledger::default();
        ledger.add(at("2026-12-29T20:59:59Z"), 1);
        ledger.add(at("2026-12-29T21:00:00Z"), 1);
        assert_eq!(ledger.day(date("2026-12-29")).count, 1);
        assert_eq!(ledger.day(date("2026-12-30")).count, 1);
        assert_eq!(ledger.day(date("2026-12-30")).hours[0], 1);
    }

    #[test]
    fn never_negative_and_hours_follow_the_count() {
        let mut ledger = Ledger::default();
        ledger.add(at("2026-12-29T07:00:00Z"), 1);
        ledger.add(at("2026-12-29T09:00:00Z"), -1);
        assert_eq!(ledger.add(at("2026-12-29T09:00:00Z"), -1), 0);
        assert_eq!(ledger.day(date("2026-12-29")).hours.iter().sum::<u32>(), 0);
    }

    #[test]
    fn edit_window_is_fourteen_days() {
        let mut ledger = Ledger::default();
        let now = at("2026-12-29T09:00:00Z");
        assert!(ledger.set(now, date("2026-12-15"), 5).is_ok());
        assert_eq!(
            ledger.set(now, date("2026-12-14"), 5),
            Err(TicketError::DayNotEditable)
        );
        assert_eq!(
            ledger.set(now, date("2026-12-30"), 5),
            Err(TicketError::DayNotEditable)
        );
    }

    #[test]
    fn new_norm_does_not_rewrite_past_days() {
        let mut ledger = Ledger::default();
        ledger.add(at("2026-12-28T09:00:00Z"), 1);
        ledger.set_norms(
            at("2026-12-29T09:00:00Z"),
            Norms {
                mon_thu: 100,
                friday: 1,
                weekend: 2,
            },
        );
        assert_eq!(ledger.day(date("2026-12-28")).norm, 1000);
        assert_eq!(ledger.day(date("2026-12-29")).norm, 100);
        assert_eq!(week_start(date("2027-01-03")), date("2026-12-28"));
    }

    #[test]
    fn numbers_stay_in_range() {
        let now = at("2026-12-29T07:00:00Z");
        let mut ledger = Ledger::default();
        assert_eq!(ledger.add(now, i32::MAX), MAX_COUNT);
        assert_eq!(ledger.add(now, 1), MAX_COUNT);
        assert_eq!(ledger.add(now, i32::MIN), 0);

        ledger.entry(date("2026-12-28")).count = u32::MAX;
        ledger.norms.friday = u32::MAX;
        ledger.sanitize();
        assert_eq!(ledger.day(date("2026-12-28")).count, MAX_COUNT);
        assert_eq!(ledger.norms.friday, MAX_COUNT);
    }

    #[test]
    fn earlier_weeks_go_back_to_the_first_record() {
        let mut ledger = Ledger::default();
        let today = date("2026-12-30");
        assert_eq!(ledger.weeks_back(today), 0);
        // Sunday of the week before belongs to that week.
        ledger.entry(date("2026-12-27")).count = 1;
        assert_eq!(ledger.weeks_back(today), 1);
        ledger.entry(date("2026-12-07")).count = 1;
        assert_eq!(ledger.weeks_back(today), 3);
        // The clock was set back: no weeks before a record from the future.
        assert_eq!(ledger.weeks_back(date("2026-11-30")), 0);
    }
}
