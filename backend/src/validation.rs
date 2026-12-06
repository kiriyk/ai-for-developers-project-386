use okoshko_api::models::{FieldError, ValidationFailure};
use serde_json::Value;

pub fn failure(field: &str, code: &str) -> ValidationFailure {
    ValidationFailure::new(vec![error(field, code)])
}

pub fn error(field: &str, code: &str) -> FieldError {
    FieldError::new(field.to_owned(), code.to_owned())
}

pub fn text(value: Option<&Value>, limit: usize) -> Result<Option<String>, &'static str> {
    let Some(value) = value else { return Ok(None) };
    let trimmed = value.as_str().ok_or("invalid_type")?.trim();
    if trimmed.chars().take(limit.saturating_add(1)).count() > limit {
        return Err("too_long");
    }
    Ok((!trimmed.is_empty()).then(|| trimmed.to_owned()))
}

pub fn required_text(value: Option<&Value>, limit: usize) -> Result<String, &'static str> {
    text(value, limit)?.ok_or("required")
}
