//! What a day is, for everything that counts them: how long ago a word was
//! last answered, when it is due again, what was learned "on an earlier day",
//! the statistics.
//!
//! FSRS counts the days between two answers as Anki does, by the calendar. A
//! word answered on Monday at 20:00 and again on Tuesday at 19:00 has been
//! remembered overnight, which 23 hours don't say.

use crate::deck::now;
use chrono::{DateTime, Days, Local, NaiveDate, TimeDelta, TimeZone};

/// The hour a day starts at, where the player is. Not midnight: somebody who
/// starts at 23:50 and stops at 00:20 has practised on one day, and a word
/// they met before midnight hasn't been remembered overnight. Anki's hour,
/// too. By then the clocks have been changed as well, where they are: a day
/// of 23 or 25 hours is still one day.
const STARTS_AT: u32 = 4;

/// The day a moment is part of.
pub fn of<Tz: TimeZone>(ts: f64, tz: &Tz) -> NaiveDate {
    let there = tz.from_utc_datetime(&DateTime::from_timestamp(ts as i64, 0).unwrap_or_default().naive_utc()).naive_local();
    (there - TimeDelta::hours(STARTS_AT.into())).date()
}

/// The moment a day starts.
fn start<Tz: TimeZone>(day: NaiveDate, tz: &Tz) -> f64 {
    // Where the clocks jump over that hour, the day starts when they do.
    let hours = (STARTS_AT..24).filter_map(|hour| day.and_hms_opt(hour, 0, 0));
    hours.filter_map(|there| tz.from_local_datetime(&there).earliest()).next().map_or(0.0, |start| start.timestamp() as f64)
}

/// How many days later than `from` the moment `to` is: 0 on the same day. It
/// is 0 too if the clock was set back in between.
fn between<Tz: TimeZone>(from: f64, to: f64, tz: &Tz) -> i64 {
    (of(to, tz) - of(from, tz)).num_days().max(0)
}

/// How many days later the second moment is: 0 on the same day.
pub fn from_to(from: f64, to: f64) -> i64 {
    between(from, to, &Local)
}

/// How many days ago that was: 0 is today.
pub fn since(ts: f64) -> i64 {
    between(ts, now(), &Local)
}

/// How many days from now that is: 0 is today, or past.
pub fn until(ts: f64) -> i64 {
    between(now(), ts, &Local)
}

/// When today started.
pub fn today() -> f64 {
    start(of(now(), &Local), &Local)
}

/// When the day starts that is this many days from today.
pub fn in_days(days: u64) -> f64 {
    let today = of(now(), &Local);
    start(today.checked_add_days(Days::new(days)).unwrap_or(today), &Local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, MappedLocalTime, NaiveDateTime, Utc};

    /// The clocks in London in 2027: an hour ahead from March 28 at 01:00 UTC
    /// to October 31 at 01:00 UTC.
    #[derive(Clone, Debug)]
    struct London;

    fn utc(month: u32, day: u32, hour: u32, minute: u32) -> f64 {
        Utc.with_ymd_and_hms(2027, month, day, hour, minute, 0).unwrap().timestamp() as f64
    }

    impl TimeZone for London {
        type Offset = FixedOffset;
        fn from_offset(_: &FixedOffset) -> London {
            London
        }
        fn offset_from_utc_datetime(&self, at: &NaiveDateTime) -> FixedOffset {
            let ts = at.and_utc().timestamp() as f64;
            let summer = ts >= utc(3, 28, 1, 0) && ts < utc(10, 31, 1, 0);
            FixedOffset::east_opt(if summer { 3600 } else { 0 }).unwrap()
        }
        fn offset_from_local_datetime(&self, there: &NaiveDateTime) -> MappedLocalTime<FixedOffset> {
            // each offset that gives this local time, the earlier moment first
            let fits = |hours: i64| {
                let offset = self.offset_from_utc_datetime(&(*there - TimeDelta::hours(hours)));
                (i64::from(offset.local_minus_utc()) == hours * 3600).then_some(offset)
            };
            match (fits(1), fits(0)) {
                (Some(summer), Some(winter)) => MappedLocalTime::Ambiguous(summer, winter),
                (Some(only), None) | (None, Some(only)) => MappedLocalTime::Single(only),
                (None, None) => MappedLocalTime::None,
            }
        }
        fn offset_from_utc_date(&self, day: &NaiveDate) -> FixedOffset {
            self.offset_from_utc_datetime(&day.and_hms_opt(0, 0, 0).unwrap())
        }
        fn offset_from_local_date(&self, day: &NaiveDate) -> MappedLocalTime<FixedOffset> {
            self.offset_from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap())
        }
    }

    #[test]
    fn a_day_is_one_of_the_calendar_and_not_24_hours() {
        // Monday at 20:00, and Tuesday at 19:00
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 19, 0), &Utc), 1);
        // the same day from morning to night
        assert_eq!(between(utc(1, 4, 6, 0), utc(1, 4, 23, 59), &Utc), 0);
        // three nights, though not three times 24 hours
        assert_eq!(between(utc(1, 4, 22, 0), utc(1, 7, 8, 0), &Utc), 3);
        // a clock that was set back takes nothing away
        assert_eq!(between(utc(1, 7, 8, 0), utc(1, 4, 22, 0), &Utc), 0);
    }

    #[test]
    fn a_night_that_goes_past_midnight_is_one_day() {
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 0, 20), &Utc), 0);
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 3, 59), &Utc), 0);
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 4, 0), &Utc), 1);
        assert_eq!(of(utc(1, 1, 1, 0), &Utc).to_string(), "2026-12-31");
    }

    #[test]
    fn the_day_is_the_one_where_the_player_is() {
        let madrid = FixedOffset::east_opt(3600).unwrap();
        // 03:30 UTC is 04:30 in Madrid
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 3, 30), &madrid), 1);
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 3, 30), &Utc), 0);
        assert_eq!(start(of(utc(1, 5, 3, 30), &madrid), &madrid), utc(1, 5, 3, 0));
    }

    #[test]
    fn clocks_that_change_make_no_day_more_or_less() {
        let day = |month, day| NaiveDate::from_ymd_opt(2027, month, day).unwrap();
        // the short day and the long one each start at 04:00 on the clock
        assert_eq!(start(day(3, 27), &London), utc(3, 27, 4, 0));
        assert_eq!(start(day(3, 28), &London), utc(3, 28, 3, 0));
        assert_eq!(start(day(10, 30), &London), utc(10, 30, 3, 0));
        assert_eq!(start(day(10, 31), &London), utc(10, 31, 4, 0));
        // 04:30 on the clock both days is 23 hours, or 25, and one day
        assert_eq!(between(utc(3, 27, 4, 30), utc(3, 28, 3, 30), &London), 1);
        assert_eq!(between(utc(10, 30, 3, 30), utc(10, 31, 4, 30), &London), 1);
        // the hour that comes twice, at 01:30, is one night
        assert_eq!(between(utc(10, 31, 0, 30), utc(10, 31, 1, 30), &London), 0);
        // every hour of the year: the day it is part of has started, and the
        // next one hasn't
        for hour in 0..365 * 24 {
            let ts = utc(1, 1, 0, 0) + f64::from(hour) * 3600.0;
            let today = of(ts, &London);
            assert!(start(today, &London) <= ts && ts < start(today + Days::new(1), &London), "{today}");
        }
    }

    #[test]
    fn today_has_started_and_tomorrow_has_not() {
        assert!(today() <= now() && now() < in_days(1));
        assert_eq!((since(today()), since(today() - 1.0), since(now())), (0, 1, 0));
        assert_eq!((until(in_days(1) - 1.0), until(in_days(1)), until(in_days(9)), until(0.0)), (0, 1, 9, 0));
    }
}
