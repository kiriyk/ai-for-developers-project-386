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
