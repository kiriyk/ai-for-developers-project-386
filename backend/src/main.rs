use std::{env, fs, net::Ipv4Addr, path::PathBuf};

use okoshko_backend::{app, with_frontend};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let port = match env::var("PORT") {
        Ok(port) => port
            .parse::<u16>()
            .map_err(|_| "PORT must be an integer from 0 to 65535")?,
        Err(env::VarError::NotPresent) => 3000,
        Err(env::VarError::NotUnicode(_)) => return Err("PORT must be valid Unicode".into()),
    };
    let password = match env::var("OKOSHKO_OWNER_PASSWORD") {
        Ok(password) => Some(password),
        Err(env::VarError::NotPresent) => None,
        Err(env::VarError::NotUnicode(_)) => {
            return Err("OKOSHKO_OWNER_PASSWORD must be valid Unicode".into());
        }
    };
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
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    println!("Окошко слушает http://{}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
