use std::collections::HashSet;

use okoshko_api::models::{AvailableDurations, FieldError, NewMeetingType, ValidationFailure};
use serde_json::Value;

pub fn normalize(
    body: Value,
    available_durations: &[u32],
) -> Result<NewMeetingType, ValidationFailure> {
    let body = body
        .as_object()
        .ok_or_else(|| failure("body", "invalid_type"))?;
    let title = text(body.get("title"), 100).and_then(|value| value.ok_or("required"));
    let description = text(body.get("description"), 1000);
    let minutes = duration(body.get("durationMinutes")).and_then(|minutes| {
        available_durations
            .contains(&minutes)
            .then_some(minutes)
            .ok_or("not_allowed")
    });

    match (title, description, minutes) {
        (Ok(title), Ok(description), Ok(duration_minutes)) => Ok(NewMeetingType {
            title,
            description,
            duration_minutes,
        }),
        (title, description, minutes) => {
            let errors = [
                ("title", title.err()),
                ("description", description.err()),
                ("durationMinutes", minutes.err()),
            ]
            .into_iter()
            .filter_map(|(field, code)| code.map(|code| error(field, code)))
            .collect();
            Err(ValidationFailure::new(errors))
        }
    }
}

pub fn normalize_available_durations(body: Value) -> Result<AvailableDurations, ValidationFailure> {
    const FIELD: &str = "availableDurations";
    let body = body
        .as_object()
        .ok_or_else(|| failure("body", "invalid_type"))?;
    let values = body
        .get(FIELD)
        .ok_or_else(|| failure(FIELD, "required"))?
        .as_array()
        .ok_or_else(|| failure(FIELD, "invalid_type"))?;
    if values.is_empty() {
        return Err(failure(FIELD, "required"));
    }

    let mut seen = HashSet::new();
    let mut minutes = Vec::new();
    let mut errors = Vec::new();
    for (index, value) in values.iter().enumerate() {
        match duration(Some(value)) {
            Ok(value) if seen.insert(value) => minutes.push(value),
            result => errors.push(error(
                &format!("{FIELD}.{index}"),
                result.err().unwrap_or("duplicate"),
            )),
        }
    }
    if errors.is_empty() {
        Ok(AvailableDurations::new(minutes))
    } else {
        Err(ValidationFailure::new(errors))
    }
}

pub fn failure(field: &str, code: &str) -> ValidationFailure {
    ValidationFailure::new(vec![error(field, code)])
}

fn error(field: &str, code: &str) -> FieldError {
    FieldError::new(field.to_owned(), code.to_owned())
}

fn text(value: Option<&Value>, limit: usize) -> Result<Option<String>, &'static str> {
    let Some(value) = value else { return Ok(None) };
    let trimmed = value.as_str().ok_or("invalid_type")?.trim();
    if trimmed.chars().take(limit + 1).count() > limit {
        return Err("too_long");
    }
    Ok((!trimmed.is_empty()).then(|| trimmed.to_owned()))
}

fn duration(value: Option<&Value>) -> Result<u32, &'static str> {
    let number = value.ok_or("required")?.as_number().ok_or("invalid_type")?;
    let Some(minutes) = number.as_i64() else {
        return Err(if number.is_u64() {
            "out_of_range"
        } else {
            "invalid_type"
        });
    };
    if !(15..=720).contains(&minutes) {
        return Err("out_of_range");
    }
    if minutes % 15 != 0 {
        return Err("invalid_step");
    }
    Ok(minutes as u32)
}
