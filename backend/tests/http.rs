use std::{
    fs,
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

#[tokio::test]
async fn axum_serves_the_frontend_and_preserves_api_responses() {
    let directory = tempfile::tempdir().unwrap();
    let frontend = directory.path().join("dist");
    fs::create_dir_all(frontend.join("assets")).unwrap();
    fs::create_dir_all(frontend.join("brand")).unwrap();
    let html = "<!doctype html><div id=\"root\"></div>";
    fs::write(frontend.join("index.html"), html).unwrap();
    fs::write(frontend.join("assets/app.css"), "body {}").unwrap();
    fs::write(frontend.join("brand/favicon.png"), b"favicon").unwrap();

    let app = okoshko_backend::app(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
    )
    .unwrap();
    let app = okoshko_backend::with_frontend(app, &frontend).unwrap();

    for path in ["/", "/kiriyk", "/kiriyk/manage", "/kiriyk/manage/"] {
        let response = request(&app, "GET", path, "", "").await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert!(
            response.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), html);
    }
    for (path, content_type) in [
        ("/assets/app.css", "text/css"),
        ("/brand/favicon.png", "image/png"),
    ] {
        let response = request(&app, "GET", path, "", "").await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
    }
    for path in [
        "/api",
        "/api/manage",
        "/api/missing/route",
        "/assets/missing.js",
    ] {
        assert_eq!(
            request(&app, "GET", path, "", "").await.status(),
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    assert_eq!(
        read_json(request(&app, "GET", "/api/health", "", "").await).await,
        json!({"status":"ok"})
    );
    assert_eq!(
        request(&app, "POST", TYPES, "", "").await.status(),
        StatusCode::UNAUTHORIZED
    );
}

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

#[tokio::test]
async fn request_parser_errors_have_plain_text_bodies() {
    let directory = tempfile::tempdir().unwrap();
    let app = okoshko_backend::app(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
    )
    .unwrap();
    let cookie = sign_in(&app).await;

    for (method, path, cookie) in [
        ("POST", BOOKINGS, ""),
        ("POST", SESSION, ""),
        ("POST", TYPES, cookie.as_str()),
        ("PUT", DURATIONS, cookie.as_str()),
    ] {
        let malformed = request(&app, method, path, cookie, "{").await;
        assert_text_error(malformed, StatusCode::BAD_REQUEST).await;

        let unsupported = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header(header::HOST, "localhost")
                    .header(header::COOKIE, cookie)
                    .header(header::CONTENT_TYPE, "text/plain")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_text_error(unsupported, StatusCode::UNSUPPORTED_MEDIA_TYPE).await;
    }

    let missing_password = request(&app, "POST", SESSION, "", "{}").await;
    assert_text_error(missing_password, StatusCode::UNPROCESSABLE_ENTITY).await;
}

async fn assert_text_error(response: Response, status: StatusCode) {
    assert_eq!(response.status(), status);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/plain; charset=utf-8"
    );
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert!(!std::str::from_utf8(&body).unwrap().is_empty());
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
async fn management_allows_reads_and_writes_without_a_configured_password() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let app = okoshko_backend::app(&database, None).unwrap();

    let response = request(&app, "GET", TYPES, "", "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = request(&app, "GET", UPCOMING, "", "").await;
    assert_eq!(response.status(), StatusCode::OK);

    let meeting = create(&app, "", json!({"title":"Знакомство","durationMinutes":30})).await;
    assert_eq!(meeting["title"], "Знакомство");

    let response = request(&app, "POST", SESSION, "", r#"{"password":""}"#).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(!response.headers().contains_key(header::SET_COOKIE));
}

#[test]
fn management_rejects_an_explicitly_empty_password() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let error = okoshko_backend::app(&database, String::new()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "OKOSHKO_OWNER_PASSWORD must not be empty"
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

const BOOKINGS: &str = "/api/bookings";
const UPCOMING: &str = "/api/kiriyk/manage/bookings";

async fn book(app: &Router, meeting: &Value, starts_at: &str) -> Response {
    let body = json!({
        "meetingTypeId": meeting["id"],
        "startsAt": starts_at,
        "name": "  Дарья Волкова  ",
        "email": " daria@example.com "
    });
    request(app, "POST", BOOKINGS, "", &body.to_string()).await
}

#[tokio::test]
async fn guest_booking_is_visible_only_in_the_owner_cabinet() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("test.sqlite3");
    let clock = || UNIX_EPOCH + Duration::from_secs(1_796_417_999);
    let app = okoshko_backend::app_with_clock(&database, TEST_PASSWORD.to_owned(), clock).unwrap();
    let cookie = sign_in(&app).await;
    let meeting = create(
        &app,
        &cookie,
        json!({"title":"Знакомство","durationMinutes":30}),
    )
    .await;
    let slot = "2026-12-05T10:00:00+03:00";

    let response = book(&app, &meeting, slot).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert!(
        to_bytes(response.into_body(), 1024)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        request(&app, "GET", UPCOMING, "", "").await.status(),
        StatusCode::UNAUTHORIZED
    );

    let restarted =
        okoshko_backend::app_with_clock(&database, TEST_PASSWORD.to_owned(), clock).unwrap();
    let cookie = sign_in(&restarted).await;
    let response = request(&restarted, "GET", UPCOMING, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let bookings = read_json(response).await;
    assert_eq!(bookings.as_array().unwrap().len(), 1);
    assert_eq!(bookings[0]["meetingTypeTitle"], "Знакомство");
    assert_eq!(bookings[0]["startsAt"], slot);
    assert_eq!(bookings[0]["name"], "Дарья Волкова");
    assert_eq!(bookings[0]["email"], "daria@example.com");

    let slots = format!(
        "/api/meeting-types/{}/slots",
        meeting["id"].as_str().unwrap()
    );
    for path in [PUBLIC, &slots, TYPES] {
        let data = read_json(request(&restarted, "GET", path, &cookie, "").await).await;
        let serialized = data.to_string();
        assert!(!serialized.contains("Дарья Волкова"));
        assert!(!serialized.contains("daria@example.com"));
    }
}

#[tokio::test]
async fn booking_validates_contact_fields_and_moscow_slot_boundaries() {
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
    let valid = json!({
        "meetingTypeId": meeting["id"],
        "startsAt": "2026-12-05T08:00:00+03:00",
        "name": "Дарья",
        "email": "daria@example.com"
    });
    let send = |body: Value| {
        let app = app.clone();
        async move { request(&app, "POST", BOOKINGS, "", &body.to_string()).await }
    };

    let response = request(&app, "POST", BOOKINGS, "", "{").await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = send(json!([])).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(response).await,
        json!({"errors":[{"field":"body","code":"invalid_type"}]})
    );
    let response = send(json!({})).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(response).await,
        json!({"errors":[
            {"field":"meetingTypeId","code":"required"},
            {"field":"startsAt","code":"required"},
            {"field":"name","code":"required"},
            {"field":"email","code":"required"}
        ]})
    );

    for (field, value, code) in [
        ("meetingTypeId", json!(1), "invalid_type"),
        ("name", json!(null), "invalid_type"),
        ("name", json!("  "), "required"),
        ("name", json!("Я".repeat(101)), "too_long"),
        ("email", json!("  "), "required"),
        ("email", json!("x".repeat(255)), "too_long"),
        ("email", json!("daria @example.com"), "invalid_format"),
        ("email", json!("daria@example..com"), "invalid_format"),
        ("startsAt", json!("2026-12-05T10:00:00"), "invalid_format"),
        (
            "startsAt",
            json!("2026-12-04T10:00:00+03:00"),
            "out_of_range",
        ),
        (
            "startsAt",
            json!("2026-12-19T10:00:00+03:00"),
            "out_of_range",
        ),
        (
            "startsAt",
            json!("2026-12-05T07:45:00+03:00"),
            "out_of_range",
        ),
        (
            "startsAt",
            json!("2026-12-05T19:30:00+03:00"),
            "out_of_range",
        ),
        (
            "startsAt",
            json!("2026-12-05T09:10:00+03:00"),
            "invalid_step",
        ),
        (
            "startsAt",
            json!("2026-12-05T09:15:01+03:00"),
            "invalid_step",
        ),
        (
            "startsAt",
            json!("2026-12-05T09:15:00.1+03:00"),
            "invalid_step",
        ),
        (
            "startsAt",
            json!("2026-12-05T09:14:60+03:00"),
            "invalid_step",
        ),
    ] {
        let mut body = valid.clone();
        body[field] = value.clone();
        let response = send(body).await;
        assert_eq!(
            response.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{field}/{code} for {value}"
        );
        assert_eq!(
            read_json(response).await,
            json!({"errors":[{"field":field,"code":code}]})
        );
    }

    let mut unknown = valid.clone();
    unknown["meetingTypeId"] = json!("unknown");
    assert_eq!(send(unknown).await.status(), StatusCode::NOT_FOUND);

    let mut last = valid.clone();
    last["startsAt"] = json!("2026-12-18T19:15:00+03:00");
    last["name"] = json!(format!("  {}  ", "Я".repeat(100)));
    last["email"] = json!(format!(
        " {}@{}.{}.{}.example ",
        "a".repeat(64),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(53)
    ));
    assert_eq!(send(last).await.status(), StatusCode::CREATED);

    seconds.fetch_add(1, Ordering::Relaxed);
    let response = send(valid).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        read_json(response).await,
        json!({"errors":[{"field":"startsAt","code":"out_of_range"}]})
    );
}

async fn starts_for(app: &Router, meeting: &Value) -> Vec<String> {
    let path = format!(
        "/api/meeting-types/{}/slots",
        meeting["id"].as_str().unwrap()
    );
    let response = request(app, "GET", &path, "", "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let days = read_json(response).await;
    serde_json::from_value(days[0]["starts"].clone()).unwrap()
}

#[tokio::test]
async fn bookings_block_overlaps_across_types_and_allow_adjacent_meetings() {
    let directory = tempfile::tempdir().unwrap();
    let seconds = Arc::new(AtomicU64::new(1_796_417_999));
    let clock = seconds.clone();
    let app = okoshko_backend::app_with_clock(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
        move || UNIX_EPOCH + Duration::from_secs(clock.load(Ordering::Relaxed)),
    )
    .unwrap();
    let cookie = sign_in(&app).await;
    let long = create(
        &app,
        &cookie,
        json!({"title":"Длинная","durationMinutes":45}),
    )
    .await;
    let short = create(
        &app,
        &cookie,
        json!({"title":"Короткая","durationMinutes":30}),
    )
    .await;
    let day = |time| format!("2026-12-05T{time}:00+03:00");

    assert_eq!(
        book(&app, &long, &day("10:00")).await.status(),
        StatusCode::CREATED
    );
    for (meeting, time) in [
        (&long, "10:00"),
        (&short, "09:45"),
        (&short, "10:00"),
        (&short, "10:15"),
        (&short, "10:30"),
    ] {
        let response = book(&app, meeting, &day(time)).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            read_json(response).await,
            json!({"errors":[{"field":"startsAt","code":"slot_taken"}]})
        );
    }

    let short_starts = starts_for(&app, &short).await;
    assert!(short_starts.contains(&day("09:30")));
    assert!(!short_starts.contains(&day("09:45")));
    assert!(short_starts.contains(&day("10:45")));
    let long_starts = starts_for(&app, &long).await;
    assert!(long_starts.contains(&day("09:15")));
    assert!(!long_starts.contains(&day("09:30")));
    assert!(long_starts.contains(&day("10:45")));

    for time in ["10:45", "09:30"] {
        assert_eq!(
            book(&app, &short, &day(time)).await.status(),
            StatusCode::CREATED
        );
    }

    let response = request(&app, "GET", UPCOMING, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let bookings = read_json(response).await;
    let starts: Vec<_> = bookings
        .as_array()
        .unwrap()
        .iter()
        .map(|booking| booking["startsAt"].as_str().unwrap())
        .collect();
    assert_eq!(starts, [day("09:30"), day("10:00"), day("10:45")]);

    let current_start = chrono::DateTime::parse_from_rfc3339(&day("10:00")).unwrap();
    seconds.store(current_start.timestamp() as u64, Ordering::Relaxed);
    let response = request(&app, "GET", UPCOMING, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let bookings = read_json(response).await;
    let upcoming: Vec<_> = bookings
        .as_array()
        .unwrap()
        .iter()
        .map(|booking| (&booking["startsAt"], &booking["meetingTypeTitle"]))
        .collect();
    assert_eq!(
        upcoming,
        [
            (&json!(day("10:00")), &json!("Длинная")),
            (&json!(day("10:45")), &json!("Короткая")),
        ]
    );
    seconds.fetch_add(1, Ordering::Relaxed);
    let response = request(&app, "GET", UPCOMING, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let bookings = read_json(response).await;
    assert_eq!(bookings.as_array().unwrap().len(), 1);
    assert_eq!(bookings[0]["startsAt"], day("10:45"));
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_cross_type_requests_can_reserve_only_one_overlapping_slot() {
    let directory = tempfile::tempdir().unwrap();
    let app = okoshko_backend::app_with_clock(
        &directory.path().join("test.sqlite3"),
        TEST_PASSWORD.to_owned(),
        || UNIX_EPOCH + Duration::from_secs(1_796_417_999),
    )
    .unwrap();
    let cookie = sign_in(&app).await;
    let long = create(
        &app,
        &cookie,
        json!({"title":"Длинная","durationMinutes":45}),
    )
    .await;
    let short = create(
        &app,
        &cookie,
        json!({"title":"Короткая","durationMinutes":30}),
    )
    .await;
    let long_start = "2026-12-05T10:00:00+03:00";
    let short_start = "2026-12-05T10:15:00+03:00";
    assert!(
        starts_for(&app, &long)
            .await
            .iter()
            .any(|slot| slot == long_start)
    );
    assert!(
        starts_for(&app, &short)
            .await
            .iter()
            .any(|slot| slot == short_start)
    );

    let (first, second) = tokio::join!(
        book(&app, &long, long_start),
        book(&app, &short, short_start)
    );
    let (winner, conflict) = if first.status() == StatusCode::CREATED {
        (long_start, second)
    } else {
        assert_eq!(second.status(), StatusCode::CREATED);
        (short_start, first)
    };
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        read_json(conflict).await,
        json!({"errors":[{"field":"startsAt","code":"slot_taken"}]})
    );
    let response = request(&app, "GET", UPCOMING, &cookie, "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let bookings = read_json(response).await;
    assert_eq!(bookings.as_array().unwrap().len(), 1);
    assert_eq!(bookings[0]["startsAt"], winner);
    for meeting in [&long, &short] {
        let starts = starts_for(&app, meeting).await;
        for removed in [long_start, short_start, "2026-12-05T10:30:00+03:00"] {
            assert!(starts.iter().all(|slot| slot != removed));
        }
        assert!(
            starts
                .iter()
                .any(|slot| slot == "2026-12-05T10:45:00+03:00")
        );
    }
}
