use axum::{http::StatusCode, Json};
use serde::Serialize;
use std::{env, time::Duration};
use tokio::{process::Command, time::timeout};

#[derive(Serialize)]
pub struct ChatmailHealth {
    status: &'static str,
    available: bool,
    version: Option<String>,
}

pub async fn healthz() -> (StatusCode, Json<ChatmailHealth>) {
    let binary = env::var("CHATMAIL_RPC_BIN")
        .unwrap_or_else(|_| "deltachat-rpc-server".to_owned());

    let result = timeout(
        Duration::from_secs(5),
        Command::new(binary).arg("--version").output(),
    )
    .await;

    match result {
        Ok(Ok(output)) if output.status.success() => {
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
                    version: (!version.is_empty()).then_some(version),
                }),
            )
        }
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ChatmailHealth {
                status: "unavailable",
                available: false,
                version: None,
            }),
        ),
    }
}
