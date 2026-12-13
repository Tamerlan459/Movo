use std::{env, net::SocketAddr};

pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub web_origin: axum::http::HeaderValue,
    pub cookie_secure: bool,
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

        Ok(Self {
            database_url,
            bind_addr,
            web_origin,
            cookie_secure,
        })
    }
}
