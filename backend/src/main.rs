use async_trait::async_trait;
use axum_extra::extract::CookieJar;
use headers::Host;
use http::Method;
use okoshko_api::{
    apis::{
        ErrorHandler,
        health::{CheckHealthResponse, Health},
    },
    models, server,
};

#[derive(Clone, Copy)]
struct Api;

impl AsRef<Api> for Api {
    fn as_ref(&self) -> &Api {
        self
    }
}

impl ErrorHandler for Api {}

#[async_trait]
impl Health for Api {
    async fn check_health(
        &self,
        _method: &Method,
        _host: &Host,
        _cookies: &CookieJar,
    ) -> Result<CheckHealthResponse, ()> {
        Ok(CheckHealthResponse::Status200_TheRequestHasSucceeded(
            models::Health::new("ok".to_owned()),
        ))
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = server::new(Api);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("Окошко API: http://{}", listener.local_addr()?);
    axum::serve(listener, app).await
}
