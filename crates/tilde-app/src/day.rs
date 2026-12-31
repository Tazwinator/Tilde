//! What a day is, for everything that counts them: how long ago a word was
//! last answered, when it is due again, what was learned "on an earlier day",
//! the statistics.
//!
//! FSRS counts the days between two answers as Anki does, by the calendar. A
//! word answered on Monday at 20:00 and again on Tuesday at 19:00 has been
//! remembered overnight, which 23 hours don't say.

use crate::deck::now;
use jiff::{ToSpan, civil::Date, tz::TimeZone};

/// The hour a day starts at, where the player is. Not midnight: somebody who
/// starts at 23:50 and stops at 00:20 has practised on one day, and a word
/// they met before midnight hasn't been remembered overnight. Anki's hour,
/// too. By then the clocks have been changed as well, where they are: a day
/// of 23 or 25 hours is still one day.
const STARTS_AT: i8 = 4;

/// A moment as the clock shows it there.
pub fn clock(ts: i64, tz: &TimeZone) -> jiff::ZonedDateTime {
    jiff::Timestamp::from_second(ts).unwrap_or_default().to_zoned_datetime(tz.clone())
}

/// The day a moment is part of.
pub fn of(ts: f64, tz: &TimeZone) -> Date {
    clock(ts as i64, tz).datetime().saturating_sub(STARTS_AT.hours()).date()
}

/// The moment a day starts.
fn start(day: Date, tz: &TimeZone) -> f64 {
    // "Compatible": where the clocks jump over that hour, it is as much later
    // as they jump, and where they show it twice, it is the first time.
    let start = tz.to_ambiguous_timestamp(day.at(STARTS_AT, 0, 0, 0)).compatible();
    start.map_or(0.0, |start| start.as_second() as f64)
}

/// How many days later than `from` the moment `to` is: 0 on the same day. It
/// is 0 too if the clock was set back in between.
fn between(from: f64, to: f64, tz: &TimeZone) -> i64 {
    i64::from((of(to, tz) - of(from, tz)).get_days()).max(0)
}

/// How many days later the second moment is: 0 on the same day.
pub fn from_to(from: f64, to: f64) -> i64 {
    between(from, to, &TimeZone::system())
}

/// How many days ago that was: 0 is today.
pub fn since(ts: f64) -> i64 {
    between(ts, now(), &TimeZone::system())
}

/// How many days from now that is: 0 is today, or past.
pub fn until(ts: f64) -> i64 {
    between(now(), ts, &TimeZone::system())
}

/// When today started.
pub fn today() -> f64 {
    in_days(0)
}

/// When the day starts that is this many days from today.
pub fn in_days(days: i64) -> f64 {
    let here = TimeZone::system();
    // FSRS stops at a hundred years, and jiff panics somewhere past ten thousand
    start(of(now(), &here).saturating_add(days.clamp(0, 36_500).days()), &here)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    /// The clocks in London in 2027: an hour ahead from March 28 at 01:00 UTC
    /// to October 31 at 01:00 UTC.
    fn london() -> TimeZone {
        TimeZone::posix("GMT0BST,M3.5.0/1,M10.5.0/2").unwrap()
    }

    fn utc(month: i8, day: i8, hour: i8, minute: i8) -> f64 {
        date(2027, month, day).at(hour, minute, 0, 0).to_zoned_datetime(TimeZone::UTC).unwrap().timestamp().as_second() as f64
    }

    #[test]
    fn a_day_is_one_of_the_calendar_and_not_24_hours() {
        // Monday at 20:00, and Tuesday at 19:00
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 19, 0), &TimeZone::UTC), 1);
        // the same day from morning to night
        assert_eq!(between(utc(1, 4, 6, 0), utc(1, 4, 23, 59), &TimeZone::UTC), 0);
        // three nights, though not three times 24 hours
        assert_eq!(between(utc(1, 4, 22, 0), utc(1, 7, 8, 0), &TimeZone::UTC), 3);
        // a clock that was set back takes nothing away
        assert_eq!(between(utc(1, 7, 8, 0), utc(1, 4, 22, 0), &TimeZone::UTC), 0);
    }

    #[test]
    fn a_night_that_goes_past_midnight_is_one_day() {
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 0, 20), &TimeZone::UTC), 0);
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 3, 59), &TimeZone::UTC), 0);
        assert_eq!(between(utc(1, 4, 23, 50), utc(1, 5, 4, 0), &TimeZone::UTC), 1);
        assert_eq!(of(utc(1, 1, 1, 0), &TimeZone::UTC).to_string(), "2026-12-31");
    }

    #[test]
    fn the_day_is_the_one_where_the_player_is() {
        let madrid = TimeZone::fixed(jiff::tz::offset(1));
        // 03:30 UTC is 04:30 in Madrid
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 3, 30), &madrid), 1);
        assert_eq!(between(utc(1, 4, 20, 0), utc(1, 5, 3, 30), &TimeZone::UTC), 0);
        assert_eq!(start(of(utc(1, 5, 3, 30), &madrid), &madrid), utc(1, 5, 3, 0));
    }

    #[test]
    fn clocks_that_change_make_no_day_more_or_less() {
        let day = |month, day| date(2027, month, day);
        let london = london();
        // the short day and the long one each start at 04:00 on the clock
        assert_eq!(start(day(3, 27), &london), utc(3, 27, 4, 0));
        assert_eq!(start(day(3, 28), &london), utc(3, 28, 3, 0));
        assert_eq!(start(day(10, 30), &london), utc(10, 30, 3, 0));
        assert_eq!(start(day(10, 31), &london), utc(10, 31, 4, 0));
        // 04:30 on the clock both days is 23 hours, or 25, and one day
        assert_eq!(between(utc(3, 27, 4, 30), utc(3, 28, 3, 30), &london), 1);
        assert_eq!(between(utc(10, 30, 3, 30), utc(10, 31, 4, 30), &london), 1);
        // the hour that comes twice, at 01:30, is one night
        assert_eq!(between(utc(10, 31, 0, 30), utc(10, 31, 1, 30), &london), 0);
        // every hour of the year: the day it is part of has started, and the
        // next one hasn't
        for hour in 0..365 * 24 {
            let ts = utc(1, 1, 0, 0) + f64::from(hour) * 3600.0;
            let today = of(ts, &london);
            assert!(start(today, &london) <= ts && ts < start(today.tomorrow().unwrap(), &london), "{today}");
        }
    }

    #[test]
    fn today_has_started_and_tomorrow_has_not() {
        assert!(today() <= now() && now() < in_days(1));
        assert_eq!((since(today()), since(today() - 1.0), since(now())), (0, 1, 0));
        assert_eq!((until(in_days(1) - 1.0), until(in_days(1)), until(in_days(9)), until(0.0)), (0, 1, 9, 0));
    }
}
