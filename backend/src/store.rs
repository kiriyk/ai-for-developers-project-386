use std::{error::Error, path::Path, sync::Arc, time::SystemTime};

use chrono::{DateTime, Utc};
use chrono_tz::{Europe::Moscow, Tz};
use okoshko_api::models::{MeetingType, NewBooking, NewMeetingType, OwnerProfile, UpcomingBooking};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

use crate::slots::{self, Interval};

pub type AppError = Box<dyn Error + Send + Sync>;

#[derive(Clone)]
pub struct Store(Arc<Path>);

impl Store {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS owners (
                slug TEXT PRIMARY KEY NOT NULL,
                display_name TEXT NOT NULL,
                bio TEXT
            );
            CREATE TABLE IF NOT EXISTS meeting_types (
                id TEXT PRIMARY KEY NOT NULL,
                owner_slug TEXT NOT NULL REFERENCES owners(slug),
                title TEXT NOT NULL,
                description TEXT,
                duration_minutes INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS duration_settings (
                owner_slug TEXT PRIMARY KEY NOT NULL REFERENCES owners(slug),
                minutes TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS bookings (
                id TEXT PRIMARY KEY NOT NULL,
                meeting_type_id TEXT NOT NULL REFERENCES meeting_types(id),
                starts_at INTEGER NOT NULL,
                ends_at INTEGER NOT NULL,
                name TEXT NOT NULL,
                email TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS bookings_starts_at ON bookings(starts_at);
            INSERT INTO owners (slug, display_name) VALUES ('kiriyk', 'Кирилл Куверин')
            ON CONFLICT (slug) DO NOTHING;
            INSERT INTO duration_settings (owner_slug, minutes) VALUES ('kiriyk', '[15,30,45,60]')
            ON CONFLICT (owner_slug) DO NOTHING;",
        )?;
        Ok(Self(Arc::from(path)))
    }

    pub async fn run<T, F>(&self, query: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let path = self.0.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut connection = Connection::open(path.as_ref())?;
            connection.pragma_update(None, "foreign_keys", true)?;
            query(&mut connection)
        })
        .await??;
        Ok(result)
    }
}

pub fn available_durations(
    connection: &Connection,
    slug: &str,
) -> rusqlite::Result<Option<Vec<u32>>> {
    let mut statement = connection.prepare(
        "SELECT duration.value FROM duration_settings, json_each(minutes) AS duration
         WHERE owner_slug = ?1 ORDER BY duration.key",
    )?;
    let durations: Vec<u32> = statement
        .query_map([slug], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok((!durations.is_empty()).then_some(durations))
}

pub fn set_available_durations(
    connection: &Connection,
    slug: &str,
    durations: &[u32],
) -> rusqlite::Result<bool> {
    let json = serde_json::to_string(durations).expect("integer list is serializable");
    let updated = connection.execute(
        "UPDATE duration_settings SET minutes = ?2 WHERE owner_slug = ?1",
        params![slug, json],
    )?;
    Ok(updated == 1)
}

pub fn owner(connection: &Connection, slug: &str) -> rusqlite::Result<Option<OwnerProfile>> {
    connection
        .query_row(
            "SELECT display_name, bio FROM owners WHERE slug = ?1",
            [slug],
            |row| {
                let display_name: String = row.get(0)?;
                let initials = display_name
                    .split_whitespace()
                    .take(2)
                    .filter_map(|word| word.chars().next())
                    .flat_map(char::to_uppercase)
                    .collect();
                Ok(OwnerProfile {
                    display_name,
                    initials,
                    bio: row.get(1)?,
                })
            },
        )
        .optional()
}

pub fn meeting_types(connection: &Connection, slug: &str) -> rusqlite::Result<Vec<MeetingType>> {
    let mut statement = connection.prepare(
        "SELECT id, title, description, duration_minutes
         FROM meeting_types WHERE owner_slug = ?1 ORDER BY rowid",
    )?;
    statement
        .query_map([slug], |row| {
            Ok(MeetingType {
                id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                duration_minutes: row.get(3)?,
            })
        })?
        .collect()
}

pub struct MeetingSchedule {
    pub owner_slug: String,
    pub duration_minutes: u32,
}

pub fn meeting_schedule(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<Option<MeetingSchedule>> {
    connection
        .query_row(
            "SELECT owner_slug, duration_minutes FROM meeting_types WHERE id = ?1",
            [id],
            |row| {
                Ok(MeetingSchedule {
                    owner_slug: row.get(0)?,
                    duration_minutes: row.get(1)?,
                })
            },
        )
        .optional()
}

pub fn occupied_intervals(
    connection: &Connection,
    slug: &str,
    range: Interval,
) -> rusqlite::Result<Vec<Interval>> {
    let mut statement = connection.prepare(
        "SELECT b.starts_at, b.ends_at
         FROM bookings b JOIN meeting_types t ON t.id = b.meeting_type_id
         WHERE t.owner_slug = ?1 AND b.ends_at > ?2 AND b.starts_at < ?3",
    )?;
    statement
        .query_map(params![slug, range.start, range.end], |row| {
            Ok(Interval {
                start: row.get(0)?,
                end: row.get(1)?,
            })
        })?
        .collect()
}

pub enum BookingResult {
    Created,
    TypeNotFound,
    InvalidStart(&'static str),
    SlotTaken,
}

pub fn reserve(
    connection: &mut Connection,
    input: NewBooking,
    now: SystemTime,
    start: DateTime<Tz>,
) -> rusqlite::Result<BookingResult> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(schedule) = meeting_schedule(&transaction, &input.meeting_type_id)? else {
        return Ok(BookingResult::TypeNotFound);
    };
    if let Err(code) = slots::validate_start(now, start, schedule.duration_minutes) {
        return Ok(BookingResult::InvalidStart(code));
    }
    let interval = Interval::new(start, schedule.duration_minutes);
    if !occupied_intervals(&transaction, &schedule.owner_slug, interval)?.is_empty() {
        return Ok(BookingResult::SlotTaken);
    }
    transaction.execute(
        "INSERT INTO bookings (id, meeting_type_id, starts_at, ends_at, name, email)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            input.meeting_type_id,
            interval.start,
            interval.end,
            input.name,
            input.email,
        ],
    )?;
    transaction.commit()?;
    Ok(BookingResult::Created)
}

pub fn upcoming_bookings(
    connection: &Connection,
    slug: &str,
    now: DateTime<Utc>,
) -> rusqlite::Result<Vec<UpcomingBooking>> {
    let earliest = now.timestamp() + i64::from(now.timestamp_subsec_nanos() != 0);
    let mut statement = connection.prepare(
        "SELECT b.id, t.title, b.starts_at, b.name, b.email
         FROM bookings b JOIN meeting_types t ON t.id = b.meeting_type_id
         WHERE t.owner_slug = ?1 AND b.starts_at >= ?2 ORDER BY b.starts_at",
    )?;
    statement
        .query_map(params![slug, earliest], |row| {
            let start: i64 = row.get(2)?;
            let start = DateTime::from_timestamp_secs(start)
                .ok_or_else(|| rusqlite::Error::IntegralValueOutOfRange(2, start))?;
            Ok(UpcomingBooking {
                id: row.get(0)?,
                meeting_type_title: row.get(1)?,
                starts_at: slots::format_start(start.with_timezone(&Moscow)),
                name: row.get(3)?,
                email: row.get(4)?,
            })
        })?
        .collect()
}

pub fn create_meeting_type(
    connection: &Connection,
    slug: &str,
    input: NewMeetingType,
) -> rusqlite::Result<Option<MeetingType>> {
    let meeting_type = MeetingType {
        id: Uuid::new_v4().to_string(),
        title: input.title,
        description: input.description,
        duration_minutes: input.duration_minutes,
    };
    let inserted = connection.execute(
        "INSERT INTO meeting_types (id, owner_slug, title, description, duration_minutes)
         SELECT ?1, ?2, ?3, ?4, ?5
         WHERE EXISTS (
             SELECT 1 FROM duration_settings, json_each(minutes) AS duration
             WHERE owner_slug = ?2 AND duration.value = ?5
         )",
        params![
            meeting_type.id,
            slug,
            meeting_type.title,
            meeting_type.description,
            meeting_type.duration_minutes,
        ],
    )?;
    Ok((inserted == 1).then_some(meeting_type))
}
