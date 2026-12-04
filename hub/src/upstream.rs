// Conexión de larga vida al gateway de Hermes, compartida por todos los clientes. El perfil principal ("") siempre está;
// cada bot (otro perfil) tiene su propio gateway, al que el Hub se conecta bajo demanda (`ensure_link`) y suelta tras un rato
// sin uso. Las sesiones de un bot se enrutan por session_id (aprendido de las respuestas de session.create/resume).
// - Peticiones del cliente: el Hub les cambia el id (para no chocar entre clientes) y devuelve la respuesta solo a quien preguntó.
// - Eventos: se reparten a todos los clientes; cada cliente filtra por session_id.
// - Si el gateway se cae: se responde error a lo pendiente, se avisa `hub.upstream` y se reconecta con espera creciente.
use anyhow::{bail, Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message},
};

pub type ClientTx = mpsc::UnboundedSender<String>;

/// Un bot sin uso este tiempo suelta su conexión (el gateway del bot sigue corriendo: no es nuestro apagarlo).
const BOT_IDLE: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct Upstream {
    links: Mutex<HashMap<String, mpsc::UnboundedSender<String>>>, // perfil ("" = principal) -> gateway
    runners: Mutex<HashSet<String>>,                              // perfiles con un runner vivo
    routes: Mutex<HashMap<String, String>>,                       // session_id -> perfil (solo bots)
    srv_reqs: Mutex<HashMap<String, String>>,                     // id de una petición del gateway -> perfil
    last_use: Mutex<HashMap<String, Instant>>,
    pending: Mutex<HashMap<u64, (u64, Value, String)>>, // id del Hub -> (cliente, id original, perfil)
    clients: Mutex<HashMap<u64, ClientTx>>,
    next: AtomicU64,
    online: AtomicBool, // solo el principal
    bin: OnceLock<String>,
}

#[derive(Deserialize)]
struct Attach {
    state: String,
    url: Option<String>,
    protocols: Option<Vec<String>>,
}

pub fn event(kind: &str, payload: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "event", "params": {"type": kind, "payload": payload}}).to_string()
}

pub fn error(id: &Value, code: i64, msg: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}).to_string()
}

impl Upstream {
    pub fn online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }

    pub fn client_tx(&self, cid: u64) -> Option<ClientTx> {
        self.clients.lock().unwrap().get(&cid).cloned()
    }

    pub fn add_client(&self, tx: ClientTx) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let _ = tx.send(event("hub.upstream", json!({"online": self.online()})));
        self.clients.lock().unwrap().insert(id, tx);
        id
    }

    pub fn remove_client(&self, cid: u64) {
        self.clients.lock().unwrap().remove(&cid);
        self.pending.lock().unwrap().retain(|_, (c, _, _)| *c != cid);
    }

    fn broadcast(&self, frame: &str) {
        self.clients.lock().unwrap().retain(|_, tx| tx.send(frame.to_string()).is_ok());
    }

    fn reply(&self, cid: u64, frame: String) {
        if let Some(tx) = self.clients.lock().unwrap().get(&cid) {
            let _ = tx.send(frame);
        }
    }

    /// Perfil que atiende una petición: el de la sesión (si es de un bot) o el principal.
    pub fn profile_of(&self, req: &Value) -> String {
        req["params"]["session_id"].as_str().and_then(|s| self.routes.lock().unwrap().get(s).cloned()).unwrap_or_default()
    }

    /// Reenvía una petición JSON-RPC ya validada. Devuelve false si el gateway no está conectado.
    pub fn forward(&self, cid: u64, req: Value) -> bool {
        let profile = self.profile_of(&req);
        self.forward_to(cid, &profile, req)
    }

    pub fn forward_to(&self, cid: u64, profile: &str, mut req: Value) -> bool {
        let Some(up) = self.links.lock().unwrap().get(profile).cloned() else { return false };
        self.last_use.lock().unwrap().insert(profile.to_string(), Instant::now());
        let hid = self.next.fetch_add(1, Ordering::Relaxed);
        let orig = req.get("id").cloned().unwrap_or(Value::Null);
        req["id"] = json!(hid);
        self.pending.lock().unwrap().insert(hid, (cid, orig, profile.to_string()));
        up.send(req.to_string()).is_ok()
    }

    /// Respuesta del cliente a una petición del gateway (aprobaciones, clarify…): pasa tal cual, al gateway que preguntó.
    pub fn forward_raw(&self, frame: String) -> bool {
        let key = serde_json::from_str::<Value>(&frame).ok().map(|v| v["id"].to_string()).unwrap_or_default();
        let profile = self.srv_reqs.lock().unwrap().remove(&key).unwrap_or_default();
        self.links.lock().unwrap().get(&profile).is_some_and(|u| u.send(frame).is_ok())
    }

    /// Registra a qué bot pertenece una sesión (la usa `hub.bot.chat` para que los clientes la enruten).
    pub fn route(&self, sid: &str, profile: &str) {
        if !profile.is_empty() {
            self.routes.lock().unwrap().insert(sid.to_string(), profile.to_string());
        }
    }

    /// Asegura la conexión al gateway del bot (lo arranca con `--start` si hace falta); espera hasta 40 s.
    pub async fn ensure_link(self: &Arc<Self>, profile: &str) -> Result<()> {
        if profile.is_empty() || self.links.lock().unwrap().contains_key(profile) {
            return Ok(());
        }
        if profile.starts_with('-') || !profile.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            bail!("nombre de perfil inválido");
        }
        if self.runners.lock().unwrap().insert(profile.to_string()) {
            let (me, p, bin) = (self.clone(), profile.to_string(), self.bin.get().cloned().unwrap_or_else(|| "hermes".into()));
            tokio::spawn(async move { me.run(bin, p).await });
        }
        for _ in 0..200 {
            if self.links.lock().unwrap().contains_key(profile) {
                return Ok(());
            }
            if !self.runners.lock().unwrap().contains(profile) {
                break; // el runner se rindió
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        bail!("no se pudo conectar al gateway del bot '{profile}'")
    }

    fn on_frame_from(&self, profile: &str, text: &str) {
        if !profile.is_empty() {
            self.last_use.lock().unwrap().insert(profile.to_string(), Instant::now());
        }
        // Una petición del gateway (aprobación, clarify…): recordar a quién contestar.
        if let Ok(v) = serde_json::from_str::<Value>(text) {
            if v.get("method").is_some() && v.get("id").is_some() {
                self.srv_reqs.lock().unwrap().insert(v["id"].to_string(), profile.to_string());
            }
        }
        self.on_frame(text);
    }

    fn on_frame(&self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let is_response = v.get("method").is_none() && v.get("id").is_some();
        if is_response {
            let Some(hid) = v["id"].as_u64() else { return };
            let Some((cid, orig, profile)) = self.pending.lock().unwrap().remove(&hid) else { return };
            if let Some(sid) = v["result"]["session_id"].as_str() {
                self.route(sid, &profile);
            }
            let mut v = v;
            v["id"] = orig;
            self.reply(cid, v.to_string());
        } else {
            self.broadcast(text);
        }
    }

    fn set_online(&self, profile: &str, on: bool) {
        if !on {
            self.links.lock().unwrap().remove(profile);
            let lost: Vec<_> = {
                let mut pend = self.pending.lock().unwrap();
                let ids: Vec<u64> = pend.iter().filter(|(_, (_, _, p))| p == profile).map(|(k, _)| *k).collect();
                ids.into_iter().filter_map(|k| pend.remove(&k)).collect()
            };
            for (cid, orig, _) in lost {
                self.reply(cid, error(&orig, -32000, "gateway desconectado"));
            }
        }
        if profile.is_empty() {
            self.online.store(on, Ordering::Relaxed);
            self.broadcast(&event("hub.upstream", json!({"online": on})));
        } else {
            self.broadcast(&event("hub.bot.link", json!({"profile": profile, "online": on})));
        }
    }

    /// Mantiene la conexión a un gateway: "" = el principal (reconecta siempre); un bot se suelta tras `BOT_IDLE`
    /// sin uso y se rinde tras 5 fallos seguidos.
    pub async fn run(self: Arc<Self>, hermes: String, profile: String) {
        let _ = self.bin.set(hermes.clone());
        let (mut wait, mut fails) = (1, 0);
        loop {
            match self.session(&hermes, &profile).await {
                Ok(()) => (wait, fails) = (1, 0),
                Err(e) => {
                    eprintln!("gateway {profile:?}: {e:#}");
                    fails += 1;
                }
            }
            if self.links.lock().unwrap().contains_key(&profile) {
                self.set_online(&profile, false);
            }
            if !profile.is_empty() && (fails >= 5 || self.idle(&profile)) {
                break;
            }
            tokio::time::sleep(Duration::from_secs(wait)).await;
            wait = (wait * 2).min(30);
        }
        self.runners.lock().unwrap().remove(&profile);
    }

    fn idle(&self, profile: &str) -> bool {
        self.last_use.lock().unwrap().get(profile).is_none_or(|t| t.elapsed() >= BOT_IDLE)
    }

    async fn session(&self, hermes: &str, profile: &str) -> Result<()> {
        // Ticket de un solo uso (vence a los 30 s): uno por conexión al gateway, no por cliente.
        let mut cmd = tokio::process::Command::new(hermes);
        if !profile.is_empty() {
            cmd.args(["-p", profile]);
        }
        let out = cmd.args(["gateway", "attach", "--json", "--start"]).output().await?;
        let a: Attach = serde_json::from_slice(&out.stdout).context("respuesta de `hermes gateway attach` ilegible")?;
        let (Some(url), Some(protocols)) = (a.url, a.protocols) else {
            bail!("gateway no disponible (estado: {})", a.state);
        };
        let mut req = url.into_client_request()?;
        req.headers_mut().insert("Sec-WebSocket-Protocol", HeaderValue::from_str(&protocols.join(", "))?);
        let (ws, _) = connect_async(req).await.context("no se pudo conectar al gateway")?;
        let (mut wtx, mut wrx) = ws.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        // Sin esto el gateway no nos manda peticiones servidor→cliente (aprobación, clarify, secret) y las falla de entrada.
        // El id es un string: la respuesta no coincide con ningún id del Hub y `on_frame` la descarta.
        let _ = tx.send(json!({"jsonrpc": "2.0", "id": "hub-caps", "method": "client.capabilities", "params": {"server_requests": true}}).to_string());
        self.links.lock().unwrap().insert(profile.to_string(), tx);
        self.last_use.lock().unwrap().insert(profile.to_string(), Instant::now());
        self.set_online(profile, true);
        eprintln!("gateway {profile:?} conectado");

        let write = async {
            while let Some(f) = rx.recv().await {
                wtx.send(Message::text(f)).await?;
            }
            anyhow::Ok(())
        };
        let read = async {
            while let Some(m) = wrx.next().await {
                match m? {
                    // El gateway puede mandar varias líneas JSON en un frame.
                    Message::Text(t) => t.as_str().lines().filter(|l| !l.is_empty()).for_each(|l| self.on_frame_from(profile, l)),
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            anyhow::Ok(())
        };
        // Un bot sin uso suelta la conexión; los eventos del gateway cuentan como uso (hay un turno en curso).
        let idle = async {
            while profile.is_empty() || !self.idle(profile) {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
            anyhow::Ok(())
        };
        tokio::select! { r = write => r, r = read => r, r = idle => r }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_response_to_asking_client_with_original_id() {
        let u = Upstream::default();
        let (utx, mut urx) = mpsc::unbounded_channel();
        u.links.lock().unwrap().insert(String::new(), utx);
        let (a, mut arx) = mpsc::unbounded_channel();
        let (b, mut brx) = mpsc::unbounded_channel();
        let ca = u.add_client(a);
        let _cb = u.add_client(b);
        arx.try_recv().unwrap();
        brx.try_recv().unwrap(); // hub.upstream inicial
        assert!(u.forward(ca, json!({"jsonrpc":"2.0","id":"x1","method":"session.list"})));
        let sent: Value = serde_json::from_str(&urx.try_recv().unwrap()).unwrap();
        u.on_frame(&json!({"jsonrpc":"2.0","id":sent["id"],"result":{"ok":1}}).to_string());
        let got: Value = serde_json::from_str(&arx.try_recv().unwrap()).unwrap();
        assert_eq!(got["id"], "x1");
        assert!(brx.try_recv().is_err());
        u.on_frame(r#"{"method":"event","params":{"type":"message.delta"}}"#);
        assert!(arx.try_recv().is_ok() && brx.try_recv().is_ok());
        u.set_online("", false);
        assert!(!u.forward(ca, json!({"id":1,"method":"x"})));
    }
}
