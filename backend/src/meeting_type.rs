use okoshko_api::models::{FieldError, NewMeetingType, ValidationFailure};
use serde_json::Value;

pub const AVAILABLE_DURATIONS: [i32; 4] = [15, 30, 45, 60];

pub fn normalize(body: Value) -> Result<NewMeetingType, ValidationFailure> {
    let body = body
        .as_object()
        .ok_or_else(|| ValidationFailure::new(vec![error("body", "invalid_type")]))?;
    let title = text(body.get("title"), 100).and_then(|value| value.ok_or("required"));
    let description = text(body.get("description"), 1000);
    let minutes = duration(body.get("durationMinutes"));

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
    let minutes = minutes as i32;
    if minutes % 15 != 0 {
        return Err("invalid_step");
    }
    if !AVAILABLE_DURATIONS.contains(&minutes) {
        return Err("not_allowed");
    }
    Ok(minutes as u32)
}
