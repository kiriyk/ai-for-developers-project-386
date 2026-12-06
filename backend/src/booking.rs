use okoshko_api::models::{NewBooking, ValidationFailure};
use serde_json::Value;
use validator::ValidateEmail;

use crate::validation::{error, failure, required_text};

pub fn normalize(body: Value) -> Result<NewBooking, ValidationFailure> {
    let body = body
        .as_object()
        .ok_or_else(|| failure("body", "invalid_type"))?;
    let meeting_type_id = required_text(body.get("meetingTypeId"), usize::MAX);
    let starts_at = required_text(body.get("startsAt"), usize::MAX);
    let name = required_text(body.get("name"), 100);
    let email = required_text(body.get("email"), 254).and_then(|email| {
        if email.validate_email() {
            Ok(email)
        } else {
            Err("invalid_format")
        }
    });

    match (meeting_type_id, starts_at, name, email) {
        (Ok(meeting_type_id), Ok(starts_at), Ok(name), Ok(email)) => {
            Ok(NewBooking::new(meeting_type_id, starts_at, name, email))
        }
        (meeting_type_id, starts_at, name, email) => {
            let errors = [
                ("meetingTypeId", meeting_type_id.err()),
                ("startsAt", starts_at.err()),
                ("name", name.err()),
                ("email", email.err()),
            ]
            .into_iter()
            .filter_map(|(field, code)| code.map(|code| error(field, code)))
            .collect();
            Err(ValidationFailure::new(errors))
        }
    }
}
