use std::time::SystemTime;

use chrono::{
    DateTime, Days, NaiveDate, NaiveDateTime, SecondsFormat, TimeDelta, TimeZone, Timelike, Utc,
};
use chrono_tz::{Europe::Moscow, Tz};

const WINDOW_DAYS: u64 = 14;
const OPENING_HOUR: u32 = 8;
const WORKDAY_MINUTES: i64 = 12 * 60;
const STEP_MINUTES: i64 = 15;

#[derive(Clone, Copy)]
pub struct Interval {
    pub start: i64,
    pub end: i64,
}

impl Interval {
    pub fn new(start: DateTime<Tz>, duration_minutes: u32) -> Self {
        let start = start.timestamp();
        Self {
            start,
            end: start + i64::from(duration_minutes) * 60,
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start < other.end && self.end > other.start
    }
}

pub fn booking_dates(now: SystemTime) -> impl Iterator<Item = NaiveDate> {
    let today = DateTime::<Utc>::from(now)
        .with_timezone(&Moscow)
        .date_naive();
    (1..=WINDOW_DAYS).map(move |days| today + Days::new(days))
}

pub fn starts_on(date: NaiveDate, duration_minutes: u32) -> impl Iterator<Item = DateTime<Tz>> {
    let opening = opening(date);
    (0..=last_start_minutes(duration_minutes))
        .step_by(STEP_MINUTES as usize)
        .filter_map(move |minutes| {
            Moscow
                .from_local_datetime(&(opening + TimeDelta::minutes(minutes)))
                .single()
        })
}

pub fn validate_start(
    now: SystemTime,
    start: DateTime<Tz>,
    duration_minutes: u32,
) -> Result<(), &'static str> {
    let date = start.date_naive();
    let offset = start.naive_local() - opening(date);
    if !booking_dates(now).any(|day| day == date)
        || offset < TimeDelta::zero()
        || offset > TimeDelta::minutes(last_start_minutes(duration_minutes))
    {
        return Err("out_of_range");
    }
    if start.nanosecond() != 0 || offset.num_seconds() % (STEP_MINUTES * 60) != 0 {
        return Err("invalid_step");
    }
    Ok(())
}

pub fn format_start(start: DateTime<Tz>) -> String {
    start.to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn opening(date: NaiveDate) -> NaiveDateTime {
    date.and_hms_opt(OPENING_HOUR, 0, 0)
        .expect("valid opening hour")
}

fn last_start_minutes(duration_minutes: u32) -> i64 {
    WORKDAY_MINUTES - i64::from(duration_minutes)
}
