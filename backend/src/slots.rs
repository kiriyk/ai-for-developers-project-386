use std::time::SystemTime;

use chrono::{DateTime, Days, NaiveDate, TimeDelta, TimeZone, Utc};
use chrono_tz::{Europe::Moscow, Tz};

const WINDOW_DAYS: u64 = 14;
const OPENING_HOUR: u32 = 8;
const WORKDAY_MINUTES: i64 = 12 * 60;
const STEP_MINUTES: usize = 15;

pub fn booking_dates(now: SystemTime) -> impl Iterator<Item = NaiveDate> {
    let today = DateTime::<Utc>::from(now)
        .with_timezone(&Moscow)
        .date_naive();
    (1..=WINDOW_DAYS).map(move |days| today + Days::new(days))
}

pub fn starts_on(date: NaiveDate, duration_minutes: u32) -> impl Iterator<Item = DateTime<Tz>> {
    let opening = date
        .and_hms_opt(OPENING_HOUR, 0, 0)
        .expect("valid opening hour");
    let last_start = WORKDAY_MINUTES - i64::from(duration_minutes);
    (0..=last_start)
        .step_by(STEP_MINUTES)
        .filter_map(move |minutes| {
            Moscow
                .from_local_datetime(&(opening + TimeDelta::minutes(minutes)))
                .single()
        })
}
