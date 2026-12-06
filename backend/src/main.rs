use std::{env, fs, path::PathBuf};

use okoshko_backend::{app, with_frontend};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let password = env::var("OKOSHKO_OWNER_PASSWORD")
        .map_err(|_| "Set OKOSHKO_OWNER_PASSWORD before starting the server")?;
    let database = env::var_os("OKOSHKO_DATABASE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/okoshko.sqlite3"));
    if let Some(directory) = database
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        fs::create_dir_all(directory)?;
    }

    let mut app = app(&database, password)?;
    if let Some(directory) = env::var_os("OKOSHKO_FRONTEND_DIR") {
        app = with_frontend(app, &PathBuf::from(directory))?;
    }
    let address = match env::var("OKOSHKO_LISTEN_ADDR") {
        Ok(address) => address,
        Err(env::VarError::NotPresent) => "127.0.0.1:3000".to_owned(),
        Err(error) => return Err(error.into()),
    };
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Окошко слушает http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
