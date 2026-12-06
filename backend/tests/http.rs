use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

const SESSION: &str = "/api/kiriyk/manage/session";
const TYPES: &str = "/api/kiriyk/manage/meeting-types";
const DURATIONS: &str = "/api/kiriyk/manage/available-durations";
const PUBLIC: &str = "/api/kiriyk";
const TEST_PASSWORD: &str = "local-http-test-password";

async fn request(app: &Router, method: &str, path: &str, cookie: &str, body: &str) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, "localhost")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn read_json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

async fn sign_in(app: &Router) -> String {
    let body = json!({ "password": TEST_PASSWORD }).to_string();
    let response = request(app, "POST", SESSION, "", &body).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Secure"));
    set_cookie.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn management_requires_owner_sign_in() {
    let directory = tempfile::tempdir().unwrap();
    let app = okoshko_backend::app(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
    )
    .unwrap();
    assert_eq!(
        request(&app, "GET", TYPES, "", "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(&app, "POST", TYPES, "", "{").await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(&app, "POST", SESSION, "", r#"{"password":"wrong"}"#)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );

    let cookie = sign_in(&app).await;
    let response = request(&app, "GET", TYPES, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        read_json(response).await,
        json!({ "meetingTypes": [], "availableDurations": [15, 30, 45, 60] })
    );
}

#[tokio::test]
async fn meeting_types_survive_restart_and_allow_duplicate_titles() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let app = okoshko_backend::app(&database, TEST_PASSWORD.to_owned()).unwrap();
    let cookie = sign_in(&app).await;
    let first = create(
        &app,
        &cookie,
        json!({
            "title": "\u{2003}Знакомство  ",
            "description": "  ",
            "durationMinutes": 30
        }),
    )
    .await;
    let second = create(
        &app,
        &cookie,
        json!({
            "title": "Знакомство",
            "description": "  Вводный звонок  ",
            "durationMinutes": 60
        }),
    )
    .await;

    assert_eq!(first["title"], "Знакомство");
    assert!(first.get("description").is_none());
    assert_eq!(first["durationMinutes"], 30);
    assert_eq!(second["title"], first["title"]);
    assert_eq!(second["description"], "Вводный звонок");
    assert_ne!(first["id"], second["id"]);
    assert!(first["id"].is_string() && second["id"].is_string());
    drop(app);

    let app = okoshko_backend::app(&database, TEST_PASSWORD.to_owned()).unwrap();
    let response = request(&app, "GET", PUBLIC, "", "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let public = read_json(response).await;
    let meeting_types = json!([first, second]);
    assert_eq!(public["meetingTypes"], meeting_types);
    assert_eq!(
        public["owner"],
        json!({ "displayName": "Кирилл Куверин", "initials": "КК" })
    );

    let cookie = sign_in(&app).await;
    let response = request(&app, "GET", TYPES, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(read_json(response).await["meetingTypes"], meeting_types);
}

#[tokio::test]
async fn public_profile_is_read_from_sqlite_on_each_request() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let app = okoshko_backend::app(&database, TEST_PASSWORD.to_owned()).unwrap();
    assert_eq!(
        request(&app, "GET", PUBLIC, "", "").await.status(),
        StatusCode::OK
    );
    rusqlite::Connection::open(database)
        .unwrap()
        .execute(
            "UPDATE owners SET display_name = ' Анна   Соколова ', bio = 'Веду консультации' WHERE slug = 'kiriyk'",
            [],
        )
        .unwrap();

    let response = request(&app, "GET", PUBLIC, "", "").await;
    assert_eq!(
        read_json(response).await["owner"],
        json!({
            "displayName": " Анна   Соколова ",
            "initials": "АС",
            "bio": "Веду консультации"
        })
    );
    assert_eq!(
        request(&app, "GET", "/api/unknown", "", "").await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn creation_distinguishes_invalid_json_and_field_errors() {
    let directory = tempfile::tempdir().unwrap();
    let app = okoshko_backend::app(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
    )
    .unwrap();
    let cookie = sign_in(&app).await;

    assert_eq!(
        request(&app, "POST", TYPES, &cookie, "{").await.status(),
        StatusCode::BAD_REQUEST
    );
    for (body, errors) in [
        (
            json!({}),
            json!([
                {"field": "title", "code": "required"},
                {"field": "durationMinutes", "code": "required"}
            ]),
        ),
        (
            json!({"title": " ", "description": 5, "durationMinutes": "30"}),
            json!([
                {"field": "title", "code": "required"},
                {"field": "description", "code": "invalid_type"},
                {"field": "durationMinutes", "code": "invalid_type"}
            ]),
        ),
        (
            json!({"title": "я".repeat(101), "description": "я".repeat(1001), "durationMinutes": 75}),
            json!([
                {"field": "title", "code": "too_long"},
                {"field": "description", "code": "too_long"},
                {"field": "durationMinutes", "code": "not_allowed"}
            ]),
        ),
        (
            json!({"title": "Встреча", "durationMinutes": -15}),
            json!([
                {"field": "durationMinutes", "code": "out_of_range"}
            ]),
        ),
        (
            json!({"title": "Встреча", "durationMinutes": 31}),
            json!([
                {"field": "durationMinutes", "code": "invalid_step"}
            ]),
        ),
    ] {
        let response = request(&app, "POST", TYPES, &cookie, &body.to_string()).await;
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}"
        );
        assert_eq!(read_json(response).await, json!({ "errors": errors }));
    }
    let fractional = request(
        &app,
        "POST",
        TYPES,
        &cookie,
        r#"{"title":"Встреча","durationMinutes":30.0000000000000001}"#,
    )
    .await;
    assert_eq!(fractional.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(fractional).await,
        json!({"errors": [{"field": "durationMinutes", "code": "invalid_type"}]})
    );
    let public = read_json(request(&app, "GET", PUBLIC, "", "").await).await;
    assert_eq!(public["meetingTypes"], json!([]));

    let title = "я".repeat(100);
    let description = "я".repeat(1000);
    let valid = create(
        &app,
        &cookie,
        json!({
            "title": format!(" {title} "),
            "description": format!(" {description} "),
            "durationMinutes": 45
        }),
    )
    .await;
    assert_eq!(valid["title"], title);
    assert_eq!(valid["description"], description);
}

async fn create(app: &Router, cookie: &str, body: Value) -> Value {
    let response = request(app, "POST", TYPES, cookie, &body.to_string()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn saved_durations_apply_only_to_new_meeting_types() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let app = okoshko_backend::app(&database, TEST_PASSWORD.to_owned()).unwrap();
    let cookie = sign_in(&app).await;
    let existing = create(
        &app,
        &cookie,
        json!({"title": "Встреча", "durationMinutes": 45}),
    )
    .await;

    assert_eq!(
        request(
            &app,
            "PUT",
            DURATIONS,
            &cookie,
            r#"{"availableDurations":[75,720]}"#
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    drop(app);

    let app = okoshko_backend::app(&database, TEST_PASSWORD.to_owned()).unwrap();
    let cookie = sign_in(&app).await;
    let settings = read_json(request(&app, "GET", TYPES, &cookie, "").await).await;
    assert_eq!(settings["availableDurations"], json!([75, 720]));
    let rejected = request(
        &app,
        "POST",
        TYPES,
        &cookie,
        r#"{"title":"Встреча","durationMinutes":45}"#,
    )
    .await;
    assert_eq!(rejected.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(rejected).await,
        json!({"errors":[{"field":"durationMinutes","code":"not_allowed"}]})
    );
    let new_type = create(
        &app,
        &cookie,
        json!({"title": "Новая встреча", "durationMinutes": 75}),
    )
    .await;
    let guest = read_json(request(&app, "GET", PUBLIC, "", "").await).await;
    assert_eq!(guest["meetingTypes"], json!([existing, new_type]));
}

#[tokio::test]
async fn duration_updates_require_sign_in_and_report_field_errors() {
    let directory = tempfile::tempdir().unwrap();
    let app = okoshko_backend::app(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
    )
    .unwrap();
    assert_eq!(
        request(&app, "PUT", DURATIONS, "", "{").await.status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = sign_in(&app).await;
    assert_eq!(
        request(&app, "PUT", DURATIONS, &cookie, "{").await.status(),
        StatusCode::BAD_REQUEST
    );
    for (input, field, code) in [
        ("{}", "availableDurations", "required"),
        (
            r#"{"availableDurations":"15"}"#,
            "availableDurations",
            "invalid_type",
        ),
        (
            r#"{"availableDurations":[]}"#,
            "availableDurations",
            "required",
        ),
        (
            r#"{"availableDurations":[15,15]}"#,
            "availableDurations.1",
            "duplicate",
        ),
        (
            r#"{"availableDurations":[720,721]}"#,
            "availableDurations.1",
            "out_of_range",
        ),
        (
            r#"{"availableDurations":[14]}"#,
            "availableDurations.0",
            "out_of_range",
        ),
        (
            r#"{"availableDurations":[16]}"#,
            "availableDurations.0",
            "invalid_step",
        ),
        (
            r#"{"availableDurations":[15.5]}"#,
            "availableDurations.0",
            "invalid_type",
        ),
    ] {
        let response = request(&app, "PUT", DURATIONS, &cookie, input).await;
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{input}"
        );
        assert_eq!(
            read_json(response).await,
            json!({"errors":[{"field":field,"code":code}]})
        );
    }
    let settings = read_json(request(&app, "GET", TYPES, &cookie, "").await).await;
    assert_eq!(settings["availableDurations"], json!([15, 30, 45, 60]));
}

#[tokio::test]
async fn slots_follow_the_moscow_date_and_fit_the_whole_meeting() {
    let directory = tempfile::tempdir().unwrap();
    let seconds = Arc::new(AtomicU64::new(1_796_417_999)); // 4 декабря, 23:59:59 МСК.
    let clock = seconds.clone();
    let app = okoshko_backend::app_with_clock(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
        move || UNIX_EPOCH + Duration::from_secs(clock.load(Ordering::Relaxed)),
    )
    .unwrap();
    let cookie = sign_in(&app).await;
    let meeting = create(
        &app,
        &cookie,
        json!({"title":"Встреча","durationMinutes":45}),
    )
    .await;
    let path = format!(
        "/api/meeting-types/{}/slots",
        meeting["id"].as_str().unwrap()
    );

    assert_eq!(
        request(&app, "GET", "/api/meeting-types/unknown/slots", "", "")
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let response = request(&app, "GET", &path, "", "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let days = read_json(response).await;
    assert_eq!(
        days.as_array()
            .unwrap()
            .iter()
            .map(|day| day["date"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "2026-12-05",
            "2026-12-06",
            "2026-12-07",
            "2026-12-08",
            "2026-12-09",
            "2026-12-10",
            "2026-12-11",
            "2026-12-12",
            "2026-12-13",
            "2026-12-14",
            "2026-12-15",
            "2026-12-16",
            "2026-12-17",
            "2026-12-18",
        ]
    );
    let starts = days[0]["starts"].as_array().unwrap();
    assert_eq!(starts.len(), 46);
    assert_eq!(starts[0], "2026-12-05T08:00:00+03:00");
    let timestamps: Vec<_> = starts
        .iter()
        .map(|start| chrono::DateTime::parse_from_rfc3339(start.as_str().unwrap()).unwrap())
        .collect();
    assert!(
        timestamps
            .windows(2)
            .all(|pair| pair[1] - pair[0] == chrono::TimeDelta::minutes(15))
    );
    assert_eq!(starts[45], "2026-12-05T19:15:00+03:00");
    assert_eq!(days[13]["starts"][45], "2026-12-18T19:15:00+03:00");

    seconds.fetch_add(1, Ordering::Relaxed);
    let after_midnight = read_json(request(&app, "GET", &path, "", "").await).await;
    assert_eq!(after_midnight.as_array().unwrap().len(), 14);
    assert_eq!(after_midnight[0]["date"], "2026-12-06");
    assert_eq!(after_midnight[13]["date"], "2026-12-19");
}
