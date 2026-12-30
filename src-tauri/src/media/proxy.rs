use super::{Source, Store, MIME_BYTES, NETWORK};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use std::{
    io::{self, SeekFrom},
    sync::Arc,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

impl Source {
    fn body(self, start: u64, end: Option<u64>) -> Body {
        let chunks = stream::try_unfold((self, start), move |(mut src, offset)| async move {
            if end.is_some_and(|n| offset >= n) {
                return Ok(None);
            }
            let available = {
                let state = src
                    .progress
                    .wait_for(|p| p.written > offset || p.finished)
                    .await
                    .map_err(|_| io::Error::other(NETWORK))?;
                if state.error.is_some() && state.written <= offset {
                    return Err(io::Error::other(NETWORK));
                }
                end.unwrap_or(u64::MAX)
                    .min(state.written)
                    .saturating_sub(offset)
            };
            if available == 0 {
                return Ok(None);
            }
            let mut buf = vec![0; available.min(65536) as usize];
            src.file.read_exact(&mut buf).await?;
            Ok::<_, io::Error>(Some((buf, (src, offset + available.min(65536)))))
        });
        Body::from_stream(chunks)
    }
}

// HTTP ranges have an inclusive end. File reads use an exclusive end.
fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = value.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = if a.is_empty() {
        (size.saturating_sub(b.parse().ok()?), size)
    } else {
        (
            a.parse().ok()?,
            if b.is_empty() {
                size
            } else {
                b.parse::<u64>().ok()?.saturating_add(1).min(size)
            },
        )
    };
    (start < end).then_some((start, end))
}

// The Android media service can outlive an active WebView. Only accept native
// requests for registered audio URLs and never expose upstream credentials.
#[cfg(any(target_os = "android", test))]
pub(super) async fn favorite(
    axum::Extension(endpoint): axum::Extension<std::sync::Weak<super::Endpoint>>,
    State(store): State<Arc<Store>>,
    Path(key): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> StatusCode {
    if headers.contains_key(header::ORIGIN) || !headers.contains_key("x-lowfi-player") {
        return StatusCode::FORBIDDEN;
    }
    let item = store.tokens.lock().unwrap().get(&key).cloned();
    let Some(item) = item.filter(|item| !item.cover) else {
        return StatusCode::NOT_FOUND;
    };
    let Some(server) = &store.server else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    let action = if method == Method::PUT {
        "star"
    } else {
        "unstar"
    };
    match server.api(action, serde_json::json!({"id":item.id})).await {
        Ok(_) => {
            if let Some(media) = endpoint.upgrade() {
                media
                    .playback
                    .favorite(&item.id, method == Method::PUT)
                    .await;
            }
            StatusCode::NO_CONTENT
        }
        Err(_) => StatusCode::BAD_GATEWAY,
    }
}

pub(super) async fn serve(
    State(store): State<Arc<Store>>,
    Path(key): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let item = store.tokens.lock().unwrap().get(&key).cloned();
    let Some(item) = item else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let requested = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let need_size = requested.is_some_and(|r| !r.starts_with("bytes=0-"));
    let Ok(mut source) = store.source(item, need_size).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let total = source.progress.borrow().total;
    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, &source.mime)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("X-Content-Type-Options", "nosniff");
    let (start, end) = if let Some(size) = total {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
        if let Some(value) = requested {
            let Some((start, end)) = range(value, size) else {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{size}"))],
                )
                    .into_response();
            };
            builder = builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{}/{size}", end - 1),
                )
                .header(header::CONTENT_LENGTH, end - start);
            (start, Some(end))
        } else {
            builder = builder.header(header::CONTENT_LENGTH, size);
            (0, Some(size))
        }
    } else {
        (0, None)
    };
    if source
        .file
        .seek(SeekFrom::Start(MIME_BYTES as u64 + start))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    builder
        .body(if method == Method::HEAD {
            Body::empty()
        } else {
            source.body(start, end)
        })
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

#[cfg(any(target_os = "android", test))]
pub(super) async fn queue(
    axum::Extension(endpoint): axum::Extension<std::sync::Weak<super::Endpoint>>,
    State(store): State<Arc<Store>>,
    Path(key): Path<String>,
    headers: HeaderMap,
    axum::Json(event): axum::Json<crate::continuation::Event>,
) -> Result<axum::Json<serde_json::Value>, StatusCode> {
    if headers.contains_key(header::ORIGIN)
        || headers.get("x-lowfi-player").is_none_or(|v| v != "1")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let item = store
        .tokens
        .lock()
        .unwrap()
        .get(&key)
        .cloned()
        .filter(|item| !item.cover)
        .ok_or(StatusCode::NOT_FOUND)?;
    let media = super::Media(endpoint.upgrade().ok_or(StatusCode::GONE)?);
    media
        .playback()
        .tick(&media, event, Some(&item.id))
        .await
        .map(axum::Json)
        .map_err(|_| StatusCode::CONFLICT)
}
