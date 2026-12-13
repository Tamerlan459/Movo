use std::{env, net::SocketAddr};

pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub web_origin: axum::http::HeaderValue,
    pub cookie_secure: bool,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub google_redirect_uri: Option<String>,
    pub frontend_url: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| anyhow::anyhow!("DATABASE_URL is required"))?;

        if !database_url.starts_with("postgres://")
            && !database_url.starts_with("postgresql://")
        {
            anyhow::bail!("DATABASE_URL must use PostgreSQL");
        }

        let bind_addr = env::var("BIND_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
            .parse::<SocketAddr>()?;

        let origin = env::var("WEB_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:8080".to_owned());
        let web_origin = origin.parse::<axum::http::HeaderValue>()?;
        let cookie_secure = env::var("COOKIE_SECURE")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(true);

        let google_client_id = env::var("GOOGLE_CLIENT_ID").ok().filter(|v| !v.trim().is_empty());
        let google_client_secret = env::var("GOOGLE_CLIENT_SECRET").ok().filter(|v| !v.trim().is_empty());
        let google_redirect_uri = env::var("GOOGLE_REDIRECT_URI").ok().filter(|v| !v.trim().is_empty());
        let frontend_url = env::var("FRONTEND_URL").unwrap_or_else(|_| origin.clone());

        if google_client_id.is_some() != google_client_secret.is_some()
            || google_client_id.is_some() != google_redirect_uri.is_some()
        {
            anyhow::bail!("Google OAuth settings must be configured together");
        }
        if !frontend_url.starts_with("https://") && !frontend_url.starts_with("http://localhost") {
            anyhow::bail!("FRONTEND_URL must use HTTPS outside local development");
        }

        Ok(Self {
            database_url,
            bind_addr,
            web_origin,
            cookie_secure,
            google_client_id,
            google_client_secret,
            google_redirect_uri,
            frontend_url,
        })
    }
}
