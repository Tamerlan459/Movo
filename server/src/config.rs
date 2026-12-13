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
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: Option<String>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url =
            env::var("DATABASE_URL").map_err(|_| anyhow::anyhow!("DATABASE_URL is required"))?;

        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            anyhow::bail!("DATABASE_URL must use PostgreSQL");
        }

        let bind_addr = env::var("BIND_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:8080".to_owned())
            .parse::<SocketAddr>()?;

        let origin = env::var("WEB_ORIGIN").unwrap_or_else(|_| "http://localhost:8080".to_owned());
        let web_origin = origin.parse::<axum::http::HeaderValue>()?;
        let cookie_secure = env::var("COOKIE_SECURE")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(true);

        let google_client_id = env::var("GOOGLE_CLIENT_ID")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let google_client_secret = env::var("GOOGLE_CLIENT_SECRET")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let google_redirect_uri = env::var("GOOGLE_REDIRECT_URI")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let frontend_url = env::var("FRONTEND_URL").unwrap_or_else(|_| origin.clone());

        if google_client_id.is_some() != google_client_secret.is_some()
            || google_client_id.is_some() != google_redirect_uri.is_some()
        {
            anyhow::bail!("Google OAuth settings must be configured together");
        }
        if !frontend_url.starts_with("https://") && !frontend_url.starts_with("http://localhost") {
            anyhow::bail!("FRONTEND_URL must use HTTPS outside local development");
        }

        let smtp_host = env::var("SMTP_HOST").ok().filter(|v| !v.trim().is_empty());
        let smtp_port = env::var("SMTP_PORT")
            .ok()
            .map(|v| v.parse::<u16>())
            .transpose()?;
        let smtp_username = env::var("SMTP_USERNAME")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let smtp_password = env::var("SMTP_PASSWORD")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let smtp_from = env::var("SMTP_FROM").ok().filter(|v| !v.trim().is_empty());
        let smtp_configured = [
            smtp_host.is_some(),
            smtp_port.is_some(),
            smtp_username.is_some(),
            smtp_password.is_some(),
            smtp_from.is_some(),
        ];
        if smtp_configured.iter().any(|v| *v) && smtp_configured.iter().any(|v| !*v) {
            anyhow::bail!("SMTP_HOST, SMTP_PORT, SMTP_USERNAME, SMTP_PASSWORD and SMTP_FROM must be configured together");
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
            smtp_host,
            smtp_port,
            smtp_username,
            smtp_password,
            smtp_from,
        })
    }
}
