mod media;
mod mobile;
mod server;
use media::Media;
use serde_json::{json, Value};
use server::{Server, ServerError};
use std::sync::Mutex;
use tauri::{Manager, State};

#[derive(Clone)]
struct Session {
    server: Option<Server>,
    media: Media,
    key: String,
}
type Active = Mutex<Option<Session>>;
fn active(state: &Active) -> Result<Session, String> {
    state
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Connect to a server first.".into())
}
#[cfg(not(target_os = "android"))]
async fn secret(
    _: tauri::AppHandle,
    key: String,
    password: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let entry = keyring::Entry::new("app.lowfi.player", &key)?;
        match password {
            Some(p) if p.is_empty() => match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(e),
            },
            Some(p) => entry.set_password(&p).map(|_| None),
            None => entry.get_password().map(Some),
        }
    })
    .await
    .map_err(|_| "Credential store unavailable.")?
    .map_err(|_| "Could not access the system credential store.".into())
}
#[cfg(target_os = "android")]
use mobile::credential as secret;

#[tauri::command]
async fn connect(
    app: tauri::AppHandle,
    state: State<'_, Active>,
    base: String,
    user: String,
    password: Option<String>,
    remember: bool,
) -> Result<Value, String> {
    let key = format!(
        "{:x}",
        md5::compute(format!("{}\0{}", base.trim_end_matches('/'), user.trim()))
    );
    let manual = password.is_some();
    let pass = if manual || !remember {
        password
    } else {
        secret(app.clone(), key.clone(), None)
            .await
            .unwrap_or_default()
    };
    let server = pass
        .as_ref()
        .map(|p| Server::new(&base, &user, p))
        .transpose()
        .map_err(|error| error.to_string())?;
    if manual {
        if let Some(s) = &server {
            s.ping().await.map_err(|error| error.to_string())?;
        }
    }
    let root = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Cannot open local storage.")?
        .join(&key);
    let media = Media::new(root, server.clone()).await?;
    let saved = remember
        && server.is_some()
        && (!manual || secret(app.clone(), key.clone(), pass).await.is_ok());
    let result = json!({"key":key,"saved":saved,"online":server.is_some(),"android":cfg!(target_os="android")});
    *state.lock().unwrap() = Some(Session { server, media, key });
    Ok(result)
}
#[tauri::command]
async fn disconnect(
    app: tauri::AppHandle,
    state: State<'_, Active>,
    forget: bool,
) -> Result<(), String> {
    let session = active(&state)?;
    if forget {
        secret(app, session.key, Some(String::new())).await?;
    }
    *state.lock().unwrap() = None;
    Ok(())
}
#[derive(serde::Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
enum ApiError {
    Connection(String),
    Request(String),
}

impl From<ServerError> for ApiError {
    fn from(error: ServerError) -> Self {
        match error {
            ServerError::Connection(_) => Self::Connection(error.to_string()),
            _ => Self::Request(error.to_string()),
        }
    }
}

#[tauri::command]
async fn api(state: State<'_, Active>, method: String, params: Value) -> Result<Value, ApiError> {
    let server = active(&state)
        .map_err(ApiError::Request)?
        .server
        .ok_or_else(|| ApiError::Request("Sign in to refresh your library.".into()))?;
    Ok(server.api(&method, params).await?)
}
#[tauri::command]
async fn files(
    state: State<'_, Active>,
    action: String,
    ids: Vec<String>,
    limit: Option<u64>,
    bitrate: Option<u64>,
) -> Result<Value, String> {
    let media = active(&state)?.media;
    let first = || ids.first().map(String::as_str).ok_or("Select a track.");
    match action.as_str() {
        "covers" => {
            return Ok(json!(ids
                .iter()
                .map(|id| media.cover_url(id))
                .collect::<Vec<_>>()))
        }
        "urls" => {
            return Ok(json!(ids
                .iter()
                .map(|id| media.url(id))
                .collect::<Vec<_>>()))
        }
        "status" => return Ok(json!(media.status(ids).await)),
        "download" => match bitrate.unwrap_or(0) {
            rate @ (0 | 96 | 128 | 192 | 256 | 320) => media.download(first()?, rate).await?,
            _ => return Err("Select a supported audio quality.".into()),
        },
        "keepLocal" => media.keep_local(first()?).await?,
        "cancelDownload" => media.cancel_download(first()?).await,
        "remove" => media.remove(first()?).await?,
        "prefetch" => media.prefetch(ids.into_iter().take(5).collect()),
        "quality" => match bitrate {
            Some(rate @ (0 | 96 | 128 | 192 | 256 | 320)) => media.set_bitrate(rate),
            _ => return Err("Select a supported audio quality.".into()),
        },
        "limit" => {
            media
                .set_limit(limit.unwrap_or(512).clamp(64, 8192) << 20)
                .await
        }
        "clear" => media.clear_cache().await?,
        _ => return Err("Unknown storage request.".into()),
    }
    Ok(Value::Null)
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().manage(Active::default());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(mobile::init());
    builder
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            api,
            files,
            mobile::audio
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start Low-fi")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[tokio::test]
    async fn library_failures_keep_causes_private_across_ipc() {
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", tcp.local_addr().unwrap());
        let server = Server::new(&base, "listener", "secret").unwrap();
        let router = axum::Router::new().fallback(|| async { "private server details" });
        let task = tokio::spawn(async move { axum::serve(tcp, router).await.unwrap() });

        let invalid = server.ping().await.unwrap_err();
        assert!(invalid.source().is_some());
        let response = json!(ApiError::from(invalid));
        assert_eq!(response["kind"], "request");
        assert!(!response.to_string().contains("private"));

        task.abort();
        let _ = task.await;
        let offline = Server::new(&base, "listener", "secret")
            .unwrap()
            .api("home", json!({}))
            .await
            .unwrap_err();
        assert!(offline.source().is_some());
        assert!(!format!("{offline:?}").contains("listener"));
        assert_eq!(
            json!(ApiError::from(offline)),
            json!({
                "kind": "connection", "message": "Cannot reach the music server. Check your connection."
            })
        );
    }
}
