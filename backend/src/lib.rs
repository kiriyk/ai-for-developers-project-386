mod booking;
mod meeting_type;
mod slots;
mod store;
mod validation;

use std::{path::Path, sync::Arc, time::SystemTime};

use async_trait::async_trait;
use axum::{
    Json, Router,
    body::Body,
    extract::{FromRequest, FromRequestParts, MatchedPath, Path as RoutePath, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get_service,
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use chrono::{DateTime, Utc};
use chrono_tz::Europe::Moscow;
use headers::Host;
use http::{HeaderValue, Method, StatusCode, header};
use okoshko_api::{
    apis::{
        CookieAuthentication, ErrorHandler,
        booking::{Booking, CreateBookingResponse, GetBookingPageResponse, GetSlotsResponse},
        health::{CheckHealthResponse, Health},
        manage::{
            Manage, ManageCreateMeetingTypeResponse, ManageListBookingsResponse,
            ManageListMeetingTypesResponse, ManageSignInResponse,
            ManageUpdateAvailableDurationsResponse,
        },
    },
    models, server,
};
use serde_json::Value;
use slots::Interval;
use store::{AppError, BookingResult, Store};
use subtle::ConstantTimeEq;
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

const BOOKINGS_ROUTE: &str = "/api/bookings";
const SESSION_COOKIE: &str = "okoshko_owner";
const MEETING_TYPES_ROUTE: &str = "/api/{slug}/manage/meeting-types";
const AVAILABLE_DURATIONS_ROUTE: &str = "/api/{slug}/manage/available-durations";

enum OwnerAuth {
    Open,
    Password { password: String, token: String },
}

impl OwnerAuth {
    fn allows_access(&self, cookies: &CookieJar, key: &str) -> bool {
        match self {
            Self::Open => true,
            Self::Password { token, .. } => cookies.get(key).is_some_and(|cookie| {
                bool::from(cookie.value().as_bytes().ct_eq(token.as_bytes()))
            }),
        }
    }
}

#[derive(Clone)]
struct Api {
    store: Store,
    auth: Arc<OwnerAuth>,
    clock: Arc<dyn Fn() -> SystemTime + Send + Sync>,
}

impl AsRef<Api> for Api {
    fn as_ref(&self) -> &Api {
        self
    }
}

#[async_trait]
impl ErrorHandler<AppError> for Api {
    async fn handle_error(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        error: AppError,
    ) -> Result<Response, StatusCode> {
        Err(internal_error(error))
    }
}

#[async_trait]
impl Health<AppError> for Api {
    async fn check_health(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<CheckHealthResponse, AppError> {
        Ok(CheckHealthResponse::Status200_TheRequestHasSucceeded(
            models::Health::new("ok".to_owned()),
        ))
    }
}

#[async_trait]
impl Booking<AppError> for Api {
    async fn get_booking_page(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        params: &models::GetBookingPagePathParams,
    ) -> Result<GetBookingPageResponse, AppError> {
        use GetBookingPageResponse::*;
        let slug = params.slug.clone();
        let page = self
            .store
            .run(move |connection| {
                let Some(owner) = store::owner(connection, &slug)? else {
                    return Ok(None);
                };
                let meeting_types = store::meeting_types(connection, &slug)?;
                Ok(Some(models::BookingPage::new(owner, meeting_types)))
            })
            .await?;
        Ok(match page {
            Some(page) => Status200_TheRequestHasSucceeded(page),
            None => Status404_TheServerCannotFindTheRequestedResource,
        })
    }

    async fn get_slots(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        params: &models::GetSlotsPathParams,
    ) -> Result<GetSlotsResponse, AppError> {
        use GetSlotsResponse::*;
        let now = (self.clock)();
        let id = params.meeting_type_id.clone();
        let availability = self
            .store
            .run(move |connection| {
                let Some(schedule) = store::meeting_schedule(connection, &id)? else {
                    return Ok(None);
                };
                let occupied = store::occupied_intervals(
                    connection,
                    &schedule.owner_slug,
                    Interval {
                        start: DateTime::<Utc>::from(now).timestamp(),
                        end: i64::MAX,
                    },
                )?;
                Ok(Some((schedule.duration_minutes, occupied)))
            })
            .await?;
        let Some((duration, occupied)) = availability else {
            return Ok(Status404_TheServerCannotFindTheRequestedResource);
        };
        let days = slots::booking_dates(now)
            .map(|date| {
                let starts = slots::starts_on(date, duration)
                    .filter(|start| {
                        let candidate = Interval::new(*start, duration);
                        !occupied.iter().any(|interval| candidate.overlaps(interval))
                    })
                    .map(slots::format_start)
                    .collect();
                models::SlotDay::new(date.to_string(), starts)
            })
            .collect();
        Ok(Status200_TheRequestHasSucceeded(days))
    }

    async fn create_booking(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        body: &models::NewBooking,
    ) -> Result<CreateBookingResponse, AppError> {
        use CreateBookingResponse::*;
        let now = (self.clock)();
        let Ok(start) = DateTime::parse_from_rfc3339(&body.starts_at) else {
            return Ok(Status422_ClientError(validation::failure(
                "startsAt",
                "invalid_format",
            )));
        };
        let start = start.with_timezone(&Moscow);
        let input = body.clone();
        let result = self
            .store
            .run(move |connection| store::reserve(connection, input, now, start))
            .await?;
        Ok(match result {
            BookingResult::Created => {
                Status201_TheRequestHasSucceededAndANewResourceHasBeenCreatedAsAResult
            }
            BookingResult::TypeNotFound => Status404_TheServerCannotFindTheRequestedResource,
            BookingResult::InvalidStart(code) => {
                Status422_ClientError(validation::failure("startsAt", code))
            }
            BookingResult::SlotTaken => {
                Status409_TheRequestConflictsWithTheCurrentStateOfTheServer(validation::failure(
                    "startsAt",
                    "slot_taken",
                ))
            }
        })
    }
}

#[async_trait]
impl CookieAuthentication for Api {
    type Claims = ();

    async fn extract_claims_from_cookie(&self, cookies: &CookieJar, key: &str) -> Option<()> {
        self.auth.allows_access(cookies, key).then_some(())
    }
}

#[async_trait]
impl Manage<AppError> for Api {
    type Claims = ();

    async fn manage_sign_in(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        params: &models::ManageSignInPathParams,
        credentials: &models::OwnerLogin,
    ) -> Result<ManageSignInResponse, AppError> {
        use ManageSignInResponse::*;
        let slug = params.slug.clone();
        if self
            .store
            .run(move |connection| store::owner(connection, &slug))
            .await?
            .is_none()
        {
            return Ok(Status404_TheServerCannotFindTheRequestedResource);
        }
        let OwnerAuth::Password { password, token } = self.auth.as_ref() else {
            return Ok(Status401_AccessIsUnauthorized);
        };
        if !bool::from(password.as_bytes().ct_eq(credentials.password.as_bytes())) {
            return Ok(Status401_AccessIsUnauthorized);
        }

        let cookie = Cookie::build((SESSION_COOKIE, token.as_str()))
            .path(format!("/api/{}/manage", params.slug))
            .http_only(true)
            .secure(true)
            .same_site(SameSite::Strict)
            .build();
        Ok(Status204_ThereIsNoContentToSendForThisRequest {
            set_cookie: cookie.to_string(),
        })
    }

    async fn manage_list_bookings(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        params: &models::ManageListBookingsPathParams,
    ) -> Result<ManageListBookingsResponse, AppError> {
        use ManageListBookingsResponse::*;
        let slug = params.slug.clone();
        let now = DateTime::from((self.clock)());
        let list = self
            .store
            .run(move |connection| {
                if store::owner(connection, &slug)?.is_none() {
                    return Ok(None);
                }
                Ok(Some(store::upcoming_bookings(connection, &slug, now)?))
            })
            .await?;
        Ok(match list {
            Some(bookings) => Status200_TheRequestHasSucceeded(bookings),
            None => Status404_TheServerCannotFindTheRequestedResource,
        })
    }

    async fn manage_list_meeting_types(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        params: &models::ManageListMeetingTypesPathParams,
    ) -> Result<ManageListMeetingTypesResponse, AppError> {
        use ManageListMeetingTypesResponse::*;
        let slug = params.slug.clone();
        let list = self
            .store
            .run(move |connection| {
                let Some(durations) = store::available_durations(connection, &slug)? else {
                    return Ok(None);
                };
                let types = store::meeting_types(connection, &slug)?;
                Ok(Some(models::MeetingTypeList::new(durations, types)))
            })
            .await?;
        Ok(match list {
            Some(list) => Status200_TheRequestHasSucceeded(list),
            None => Status404_TheServerCannotFindTheRequestedResource,
        })
    }

    async fn manage_create_meeting_type(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        params: &models::ManageCreateMeetingTypePathParams,
        body: &models::NewMeetingType,
    ) -> Result<ManageCreateMeetingTypeResponse, AppError> {
        use ManageCreateMeetingTypeResponse::*;
        let slug = params.slug.clone();
        let input = body.clone();
        let meeting_type = self
            .store
            .run(move |connection| store::create_meeting_type(connection, &slug, input))
            .await?;
        Ok(match meeting_type {
            Some(meeting_type) => {
                Status201_TheRequestHasSucceededAndANewResourceHasBeenCreatedAsAResult(meeting_type)
            }
            None => Status422_ClientError(validation::failure("durationMinutes", "not_allowed")),
        })
    }

    async fn manage_update_available_durations(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
        _claims: &Self::Claims,
        params: &models::ManageUpdateAvailableDurationsPathParams,
        body: &models::AvailableDurations,
    ) -> Result<ManageUpdateAvailableDurationsResponse, AppError> {
        use ManageUpdateAvailableDurationsResponse::*;
        let slug = params.slug.clone();
        let durations = body.available_durations.clone();
        let updated = self
            .store
            .run(move |connection| store::set_available_durations(connection, &slug, &durations))
            .await?;
        Ok(if updated {
            Status204_ThereIsNoContentToSendForThisRequest
        } else {
            Status404_TheServerCannotFindTheRequestedResource
        })
    }
}

fn internal_error(error: AppError) -> StatusCode {
    eprintln!("API error: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}

async fn normalize_request(
    State(api): State<Api>,
    matched: MatchedPath,
    cookies: CookieJar,
    request: Request,
    next: Next,
) -> Response {
    let creating_type = matched.as_str() == MEETING_TYPES_ROUTE && request.method() == Method::POST;
    let updating_durations =
        matched.as_str() == AVAILABLE_DURATIONS_ROUTE && request.method() == Method::PUT;
    let creating_booking = matched.as_str() == BOOKINGS_ROUTE && request.method() == Method::POST;
    if !creating_type && !updating_durations && !creating_booking {
        return next.run(request).await;
    }

    // The generated handler checks authentication after its body extractor.
    if !creating_booking && !api.auth.allows_access(&cookies, SESSION_COOKIE) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    // Normalize before typed extraction so validation can report individual fields.
    let (mut parts, body) = request.into_parts();
    let json = Json::<Value>::from_request(Request::from_parts(parts.clone(), body), &()).await;
    let Json(body) = match json {
        Ok(json) => json,
        Err(rejection) => return rejection.into_response(),
    };
    let normalized = if creating_booking {
        booking::normalize(body).map(|input| serde_json::to_vec(&input))
    } else if creating_type {
        let RoutePath(slug) = match RoutePath::<String>::from_request_parts(&mut parts, &()).await {
            Ok(path) => path,
            Err(rejection) => return rejection.into_response(),
        };
        let durations = match api
            .store
            .run(move |connection| store::available_durations(connection, &slug))
            .await
        {
            Ok(Some(durations)) => durations,
            Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(error) => return internal_error(error).into_response(),
        };
        meeting_type::normalize(body, &durations).map(|input| serde_json::to_vec(&input))
    } else {
        meeting_type::normalize_available_durations(body).map(|input| serde_json::to_vec(&input))
    };
    let body = match normalized {
        Ok(input) => input.expect("validated input is serializable"),
        Err(errors) => return (StatusCode::UNPROCESSABLE_ENTITY, Json(errors)).into_response(),
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    next.run(Request::from_parts(parts, Body::from(body))).await
}

async fn no_cache(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub fn app(database_path: &Path, password: impl Into<Option<String>>) -> Result<Router, AppError> {
    app_with_clock(database_path, password, SystemTime::now)
}

pub fn with_frontend(app: Router, directory: &Path) -> Result<Router, AppError> {
    let index = directory.join("index.html");
    if !index.is_file() {
        return Err(format!("Frontend build is missing {}", index.display()).into());
    }
    let page = get_service(ServeFile::new(index));
    let frontend = Router::new()
        .route("/", page.clone())
        .route("/{slug}", page.clone())
        .route("/{slug}/", page.clone())
        .route("/{slug}/manage", page.clone())
        .route("/{slug}/manage/", page)
        .nest_service("/assets", ServeDir::new(directory.join("assets")))
        .nest_service("/brand", ServeDir::new(directory.join("brand")))
        .route_layer(middleware::from_fn(|request: Request, next: Next| async {
            if request.uri().path().split('/').nth(1) == Some("api") {
                return StatusCode::NOT_FOUND.into_response();
            }
            next.run(request).await
        }));
    Ok(app.fallback_service(frontend))
}

pub fn app_with_clock(
    database_path: &Path,
    password: impl Into<Option<String>>,
    clock: impl Fn() -> SystemTime + Send + Sync + 'static,
) -> Result<Router, AppError> {
    let auth = match password.into() {
        Some(password) if password.is_empty() => {
            return Err("OKOSHKO_OWNER_PASSWORD must not be empty".into());
        }
        Some(password) => OwnerAuth::Password {
            password,
            token: Uuid::new_v4().to_string(),
        },
        None => OwnerAuth::Open,
    };
    let api = Api {
        store: Store::open(database_path)?,
        auth: Arc::new(auth),
        clock: Arc::new(clock),
    };
    Ok(server::new(api.clone())
        .route_layer(middleware::from_fn_with_state(api, normalize_request))
        .route_layer(middleware::map_response(no_cache)))
}
