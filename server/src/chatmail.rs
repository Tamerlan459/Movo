use axum::{http::StatusCode, Json};
use serde::Serialize;
use std::{env, fs, time::Duration};
use tokio::{process::Command, time::timeout};

#[derive(Serialize)]
pub struct ChatmailHealth {
    status: &'static str,
    available: bool,
    storage_ready: bool,
    version: Option<String>,
}

pub async fn healthz() -> (StatusCode, Json<ChatmailHealth>) {
    let binary = env::var("CHATMAIL_RPC_BIN").unwrap_or_else(|_| "deltachat-rpc-server".to_owned());
    let accounts_path =
        env::var("DC_ACCOUNTS_PATH").unwrap_or_else(|_| "/var/lib/movo/chatmail".to_owned());
    let storage_ready = fs::create_dir_all(&accounts_path).is_ok();

    let result = timeout(
        Duration::from_secs(5),
        Command::new(binary).arg("--version").output(),
    )
    .await;

    match result {
        Ok(Ok(output)) if output.status.success() && storage_ready => {
            let version = String::from_utf8_lossy(if output.stderr.is_empty() {
                &output.stdout
            } else {
                &output.stderr
            })
            .trim()
            .to_owned();

            (
                StatusCode::OK,
                Json(ChatmailHealth {
                    status: "available",
                    available: true,
                    storage_ready: true,
                    version: (!version.is_empty()).then_some(version),
                }),
            )
        }
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ChatmailHealth {
                status: "unavailable",
                available: false,
                storage_ready,
                version: None,
            }),
        ),
    }
}
