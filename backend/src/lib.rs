mod meeting_type;
mod store;

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use axum::{
    Json, Router,
    body::Body,
    extract::{FromRequest, MatchedPath, Request, State},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use headers::Host;
use http::{HeaderValue, Method, StatusCode, header};
use okoshko_api::{
    apis::{
        CookieAuthentication, ErrorHandler,
        booking::{Booking, GetBookingPageResponse},
        health::{CheckHealthResponse, Health},
        manage::{
            Manage, ManageCreateMeetingTypeResponse, ManageListMeetingTypesResponse,
            ManageSignInResponse,
        },
    },
    models, server,
};
use serde_json::Value;
use store::{AppError, Store};
use subtle::ConstantTimeEq;
use uuid::Uuid;

const SESSION_COOKIE: &str = "okoshko_owner";
const MEETING_TYPES_ROUTE: &str = "/api/{slug}/manage/meeting-types";

struct OwnerAuth {
    password: String,
    token: String,
}

impl OwnerAuth {
    fn has_session(&self, cookies: &CookieJar, key: &str) -> bool {
        cookies.get(key).is_some_and(|cookie| {
            bool::from(cookie.value().as_bytes().ct_eq(self.token.as_bytes()))
        })
    }
}

#[derive(Clone)]
struct Api {
    store: Store,
    auth: Arc<OwnerAuth>,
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
        eprintln!("API error: {error}");
        Err(StatusCode::INTERNAL_SERVER_ERROR)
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
}

#[async_trait]
impl CookieAuthentication for Api {
    type Claims = ();

    async fn extract_claims_from_cookie(&self, cookies: &CookieJar, key: &str) -> Option<()> {
        self.auth.has_session(cookies, key).then_some(())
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
        if !bool::from(
            self.auth
                .password
                .as_bytes()
                .ct_eq(credentials.password.as_bytes()),
        ) {
            return Ok(Status401_AccessIsUnauthorized);
        }

        let cookie = Cookie::build((SESSION_COOKIE, self.auth.token.as_str()))
            .path(format!("/api/{}/manage", params.slug))
            .http_only(true)
            .secure(true)
            .same_site(SameSite::Strict)
            .build();
        Ok(Status204_ThereIsNoContentToSendForThisRequest {
            set_cookie: cookie.to_string(),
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
        let types = self
            .store
            .run(move |connection| {
                if store::owner(connection, &slug)?.is_none() {
                    return Ok(None);
                }
                store::meeting_types(connection, &slug).map(Some)
            })
            .await?;
        Ok(match types {
            Some(types) => Status200_TheRequestHasSucceeded(models::MeetingTypeList::new(
                types,
                meeting_type::AVAILABLE_DURATIONS.to_vec(),
            )),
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
            None => Status404_TheServerCannotFindTheRequestedResource,
        })
    }
}

async fn normalize_meeting_type_request(
    State(auth): State<Arc<OwnerAuth>>,
    matched: MatchedPath,
    cookies: CookieJar,
    request: Request,
    next: Next,
) -> Response {
    if matched.as_str() != MEETING_TYPES_ROUTE || request.method() != Method::POST {
        return next.run(request).await;
    }

    // The generated handler checks authentication after its body extractor.
    if !auth.has_session(&cookies, SESSION_COOKIE) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    // Normalize before typed extraction so validation can report individual fields.
    let (mut parts, body) = request.into_parts();
    let json = Json::<Value>::from_request(Request::from_parts(parts.clone(), body), &()).await;
    let Json(body) = match json {
        Ok(json) => json,
        Err(rejection) => return rejection.into_response(),
    };
    let normalized = match meeting_type::normalize(body) {
        Ok(input) => input,
        Err(errors) => return (StatusCode::UNPROCESSABLE_ENTITY, Json(errors)).into_response(),
    };
    let body = serde_json::to_vec(&normalized).expect("meeting type is serializable");
    parts.headers.remove(header::CONTENT_LENGTH);
    next.run(Request::from_parts(parts, Body::from(body))).await
}

async fn no_cache(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub fn app(database_path: &Path, password: String) -> Result<Router, AppError> {
    if password.is_empty() {
        return Err("OKOSHKO_OWNER_PASSWORD must not be empty".into());
    }
    let auth = Arc::new(OwnerAuth {
        password,
        token: Uuid::new_v4().to_string(),
    });
    let api = Api {
        store: Store::open(database_path)?,
        auth: auth.clone(),
    };
    Ok(server::new(api)
        .route_layer(middleware::from_fn_with_state(
            auth,
            normalize_meeting_type_request,
        ))
        .route_layer(middleware::map_response(no_cache)))
}
