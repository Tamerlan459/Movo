use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration as ChronoDuration, Utc};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;
use lettre::{message::Mailbox, transport::smtp::authentication::Credentials, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::AppState;

const SESSION_COOKIE: &str = "movo_session";
const SESSION_DAYS: i64 = 30;
const MAX_LOGIN_ATTEMPTS: i64 = 10;
const RESET_TOKEN_MINUTES: i64 = 30;

#[derive(Deserialize)]
struct RegisterRequest {
    email: String,
    display_name: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct UserResponse {
    id: Uuid,
    email: String,
    display_name: String,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: &'static str,
}

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorResponse { error: self.1 })).into_response()
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/auth/register", post(register))
        .route("/v1/auth/login", post(login))
        .route("/v1/auth/password/forgot", post(forgot_password))
        .route("/v1/auth/password/reset", post(reset_password))
        .route("/v1/auth/logout", post(logout))
        .route("/v1/auth/me", get(me))
        .route("/v1/auth/google", get(google_start))
        .route("/v1/auth/google/callback", get(google_callback))
        .route("/v1/conversations", post(create_conversation).get(list_conversations))
        .route("/v1/conversations/{conversation_id}/messages", get(list_messages).post(send_message))
        .route("/v1/conversations/{conversation_id}/receipts/delivered", post(mark_delivered))
        .route("/v1/conversations/{conversation_id}/receipts/read", post(mark_read))
        .route("/v1/conversations/{conversation_id}/receipts", get(list_receipts))
}

fn json_error(status: StatusCode, message: &'static str) -> ApiError {
    ApiError(status, message)
}

fn normalize_email(email: &str) -> Result<String, ApiError> {
    let value = email.trim().to_ascii_lowercase();
    if value.len() > 320
        || value.len() < 3
        || value.matches('@').count() != 1
        || value.starts_with('@')
        || value.ends_with('@')
        || value.chars().any(char::is_whitespace)
    {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_email"));
    }
    let (local, domain) = value.split_once('@').expect("validated email separator");
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_email"));
    }
    Ok(value)
}

fn validate_password(password: &str) -> Result<(), ApiError> {
    if password.chars().count() < 12 || password.len() > 128 {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "password_must_be_12_to_128_characters",
        ));
    }
    Ok(())
}

fn argon2id() -> Argon2<'static> {
    let params = Params::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

async fn hash_password(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        argon2id()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|_| ())
    })
    .await
    .map_err(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error"))?
    .map_err(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "password_hash_failed"))
}

async fn verify_password(password: String, encoded_hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        let Ok(parsed) = PasswordHash::new(&encoded_hash) else {
            return false;
        };
        argon2id()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

async fn create_session(pool: &PgPool, user_id: Uuid) -> Result<String, ApiError> {
    let mut random = [0_u8; 32];
    OsRng.fill_bytes(&mut random);
    let token = URL_SAFE_NO_PAD.encode(random);
    let token_hash = hash_token(&token);
    let expires_at = Utc::now() + ChronoDuration::days(SESSION_DAYS);

    sqlx::query(
        "INSERT INTO user_sessions (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(|error| {
        tracing::error!(%error, "session creation failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "session_creation_failed")
    })?;

    Ok(token)
}

fn session_cookie(token: &str, secure: bool) -> String {
    let secure_flag = if secure { "; Secure; Partitioned" } else { "" };
    let same_site = if secure { "None" } else { "Lax" };
    format!(
        "{SESSION_COOKIE}={token}; Path=/; Max-Age={}; HttpOnly; SameSite={same_site}{secure_flag}",
        SESSION_DAYS * 24 * 60 * 60
    )
}

fn clear_session_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure; Partitioned" } else { "" };
    let same_site = if secure { "None" } else { "Lax" };
    format!(
        "{SESSION_COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite={same_site}{secure_flag}"
    )
}

fn require_same_origin(headers: &HeaderMap, state: &AppState) -> Result<(), ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .ok_or_else(|| json_error(StatusCode::FORBIDDEN, "origin_required"))?;
    if origin != &state.web_origin {
        return Err(json_error(StatusCode::FORBIDDEN, "origin_not_allowed"));
    }
    Ok(())
}

fn session_token(headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        (name == SESSION_COOKIE && !value.is_empty()).then(|| value.to_owned())
    })
}

async fn current_user(pool: &PgPool, headers: &HeaderMap) -> Result<UserResponse, ApiError> {
    let token = session_token(headers)
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "not_authenticated"))?;
    let token_hash = hash_token(&token);

    let user = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT u.id, u.email, u.display_name
         FROM user_sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1
           AND s.revoked_at IS NULL
           AND s.expires_at > NOW()",
    )
    .bind(token_hash.clone())
    .fetch_optional(pool)
    .await
    .map_err(|error| {
        tracing::error!(%error, "session lookup failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?
    .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "not_authenticated"))?;

    sqlx::query("UPDATE user_sessions SET last_seen_at = NOW() WHERE token_hash = $1")
        .bind(token_hash)
        .execute(pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "session activity update failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;

    Ok(UserResponse {
        id: user.0,
        email: user.1,
        display_name: user.2,
    })
}

fn set_cookie(response: &mut Response, value: String) -> Result<(), ApiError> {
    let cookie = HeaderValue::from_str(&value)
        .map_err(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "cookie_error"))?;
    response.headers_mut().append(header::SET_COOKIE, cookie);
    Ok(())
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<RegisterRequest>,
) -> Result<Response, ApiError> {
    require_same_origin(&headers, &state)?;
    let email = normalize_email(&payload.email)?;
    validate_password(&payload.password)?;
    let display_name = payload.display_name.trim().to_owned();
    if display_name.is_empty() || display_name.chars().count() > 80 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_display_name"));
    }

    let password_hash = hash_password(payload.password).await?;
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "registration transaction failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let user_id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (email, display_name) VALUES ($1, $2) RETURNING id",
    )
    .bind(&email)
    .bind(&display_name)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        if error.as_database_error().is_some_and(|db| db.code().as_deref() == Some("23505")) {
            json_error(StatusCode::CONFLICT, "email_already_registered")
        } else {
            tracing::error!(%error, "user creation failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        }
    })?;

    sqlx::query(
        "INSERT INTO auth_identities (user_id, provider, provider_subject)
         VALUES ($1, 'password', $2)",
    )
    .bind(user_id)
    .bind(&email)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "password identity creation failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    sqlx::query("INSERT INTO password_credentials (user_id, password_hash) VALUES ($1, $2)")
        .bind(user_id)
        .bind(password_hash)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "password credential creation failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;

    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "registration commit failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let token = create_session(&state.db, user_id).await?;
    let body = Json(UserResponse {
        id: user_id,
        email,
        display_name,
    });
    let mut response = body.into_response();
    set_cookie(&mut response, session_cookie(&token, state.cookie_secure))?;
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

async fn record_login_attempt(pool: &PgPool, email: &str) -> Result<bool, ApiError> {
    let identifier_hash = Sha256::digest(email.as_bytes()).to_vec();
    let attempts = sqlx::query_scalar::<_, i64>(
        "INSERT INTO auth_rate_limits (identifier_hash, window_started_at, attempts)
         VALUES ($1, NOW(), 1)
         ON CONFLICT (identifier_hash) DO UPDATE SET
           attempts = CASE
             WHEN auth_rate_limits.window_started_at < NOW() - INTERVAL '15 minutes' THEN 1
             ELSE auth_rate_limits.attempts + 1
           END,
           window_started_at = CASE
             WHEN auth_rate_limits.window_started_at < NOW() - INTERVAL '15 minutes' THEN NOW()
             ELSE auth_rate_limits.window_started_at
           END
         RETURNING attempts",
    )
    .bind(identifier_hash)
    .fetch_one(pool)
    .await
    .map_err(|error| {
        tracing::error!(%error, "login rate limit update failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;
    Ok(attempts <= MAX_LOGIN_ATTEMPTS)
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    require_same_origin(&headers, &state)?;
    let email = normalize_email(&payload.email)?;
    if payload.password.is_empty() || payload.password.len() > 128 {
        return Err(json_error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    }
    if !record_login_attempt(&state.db, &email).await? {
        return Err(json_error(StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"));
    }

    let credentials = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT u.id, p.password_hash
         FROM users u
         JOIN password_credentials p ON p.user_id = u.id
         JOIN auth_identities i ON i.user_id = u.id
         WHERE u.email = $1 AND i.provider = 'password'
         LIMIT 1",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "credential lookup failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let Some((user_id, password_hash)) = credentials else {
        return Err(json_error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    };

    if !verify_password(payload.password, password_hash).await {
        return Err(json_error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    }

    sqlx::query("DELETE FROM auth_rate_limits WHERE identifier_hash = $1")
        .bind(Sha256::digest(email.as_bytes()).to_vec())
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "login attempt reset failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;

    let token = create_session(&state.db, user_id).await?;
    let user = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, email, display_name FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "user response lookup failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let mut response = Json(UserResponse {
        id: user.0,
        email: user.1,
        display_name: user.2,
    })
    .into_response();
    set_cookie(&mut response, session_cookie(&token, state.cookie_secure))?;
    Ok(response)
}


#[derive(Deserialize)]
struct ForgotPasswordRequest {
    email: String,
}

#[derive(Deserialize)]
struct ResetPasswordRequest {
    token: String,
    new_password: String,
}

#[derive(Serialize)]
struct GenericAccepted {
    message: &'static str,
}

async fn send_password_reset_email(
    state: &AppState,
    recipient: &str,
    token: &str,
) -> Result<(), String> {
    let (Some(host), Some(username), Some(password), Some(from), Some(port)) = (
        state.smtp_host.as_deref(),
        state.smtp_username.as_deref(),
        state.smtp_password.as_deref(),
        state.smtp_from.as_deref(),
        state.smtp_port,
    ) else {
        return Err("SMTP is not configured".to_owned());
    };

    let mut link = url::Url::parse(&state.frontend_url)
        .map_err(|_| "invalid frontend URL".to_owned())?;
    link.query_pairs_mut().append_pair("reset_token", token);

    let from: Mailbox = from.parse().map_err(|_| "invalid SMTP_FROM".to_owned())?;
    let to: Mailbox = recipient.parse().map_err(|_| "invalid recipient address".to_owned())?;
    let email = Message::builder()
        .from(from)
        .to(to)
        .subject("Сброс пароля Movo")
        .body(format!(
            "Получен запрос на сброс пароля Movo.\n\nОткройте ссылку в течение 30 минут:\n{}\n\nЕсли вы не запрашивали сброс, просто проигнорируйте это письмо.",
            link
        ))
        .map_err(|error| error.to_string())?;

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
        .map_err(|error| error.to_string())?
        .port(port)
        .credentials(Credentials::new(username.to_owned(), password.to_owned()))
        .build();
    mailer.send(email).await.map_err(|error| error.to_string())?;
    Ok(())
}

async fn forgot_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ForgotPasswordRequest>,
) -> Result<(StatusCode, Json<GenericAccepted>), ApiError> {
    require_same_origin(&headers, &state)?;
    let email = normalize_email(&payload.email)?;

    let email_hash = Sha256::digest(email.as_bytes()).to_vec();
    let allowed = sqlx::query_scalar::<_, i64>(
        "INSERT INTO password_reset_limits (identifier_hash, window_started_at, attempts)
         VALUES ($1, NOW(), 1)
         ON CONFLICT (identifier_hash) DO UPDATE SET
           attempts = CASE
             WHEN password_reset_limits.window_started_at < NOW() - INTERVAL '15 minutes' THEN 1
             ELSE password_reset_limits.attempts + 1
           END,
           window_started_at = CASE
             WHEN password_reset_limits.window_started_at < NOW() - INTERVAL '15 minutes' THEN NOW()
             ELSE password_reset_limits.window_started_at
           END
         RETURNING attempts"
    )
    .bind(email_hash)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "password reset rate limit failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })? <= 3;

    if allowed {
        let account = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT u.id, u.email FROM users u
             JOIN password_credentials p ON p.user_id = u.id
             WHERE u.email = $1"
        )
        .bind(&email)
        .fetch_optional(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "password reset account lookup failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;

        if let Some((user_id, recipient)) = account {
            let mut random = [0_u8; 32];
            OsRng.fill_bytes(&mut random);
            let token = URL_SAFE_NO_PAD.encode(random);
            let token_hash = hash_token(&token);
            sqlx::query(
                "UPDATE password_reset_tokens SET used_at = NOW()
                 WHERE user_id = $1 AND used_at IS NULL"
            )
            .bind(user_id)
            .execute(&state.db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "old reset token revocation failed");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            })?;

            sqlx::query(
                "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
                 VALUES ($1, $2, NOW() + ($3 * INTERVAL '1 minute'))"
            )
            .bind(user_id)
            .bind(token_hash.clone())
            .bind(RESET_TOKEN_MINUTES as f64)
            .execute(&state.db)
            .await
            .map_err(|error| {
                tracing::error!(%error, "reset token creation failed");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            })?;

            if let Err(error) = send_password_reset_email(&state, &recipient, &token).await {
                tracing::error!(%error, "password reset email delivery failed");
                let _ = sqlx::query(
                    "UPDATE password_reset_tokens SET used_at = NOW()
                     WHERE token_hash = $1 AND used_at IS NULL"
                )
                .bind(token_hash)
                .execute(&state.db)
                .await;
            }
        }
    }

    Ok((StatusCode::ACCEPTED, Json(GenericAccepted {
        message: "Если аккаунт существует, письмо для сброса пароля будет отправлено."
    })))
}

async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<ResetPasswordRequest>,
) -> Result<StatusCode, ApiError> {
    require_same_origin(&headers, &state)?;
    validate_password(&payload.new_password)?;
    if payload.token.len() < 32 || payload.token.len() > 128 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_or_expired_reset_token"));
    }

    let new_hash = hash_password(payload.new_password).await?;
    let token_hash = hash_token(&payload.token);
    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "password reset transaction failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let user_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > NOW()
         FOR UPDATE"
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "reset token lookup failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?
    .ok_or_else(|| json_error(StatusCode::BAD_REQUEST, "invalid_or_expired_reset_token"))?;

    sqlx::query(
        "UPDATE password_credentials SET password_hash = $1, changed_at = NOW()
         WHERE user_id = $2"
    )
    .bind(new_hash)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "password update failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    sqlx::query(
        "UPDATE password_reset_tokens SET used_at = NOW()
         WHERE user_id = $1 AND used_at IS NULL"
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "reset token consumption failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    sqlx::query(
        "UPDATE user_sessions SET revoked_at = NOW()
         WHERE user_id = $1 AND revoked_at IS NULL"
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "session revocation after password reset failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "password reset commit failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    Ok(StatusCode::NO_CONTENT)
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserResponse>, ApiError> {
    current_user(&state.db, &headers).await.map(Json)
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    require_same_origin(&headers, &state)?;
    if let Some(token) = session_token(&headers) {
        sqlx::query(
            "UPDATE user_sessions SET revoked_at = NOW()
             WHERE token_hash = $1 AND revoked_at IS NULL",
        )
        .bind(hash_token(&token))
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "session revocation failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    set_cookie(
        &mut response,
        clear_session_cookie(state.cookie_secure),
    )?;
    Ok(response)
}


#[derive(Deserialize)]
struct CreateConversationRequest {
    kind: String,
    title: Option<String>,
    member_ids: Vec<Uuid>,
}
#[derive(Serialize)]
struct ConversationResponse {
    id: Uuid,
    kind: String,
    title: Option<String>,
    created_at: chrono::DateTime<Utc>,
}
#[derive(Deserialize)]
struct SendMessageRequest {
    client_message_id: Uuid,
    ciphertext: String,
    nonce: String,
    protocol_version: String,
}
#[derive(Serialize)]
struct MessageResponse {
    id: Uuid,
    conversation_id: Uuid,
    sender_id: Uuid,
    client_message_id: Uuid,
    ciphertext: String,
    nonce: String,
    protocol_version: String,
    created_at: chrono::DateTime<Utc>,
}

async fn create_conversation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateConversationRequest>,
) -> Result<(StatusCode, Json<ConversationResponse>), ApiError> {
    require_same_origin(&headers, &state)?;
    let user = current_user(&state.db, &headers).await?;

    if !matches!(request.kind.as_str(), "direct" | "group" | "channel") {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_conversation_kind"));
    }

    let mut members = request.member_ids;
    members.sort_unstable();
    members.dedup();
    members.retain(|id| *id != user.id);

    if members.len() > 99 {
        return Err(json_error(StatusCode::BAD_REQUEST, "too_many_members"));
    }
    if request.kind == "direct" && members.len() != 1 {
        return Err(json_error(StatusCode::BAD_REQUEST, "direct_chat_requires_one_other_member"));
    }
    if matches!(request.kind.as_str(), "group" | "channel") && members.is_empty() {
        return Err(json_error(StatusCode::BAD_REQUEST, "conversation_requires_other_members"));
    }

    let title = request.title
        .map(|value| value.trim().chars().take(100).collect::<String>())
        .filter(|value| !value.is_empty());
    if request.kind != "direct" && title.is_none() {
        return Err(json_error(StatusCode::BAD_REQUEST, "conversation_title_required"));
    }

    let mut tx = state.db.begin().await.map_err(|error| {
        tracing::error!(%error, "conversation transaction failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let existing_members = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM users WHERE id = ANY($1)"
    )
    .bind(&members)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "conversation member validation failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    if existing_members != members.len() as i64 {
        return Err(json_error(StatusCode::BAD_REQUEST, "one_or_more_members_not_found"));
    }

    let row = sqlx::query_as::<_, (Uuid, String, Option<String>, chrono::DateTime<Utc>)>(
        "INSERT INTO conversations (kind, title, created_by)
         VALUES ($1, $2, $3)
         RETURNING id, kind, title, created_at"
    )
    .bind(&request.kind)
    .bind(&title)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "conversation creation failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    sqlx::query(
        "INSERT INTO conversation_members (conversation_id, user_id, role)
         VALUES ($1, $2, 'owner')"
    )
    .bind(row.0)
    .bind(user.id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(%error, "conversation owner insertion failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    if !members.is_empty() {
        sqlx::query(
            "INSERT INTO conversation_members (conversation_id, user_id)
             SELECT $1, member_id FROM UNNEST($2::uuid[]) AS member_id"
        )
        .bind(row.0)
        .bind(&members)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(%error, "conversation member insertion failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;
    }

    tx.commit().await.map_err(|error| {
        tracing::error!(%error, "conversation commit failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ConversationResponse {
            id: row.0,
            kind: row.1,
            title: row.2,
            created_at: row.3,
        }),
    ))
}

async fn list_conversations(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ConversationResponse>>, ApiError> {
    let user = current_user(&state.db, &headers).await?;
    let rows = sqlx::query_as::<_, (Uuid, String, Option<String>, chrono::DateTime<Utc>)>(
        "SELECT c.id, c.kind, c.title, c.created_at FROM conversations c
         JOIN conversation_members m ON m.conversation_id = c.id
         WHERE m.user_id = $1 AND m.left_at IS NULL ORDER BY c.updated_at DESC LIMIT 200"
    ).bind(user.id).fetch_all(&state.db).await
        .map_err(|error| { tracing::error!(%error, "conversation list failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
    Ok(Json(rows.into_iter().map(|r| ConversationResponse { id: r.0, kind: r.1, title: r.2, created_at: r.3 }).collect()))
}

async fn send_message(
    State(state): State<AppState>,
    Path(conversation_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<SendMessageRequest>,
) -> Result<(StatusCode, Json<MessageResponse>), ApiError> {
    require_same_origin(&headers, &state)?;
    let user = current_user(&state.db, &headers).await?;
    let ciphertext = URL_SAFE_NO_PAD.decode(&request.ciphertext)
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "invalid_ciphertext_encoding"))?;
    let nonce = URL_SAFE_NO_PAD.decode(&request.nonce)
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, "invalid_nonce_encoding"))?;
    if ciphertext.is_empty() || ciphertext.len() > 1_048_576 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_ciphertext_size"));
    }
    if !(12..=32).contains(&nonce.len()) {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_nonce_size"));
    }
    if request.protocol_version.is_empty() || request.protocol_version.len() > 32 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_protocol_version"));
    }
    let is_member = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM conversation_members WHERE conversation_id = $1 AND user_id = $2 AND left_at IS NULL)"
    ).bind(conversation_id).bind(user.id).fetch_one(&state.db).await
        .map_err(|error| { tracing::error!(%error, "membership check failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
    if !is_member { return Err(json_error(StatusCode::NOT_FOUND, "conversation_not_found")); }
    let row = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid, Vec<u8>, Vec<u8>, String, chrono::DateTime<Utc>)>(
        "INSERT INTO messages (conversation_id, sender_id, client_message_id, ciphertext, nonce, protocol_version)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (sender_id, client_message_id) DO NOTHING
         RETURNING id, conversation_id, sender_id, client_message_id, ciphertext, nonce, protocol_version, created_at"
    ).bind(conversation_id).bind(user.id).bind(request.client_message_id)
     .bind(&ciphertext).bind(&nonce).bind(&request.protocol_version).fetch_optional(&state.db).await
        .map_err(|error| { tracing::error!(%error, "message insert failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
    let row = row.ok_or_else(|| json_error(StatusCode::CONFLICT, "duplicate_client_message_id"))?;
    sqlx::query("UPDATE conversations SET updated_at = NOW() WHERE id = $1")
        .bind(conversation_id).execute(&state.db).await
        .map_err(|error| { tracing::error!(%error, "conversation timestamp update failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
    Ok((StatusCode::CREATED, Json(MessageResponse {
        id: row.0, conversation_id: row.1, sender_id: row.2, client_message_id: row.3,
        ciphertext: URL_SAFE_NO_PAD.encode(row.4), nonce: URL_SAFE_NO_PAD.encode(row.5),
        protocol_version: row.6, created_at: row.7,
    })))
}

#[derive(Deserialize)]
struct MessageListQuery {
    limit: Option<i64>,
    before_created_at: Option<chrono::DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Serialize)]
struct MessagePage {
    items: Vec<MessageResponse>,
    next_before_created_at: Option<chrono::DateTime<Utc>>,
    next_before_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct ReceiptRequest {
    message_ids: Vec<Uuid>,
}

#[derive(Serialize)]
struct ReceiptResponse {
    message_id: Uuid,
    user_id: Uuid,
    delivered_at: Option<chrono::DateTime<Utc>>,
    read_at: Option<chrono::DateTime<Utc>>,
}

async fn ensure_conversation_member(
    pool: &PgPool,
    conversation_id: Uuid,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let is_member = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM conversation_members
         WHERE conversation_id = $1 AND user_id = $2 AND left_at IS NULL)"
    )
    .bind(conversation_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(|error| {
        tracing::error!(%error, "membership check failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;
    if !is_member {
        return Err(json_error(StatusCode::NOT_FOUND, "conversation_not_found"));
    }
    Ok(())
}

async fn list_messages(
    State(state): State<AppState>,
    Path(conversation_id): Path<Uuid>,
    headers: HeaderMap,
    Query(query): Query<MessageListQuery>,
) -> Result<Json<MessagePage>, ApiError> {
    let user = current_user(&state.db, &headers).await?;
    ensure_conversation_member(&state.db, conversation_id, user.id).await?;

    let limit = query.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_limit"));
    }
    if query.before_created_at.is_some() != query.before_id.is_some() {
        return Err(json_error(StatusCode::BAD_REQUEST, "incomplete_message_cursor"));
    }

    let rows = sqlx::query_as::<_, (Uuid, Uuid, Uuid, Uuid, Vec<u8>, Vec<u8>, String, chrono::DateTime<Utc>)>(
        "SELECT id, conversation_id, sender_id, client_message_id, ciphertext, nonce, protocol_version, created_at
         FROM messages
         WHERE conversation_id = $1 AND deleted_at IS NULL
           AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3))
         ORDER BY created_at DESC, id DESC
         LIMIT $4"
    )
    .bind(conversation_id)
    .bind(query.before_created_at)
    .bind(query.before_id)
    .bind(limit + 1)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "message history query failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;

    let has_more = rows.len() > limit as usize;
    let mut items = rows.into_iter().take(limit as usize).map(|r| MessageResponse {
        id: r.0, conversation_id: r.1, sender_id: r.2, client_message_id: r.3,
        ciphertext: URL_SAFE_NO_PAD.encode(r.4), nonce: URL_SAFE_NO_PAD.encode(r.5),
        protocol_version: r.6, created_at: r.7,
    }).collect::<Vec<_>>();
    let (next_before_created_at, next_before_id) = if has_more {
        items.last().map(|m| (Some(m.created_at), Some(m.id))).unwrap_or((None, None))
    } else {
        (None, None)
    };
    Ok(Json(MessagePage { items: std::mem::take(&mut items), next_before_created_at, next_before_id }))
}

fn normalize_receipt_ids(ids: Vec<Uuid>) -> Result<Vec<Uuid>, ApiError> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_message_ids_count"));
    }
    let mut ids = ids;
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

async fn update_receipts(
    state: AppState,
    conversation_id: Uuid,
    headers: HeaderMap,
    request: ReceiptRequest,
    mark_as_read: bool,
) -> Result<StatusCode, ApiError> {
    require_same_origin(&headers, &state)?;
    let user = current_user(&state.db, &headers).await?;
    ensure_conversation_member(&state.db, conversation_id, user.id).await?;
    let ids = normalize_receipt_ids(request.message_ids)?;

    let valid_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM messages
         WHERE conversation_id = $1 AND id = ANY($2) AND sender_id <> $3 AND deleted_at IS NULL"
    )
    .bind(conversation_id)
    .bind(&ids)
    .bind(user.id)
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "receipt message validation failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;
    if valid_count != ids.len() as i64 {
        return Err(json_error(StatusCode::BAD_REQUEST, "invalid_receipt_message_ids"));
    }

    let sql = if mark_as_read {
        "INSERT INTO message_receipts (message_id, user_id, delivered_at, read_at)
         SELECT id, $3, NOW(), NOW() FROM messages
         WHERE conversation_id = $1 AND id = ANY($2)
         ON CONFLICT (message_id, user_id) DO UPDATE SET
           delivered_at = COALESCE(message_receipts.delivered_at, EXCLUDED.delivered_at),
           read_at = COALESCE(message_receipts.read_at, EXCLUDED.read_at)"
    } else {
        "INSERT INTO message_receipts (message_id, user_id, delivered_at)
         SELECT id, $3, NOW() FROM messages
         WHERE conversation_id = $1 AND id = ANY($2)
         ON CONFLICT (message_id, user_id) DO UPDATE SET
           delivered_at = COALESCE(message_receipts.delivered_at, EXCLUDED.delivered_at)"
    };
    sqlx::query(sql)
        .bind(conversation_id)
        .bind(&ids)
        .bind(user.id)
        .execute(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(%error, "receipt update failed");
            json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn mark_delivered(
    State(state): State<AppState>,
    Path(conversation_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ReceiptRequest>,
) -> Result<StatusCode, ApiError> {
    update_receipts(state, conversation_id, headers, request, false).await
}

async fn mark_read(
    State(state): State<AppState>,
    Path(conversation_id): Path<Uuid>,
    headers: HeaderMap,
    Json(request): Json<ReceiptRequest>,
) -> Result<StatusCode, ApiError> {
    update_receipts(state, conversation_id, headers, request, true).await
}

async fn list_receipts(
    State(state): State<AppState>,
    Path(conversation_id): Path<Uuid>,
    headers: HeaderMap,
    Query(query): Query<ReceiptListQuery>,
) -> Result<Json<Vec<ReceiptResponse>>, ApiError> {
    let user = current_user(&state.db, &headers).await?;
    ensure_conversation_member(&state.db, conversation_id, user.id).await?;
    let ids = normalize_receipt_ids(query.message_ids)?;
    let rows = sqlx::query_as::<_, (Uuid, Uuid, Option<chrono::DateTime<Utc>>, Option<chrono::DateTime<Utc>>)>(
        "SELECT r.message_id, r.user_id, r.delivered_at, r.read_at
         FROM message_receipts r
         JOIN messages m ON m.id = r.message_id
         WHERE m.conversation_id = $1 AND r.message_id = ANY($2)
         ORDER BY r.message_id, r.user_id"
    )
    .bind(conversation_id)
    .bind(&ids)
    .fetch_all(&state.db)
    .await
    .map_err(|error| {
        tracing::error!(%error, "receipt lookup failed");
        json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
    })?;
    Ok(Json(rows.into_iter().map(|r| ReceiptResponse {
        message_id: r.0, user_id: r.1, delivered_at: r.2, read_at: r.3,
    }).collect()))
}

#[derive(Deserialize)]
struct ReceiptListQuery {
    message_ids: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_email() {
        assert_eq!(
            normalize_email("  USER@Example.COM ").unwrap(),
            "user@example.com"
        );
    }

    #[test]
    fn rejects_invalid_email() {
        assert!(normalize_email("not-an-email").is_err());
        assert!(normalize_email("a @example.com").is_err());
    }

    #[test]
    fn enforces_password_length() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("a-longer-password").is_ok());
        assert!(validate_password(&"x".repeat(129)).is_err());
    }

    #[test]
    fn session_cookie_is_http_only_and_secure_cross_site() {
        let cookie = session_cookie("opaque-token", true);
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=None"));
        assert!(cookie.contains("Secure"));
        assert!(cookie.contains("Path=/"));
    }

    #[test]
    fn session_token_hash_is_not_the_original_token() {
        let token = "sample-session-token";
        assert_ne!(hash_token(token), token.as_bytes());
        assert_eq!(hash_token(token), hash_token(token));
    }
}


const OAUTH_STATE_COOKIE: &str = "movo_google_state";
const OAUTH_VERIFIER_COOKIE: &str = "movo_google_verifier";

#[derive(Deserialize)]
struct GoogleCallback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleProfile {
    sub: String,
    email: String,
    email_verified: bool,
    name: Option<String>,
    picture: Option<String>,
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == name && !value.is_empty()).then(|| value.to_owned())
    })
}

fn temporary_cookie(name: &str, value: &str, secure: bool) -> String {
    let secure_flag = if secure { "; Secure; Partitioned" } else { "" };
    format!("{name}={value}; Path=/v1/auth/google; Max-Age=600; HttpOnly; SameSite=Lax{secure_flag}")
}

fn clear_temporary_cookie(name: &str, secure: bool) -> String {
    let secure_flag = if secure { "; Secure; Partitioned" } else { "" };
    format!("{name}=; Path=/v1/auth/google; Max-Age=0; HttpOnly; SameSite=Lax{secure_flag}")
}

fn frontend_redirect(state: &AppState, result: &str) -> Redirect {
    let mut url = url::Url::parse(&state.frontend_url)
        .unwrap_or_else(|_| url::Url::parse("https://example.invalid").expect("static URL"));
    url.query_pairs_mut().append_pair("google_auth", result);
    Redirect::temporary(url.as_str())
}

async fn google_start(State(state): State<AppState>) -> Result<Response, ApiError> {
    let client_id = state.google_client_id.as_deref()
        .ok_or_else(|| json_error(StatusCode::SERVICE_UNAVAILABLE, "google_oauth_not_configured"))?;
    let redirect_uri = state.google_redirect_uri.as_deref()
        .ok_or_else(|| json_error(StatusCode::SERVICE_UNAVAILABLE, "google_oauth_not_configured"))?;

    let mut random_state = [0_u8; 32];
    let mut random_verifier = [0_u8; 32];
    OsRng.fill_bytes(&mut random_state);
    OsRng.fill_bytes(&mut random_verifier);
    let state_token = URL_SAFE_NO_PAD.encode(random_state);
    let verifier = URL_SAFE_NO_PAD.encode(random_verifier);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

    let mut url = url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
        .map_err(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "oauth_url_error"))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", &state_token)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");

    let mut response = Redirect::temporary(url.as_str()).into_response();
    set_cookie(&mut response, temporary_cookie(OAUTH_STATE_COOKIE, &state_token, state.cookie_secure))?;
    set_cookie(&mut response, temporary_cookie(OAUTH_VERIFIER_COOKIE, &verifier, state.cookie_secure))?;
    Ok(response)
}

async fn google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallback>,
) -> Result<Response, ApiError> {
    let fail = |reason: &'static str| {
        let mut response = frontend_redirect(&state, reason).into_response();
        let _ = set_cookie(&mut response, clear_temporary_cookie(OAUTH_STATE_COOKIE, state.cookie_secure));
        let _ = set_cookie(&mut response, clear_temporary_cookie(OAUTH_VERIFIER_COOKIE, state.cookie_secure));
        response
    };

    if query.error.is_some() {
        return Ok(fail("cancelled"));
    }
    let Some(code) = query.code else { return Ok(fail("invalid_callback")); };
    let Some(returned_state) = query.state else { return Ok(fail("invalid_callback")); };
    let Some(saved_state) = cookie_value(&headers, OAUTH_STATE_COOKIE) else { return Ok(fail("state_mismatch")); };
    let Some(verifier) = cookie_value(&headers, OAUTH_VERIFIER_COOKIE) else { return Ok(fail("state_mismatch")); };
    if returned_state != saved_state {
        return Ok(fail("state_mismatch"));
    }

    let (Some(client_id), Some(client_secret), Some(redirect_uri)) = (
        state.google_client_id.as_deref(),
        state.google_client_secret.as_deref(),
        state.google_redirect_uri.as_deref(),
    ) else {
        return Ok(fail("not_configured"));
    };

    let client = reqwest::Client::new();
    let token_response = client.post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code.as_str()),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send().await
        .map_err(|error| { tracing::error!(%error, "Google token exchange failed"); json_error(StatusCode::BAD_GATEWAY, "google_exchange_failed") })?;

    if !token_response.status().is_success() {
        return Ok(fail("google_exchange_failed"));
    }
    let token: GoogleTokenResponse = token_response.json().await
        .map_err(|error| { tracing::error!(%error, "Google token response invalid"); json_error(StatusCode::BAD_GATEWAY, "google_response_invalid") })?;

    let profile_response = client.get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&token.access_token)
        .send().await
        .map_err(|error| { tracing::error!(%error, "Google userinfo request failed"); json_error(StatusCode::BAD_GATEWAY, "google_profile_failed") })?;
    if !profile_response.status().is_success() {
        return Ok(fail("google_profile_failed"));
    }
    let profile: GoogleProfile = profile_response.json().await
        .map_err(|error| { tracing::error!(%error, "Google userinfo response invalid"); json_error(StatusCode::BAD_GATEWAY, "google_profile_invalid") })?;
    if !profile.email_verified || profile.sub.is_empty() {
        return Ok(fail("email_not_verified"));
    }
    let email = normalize_email(&profile.email)?;
    let display_name = profile.name.as_deref().unwrap_or("Movo user").trim();
    let display_name = if display_name.is_empty() { "Movo user" } else { display_name };
    let display_name = display_name.chars().take(80).collect::<String>();

    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM auth_identities WHERE provider = 'google' AND provider_subject = $1"
    )
    .bind(&profile.sub)
    .fetch_optional(&state.db)
    .await
    .map_err(|error| { tracing::error!(%error, "Google identity lookup failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;

    let user_id = if let Some(user_id) = existing {
        user_id
    } else {
        let mut tx = state.db.begin().await
            .map_err(|error| { tracing::error!(%error, "Google registration transaction failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
        let created = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO users (email, display_name, avatar_url) VALUES ($1, $2, $3) RETURNING id"
        )
        .bind(&email)
        .bind(&display_name)
        .bind(profile.picture.as_deref())
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            if error.as_database_error().is_some_and(|db| db.code().as_deref() == Some("23505")) {
                json_error(StatusCode::CONFLICT, "google_email_already_registered")
            } else {
                tracing::error!(%error, "Google user creation failed");
                json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        })?;
        sqlx::query("INSERT INTO auth_identities (user_id, provider, provider_subject) VALUES ($1, 'google', $2)")
            .bind(created).bind(&profile.sub).execute(&mut *tx).await
            .map_err(|error| { tracing::error!(%error, "Google identity creation failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
        tx.commit().await
            .map_err(|error| { tracing::error!(%error, "Google registration commit failed"); json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error") })?;
        created
    };

    let token = create_session(&state.db, user_id).await?;
    let mut response = frontend_redirect(&state, "success").into_response();
    set_cookie(&mut response, session_cookie(&token, state.cookie_secure))?;
    set_cookie(&mut response, clear_temporary_cookie(OAUTH_STATE_COOKIE, state.cookie_secure))?;
    set_cookie(&mut response, clear_temporary_cookie(OAUTH_VERIFIER_COOKIE, state.cookie_secure))?;
    Ok(response)
}
