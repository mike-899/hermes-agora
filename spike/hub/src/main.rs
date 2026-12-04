// Spike del Hub: proxy WebSocket transparente cliente <-> gateway de Hermes.
// shortcut: un upstream por cliente, sin lista de métodos permitidos ni fan-out; pasar a lo del plan §4.1 en la fase 1.
use anyhow::{bail, Context, Result};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message as Up},
};
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
struct App {
    token: String,
    hermes: String,
}

// Lo que imprime `hermes gateway attach --json` (solo lo que usamos).
#[derive(Deserialize)]
struct Attach {
    state: String,
    url: Option<String>,
    protocols: Option<Vec<String>>,
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

#[tokio::main]
async fn main() -> Result<()> {
    let token = std::env::var("HUB_TOKEN").context("falta HUB_TOKEN (≥ 16 caracteres)")?;
    if token.len() < 16 {
        bail!("HUB_TOKEN demasiado corto");
    }
    let addr = std::env::var("HUB_ADDR").unwrap_or_else(|_| "127.0.0.1:7001".into());
    let web = std::env::var("HUB_WEB").unwrap_or_else(|_| "../web/dist".into());
    let app = App { token, hermes: std::env::var("HERMES_BIN").unwrap_or_else(|_| "hermes".into()) };

    let files = ServeDir::new(&web).not_found_service(ServeFile::new(format!("{web}/index.html")));
    let router = Router::new().route("/ws", get(ws)).fallback_service(files).with_state(app);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    eprintln!("hub escuchando en http://{addr}");
    axum::serve(listener, router).await?;
    Ok(())
}

// El token viaja como subprotocolo ("hub-token.<t>"), como hace el gateway con su ticket: nunca en la URL.
async fn ws(State(app): State<App>, headers: HeaderMap, up: WebSocketUpgrade) -> impl IntoResponse {
    let offered = headers.get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).unwrap_or("");
    let ok = offered
        .split(',')
        .filter_map(|p| p.trim().strip_prefix("hub-token."))
        .any(|t| ct_eq(t, &app.token));
    if !ok {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    up.protocols(["hub-v1"]).on_upgrade(move |s| async move {
        if let Err(e) = bridge(s, &app).await {
            eprintln!("puente cerrado: {e:#}");
        }
    })
}

async fn bridge(client: WebSocket, app: &App) -> Result<()> {
    // Un ticket nuevo por conexión (vence a los 30 s y es de un solo uso).
    let out = tokio::process::Command::new(&app.hermes).args(["gateway", "attach", "--json"]).output().await?;
    let a: Attach = serde_json::from_slice(&out.stdout).context("respuesta de attach ilegible")?;
    let (Some(url), Some(protocols)) = (a.url, a.protocols) else {
        bail!("gateway no disponible (estado: {})", a.state);
    };
    let mut req = url.into_client_request()?;
    req.headers_mut().insert("Sec-WebSocket-Protocol", HeaderValue::from_str(&protocols.join(", "))?);
    let (upstream, _) = connect_async(req).await.context("no se pudo conectar al gateway")?;

    let (mut utx, mut urx) = upstream.split();
    let (mut ctx, mut crx) = client.split();
    let c2u = async {
        while let Some(Ok(m)) = crx.next().await {
            match m {
                Message::Text(t) => utx.send(Up::text(t.as_str())).await?,
                Message::Close(_) => break,
                _ => {}
            }
        }
        anyhow::Ok(())
    };
    let u2c = async {
        while let Some(Ok(m)) = urx.next().await {
            match m {
                Up::Text(t) => ctx.send(Message::text(t.as_str())).await?,
                Up::Close(_) => break,
                _ => {}
            }
        }
        anyhow::Ok(())
    };
    tokio::select! { r = c2u => r, r = u2c => r }
}
