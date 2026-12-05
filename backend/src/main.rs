use std::{env, fs, path::PathBuf};

use okoshko_backend::app;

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

    let app = app(&database, password)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("Окошко API: http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
