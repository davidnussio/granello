//! Granello Cloud: collega questo computer al servizio di dambox senza copiare chiavi.
//!
//! È il flusso OAuth per le app installate (codice monouso con PKCE, RFC 8252): Granello ascolta
//! su una porta di questo computer e apre il browser; lì l'utente entra e conferma; il browser
//! torna sulla porta con un codice che vale una volta, e Granello lo scambia con una chiave sua
//! e con la configurazione dei modelli. Il codice da solo non basta: serve anche il segreto
//! rimasto in memoria qui, quindi un altro programma che lo intercetta non può usarlo.
//!
//! Dall'altra parte c'è `lib/connect.ts` del servizio.

use crate::commands::{err, AppState, CmdResult};
use crate::i18n::tr;
use crate::models::{ModelRef, Provider, ProviderKind, Settings};
use crate::secrets;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};

const CLOUD: &str = "https://ai.dambox.ch";
const PROVIDER_ID: &str = "granello-cloud";
/// Quanto Granello aspetta che l'utente entri e confermi nel browser.
const WAIT: Duration = Duration::from_secs(10 * 60);

/// L'indirizzo del servizio. In sviluppo `GRANELLO_CLOUD_URL` ne prova uno locale.
fn cloud_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("GRANELLO_CLOUD_URL") {
        return url.trim_end_matches('/').to_string();
    }
    CLOUD.to_string()
}

fn api_url(cloud: &str) -> String {
    format!("{cloud}/api/granello/v1")
}

// ---------------- protocollo ----------------

#[derive(Debug, Clone, Deserialize)]
struct Account {
    #[serde(default)]
    email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defaults {
    notes: String,
    chat: String,
}

/// La configurazione che il servizio manda all'app. L'indirizzo delle API non si prende da qui:
/// è quello del servizio a cui ci si è collegati.
#[derive(Debug, Clone, Deserialize)]
struct Config {
    account: Account,
    credits: i64,
    defaults: Defaults,
}

#[derive(Debug, Deserialize)]
struct Connection {
    api_key: String,
    #[serde(flatten)]
    config: Config,
}

/// Segreto e stato di un collegamento: casuali (244 bit) e diversi ogni volta.
struct Secrets {
    verifier: String,
    state: String,
}

impl Secrets {
    fn new() -> Self {
        let random = || format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
        Secrets { verifier: random(), state: random() }
    }

    fn challenge(&self) -> String {
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()))
    }
}

fn authorize_url(cloud: &str, secrets: &Secrets, redirect_uri: &str, device: &str) -> anyhow::Result<String> {
    let mut url = reqwest::Url::parse(&format!("{cloud}/connect"))?;
    url.query_pairs_mut()
        .append_pair("client_id", "granello")
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("state", &secrets.state)
        .append_pair("code_challenge", &secrets.challenge())
        .append_pair("code_challenge_method", "S256")
        .append_pair("device", device);
    Ok(url.into())
}

#[derive(Debug, PartialEq)]
enum Answer {
    Code(String),
    Denied,
}

/// La risposta del browser, se la richiesta è davvero quella attesa: il percorso giusto e lo stato
/// di questo collegamento. Ogni altra richiesta sulla porta si ignora.
fn read_answer(head: &str, state: &str) -> Option<Answer> {
    let target = head.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    if !target.starts_with('/') {
        return None;
    }
    let url = reqwest::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let value = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    if url.path() != "/callback" || value("state")? != state {
        return None;
    }
    match value("code").filter(|c| !c.is_empty()) {
        Some(code) => Some(Answer::Code(code)),
        None => value("error").map(|_| Answer::Denied),
    }
}

async fn respond(mut stream: TcpStream, status: &str, headers: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Una pagina semplice per quando non si può rimandare al sito. `text` è sempre un testo nostro.
async fn respond_text(stream: TcpStream, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Granello</title>\
         <body style=\"margin:0;padding:15vh 8vw;background:#C4E3C9;color:#11331E;font:500 28px/1.3 system-ui\">{text}"
    );
    respond(stream, "200 OK", "Content-Type: text/html; charset=utf-8\r\n", &body).await;
}

/// Aspetta sulla porta la risposta del browser. Ogni connessione si legge per conto suo: i browser
/// ne aprono anche di vuote, che non devono bloccare quella buona.
async fn wait_for_answer(listener: TcpListener, state: String) -> anyhow::Result<(TcpStream, Answer)> {
    let (found, mut answers) = mpsc::channel(1);
    loop {
        tokio::select! {
            Some(answer) = answers.recv() => return Ok(answer),
            accepted = listener.accept() => {
                let (mut stream, _) = accepted?;
                let (found, state) = (found.clone(), state.clone());
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let read = async {
                        let mut buf = [0u8; 2048];
                        while head.len() < 16 * 1024 && !head.windows(4).any(|w| w == b"\r\n\r\n") {
                            match stream.read(&mut buf).await {
                                Ok(n) if n > 0 => head.extend_from_slice(&buf[..n]),
                                _ => break,
                            }
                        }
                    };
                    let _ = tokio::time::timeout(Duration::from_secs(10), read).await;
                    match read_answer(&String::from_utf8_lossy(&head), &state) {
                        Some(answer) => { let _ = found.send((stream, answer)).await; }
                        None => respond(stream, "404 Not Found", "", "").await,
                    }
                });
            }
        }
    }
}

/// Il giro completo: porta, browser, codice, chiave. `open` apre l'indirizzo nel browser.
async fn connect(http: &reqwest::Client, cloud: &str, device: &str, open: impl FnOnce(&str) -> CmdResult<()>) -> CmdResult<Connection> {
    let secrets = Secrets::new();
    // solo l'interfaccia locale: la porta non si vede dalla rete
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(err)?;
    let redirect_uri = format!("http://127.0.0.1:{}/callback", listener.local_addr().map_err(err)?.port());
    open(&authorize_url(cloud, &secrets, &redirect_uri, device).map_err(err)?)?;

    let (stream, answer) = match tokio::time::timeout(WAIT, wait_for_answer(listener, secrets.state.clone())).await {
        Ok(answer) => answer.map_err(err)?,
        Err(_) => {
            return Err(tr(
                "Il collegamento non è stato confermato in tempo: riprova",
                "The connection was not confirmed in time: try again",
            )
            .into())
        }
    };
    let Answer::Code(code) = answer else {
        respond_text(
            stream,
            tr("Granello non è stato collegato. Puoi chiudere questa pagina.", "Granello was not connected. You can close this page."),
        )
        .await;
        return Err(tr("Collegamento annullato", "Connection cancelled").into());
    };
    match exchange(http, cloud, &code, &secrets.verifier, &redirect_uri).await {
        Ok(connection) => {
            respond(stream, "302 Found", &format!("Location: {cloud}/connect/done?app=granello\r\n"), "").await;
            Ok(connection)
        }
        Err(e) => {
            respond_text(
                stream,
                tr(
                    "Il collegamento non è riuscito. Torna in Granello e riprova.",
                    "The connection failed. Go back to Granello and try again.",
                ),
            )
            .await;
            Err(e)
        }
    }
}

fn network_error(e: reqwest::Error) -> String {
    if e.is_connect() || e.is_timeout() {
        tr(
            "Granello Cloud non risponde: controlla la connessione e riprova",
            "Granello Cloud is not answering: check your connection and try again",
        )
        .into()
    } else {
        trf!("Errore di rete: {}", "Network error: {}", e.without_url())
    }
}

const INVALID: (&str, &str) = ("Risposta non valida da Granello Cloud", "Invalid response from Granello Cloud");

async fn exchange(http: &reqwest::Client, cloud: &str, code: &str, verifier: &str, redirect_uri: &str) -> CmdResult<Connection> {
    let resp = http
        .post(format!("{}/connect", api_url(cloud)))
        .json(&serde_json::json!({ "code": code, "code_verifier": verifier, "redirect_uri": redirect_uri }))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(network_error)?;
    if !resp.status().is_success() {
        return Err(trf!(
            "Granello Cloud ha rifiutato il collegamento ({}): riprova",
            "Granello Cloud refused the connection ({}): try again",
            resp.status().as_u16()
        ));
    }
    let connection: Connection = resp.json().await.map_err(|_| tr(INVALID.0, INVALID.1).to_string())?;
    if connection.api_key.trim().is_empty() {
        return Err(tr(INVALID.0, INVALID.1).into());
    }
    Ok(connection)
}

/// La chiave smette di valere anche sul servizio. `true` se non vale più.
async fn revoke(http: &reqwest::Client, cloud: &str, key: &str) -> bool {
    let sent = http.delete(format!("{}/connect", api_url(cloud))).bearer_auth(key).timeout(Duration::from_secs(10)).send().await;
    // 401: era già scaduta o revocata dal sito
    sent.is_ok_and(|r| r.status().is_success() || r.status().as_u16() == 401)
}

// ---------------- impostazioni ----------------

fn cloud_provider<'a>(s: &'a Settings, cloud: &str) -> Option<&'a Provider> {
    let api = api_url(cloud);
    s.providers.iter().find(|p| p.kind == ProviderKind::Openai && p.base_url == api)
}

/// Aggiunge il provider, se manca, e gli affida note e chat solo dove non c'è già un modello che
/// funziona: chi ha scelto un altro servizio, o un modello locale, non si ritrova le note inviate
/// altrove per aver premuto «Collega».
fn configure(mut s: Settings, cloud: &str, defaults: &Defaults, works: impl Fn(&Provider) -> bool) -> (Settings, String) {
    let id = match cloud_provider(&s, cloud) {
        Some(p) => p.id.clone(),
        None => {
            let taken = |id: &str| s.providers.iter().any(|p| p.id == id);
            let id = std::iter::once(PROVIDER_ID.to_string())
                .chain((2..).map(|n| format!("{PROVIDER_ID}-{n}")))
                .find(|id| !taken(id))
                .unwrap_or_default();
            s.providers.push(Provider {
                id: id.clone(),
                name: "Granello Cloud".into(),
                kind: ProviderKind::Openai,
                base_url: api_url(cloud),
                context_tokens: None,
            });
            id
        }
    };
    let keep = |m: &ModelRef| m.provider_id != id && !m.model.is_empty() && s.providers.iter().any(|p| p.id == m.provider_id && works(p));
    let (keep_notes, keep_chat) = (keep(&s.notes_model), keep(&s.chat_model));
    // un modello del servizio già scelto resta quello
    let assign = |m: &mut ModelRef, keep: bool, model: &str| {
        if !keep && (m.provider_id != id || m.model.is_empty()) {
            *m = ModelRef { provider_id: id.clone(), model: model.into() };
        }
    };
    assign(&mut s.notes_model, keep_notes, &defaults.notes);
    assign(&mut s.chat_model, keep_chat, &defaults.chat);
    (s, id)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStatus {
    provider_id: String,
    connected: bool,
    email: String,
    credits: i64,
    defaults: Option<Defaults>,
}

impl CloudStatus {
    fn new(provider_id: String, config: Config) -> Self {
        CloudStatus { provider_id, connected: true, email: config.account.email, credits: config.credits, defaults: Some(config.defaults) }
    }

    fn off(provider_id: String) -> Self {
        CloudStatus { provider_id, connected: false, email: String::new(), credits: 0, defaults: None }
    }
}

/// Il collegamento in attesa del browser: uno alla volta, un nuovo tentativo annulla il precedente.
static PENDING: parking_lot::Mutex<Option<oneshot::Sender<()>>> = parking_lot::Mutex::new(None);

#[tauri::command]
pub async fn cloud_connect(app: AppHandle, state: State<'_, AppState>) -> CmdResult<CloudStatus> {
    use tauri_plugin_opener::OpenerExt;
    let cloud = cloud_url();
    let (cancel, cancelled) = oneshot::channel();
    *PENDING.lock() = Some(cancel);

    let open = |url: &str| app.opener().open_url(url, None::<&str>).map_err(err);
    let device = crate::vaults::computer_name();
    let connection = tokio::select! {
        done = connect(&state.http, &cloud, &device, open) => done?,
        // anche quando un altro tentativo prende il posto di questo
        _ = cancelled => return Err(tr("Collegamento annullato", "Connection cancelled").into()),
    };
    PENDING.lock().take();

    let (id, old_key) = {
        let main = state.main.lock();
        let settings = main.get_settings().map_err(err)?;
        let works =
            |p: &Provider| p.kind != ProviderKind::Anthropic || secrets::get_api_key(&state.data_dir, &p.id).ok().flatten().is_some();
        let (settings, id) = configure(settings, &cloud, &connection.config.defaults, works);
        let settings = settings.validated()?;
        let old_key = secrets::get_api_key(&state.data_dir, &id).ok().flatten();
        // prima la chiave: senza, il provider salvato non funzionerebbe
        secrets::set_api_key(&state.data_dir, &id, connection.api_key.trim()).map_err(err)?;
        main.save_settings(&settings).map_err(err)?;
        (id, old_key)
    };
    if let Some(old) = old_key.filter(|k| k != connection.api_key.trim()) {
        revoke(&state.http, &cloud, &old).await;
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
    }
    Ok(CloudStatus::new(id, connection.config))
}

/// L'indirizzo del provider Granello Cloud: l'interfaccia lo riconosce da qui.
#[tauri::command]
pub fn cloud_api_url() -> String {
    api_url(&cloud_url())
}

#[tauri::command]
pub fn cloud_connect_cancel() {
    if let Some(cancel) = PENDING.lock().take() {
        let _ = cancel.send(());
    }
}

/// Se questo computer è collegato, con quale account e quanti crediti restano.
#[tauri::command]
pub async fn cloud_status(state: State<'_, AppState>) -> CmdResult<Option<CloudStatus>> {
    let cloud = cloud_url();
    let settings = state.main.lock().get_settings().map_err(err)?;
    let Some(id) = cloud_provider(&settings, &cloud).map(|p| p.id.clone()) else {
        return Ok(None);
    };
    let Some(key) = secrets::get_api_key(&state.data_dir, &id).map_err(err)? else {
        return Ok(Some(CloudStatus::off(id)));
    };
    let resp = state
        .http
        .get(format!("{}/config", api_url(&cloud)))
        .bearer_auth(key)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(network_error)?;
    match resp.status().as_u16() {
        200 => {
            let config: Config = resp.json().await.map_err(|_| tr(INVALID.0, INVALID.1).to_string())?;
            Ok(Some(CloudStatus::new(id, config)))
        }
        // scaduta, revocata dal sito o di un'altra app
        401 | 403 => Ok(Some(CloudStatus::off(id))),
        code => Err(trf!("Granello Cloud ha risposto {code}", "Granello Cloud answered {code}")),
    }
}

/// Scollega questo computer: la chiave si cancella qui e sul servizio. `false` se il servizio non
/// ha risposto: la chiave lì vale ancora, e si può revocare dal sito.
#[tauri::command]
pub async fn cloud_disconnect(state: State<'_, AppState>) -> CmdResult<bool> {
    let cloud = cloud_url();
    let settings = state.main.lock().get_settings().map_err(err)?;
    let Some(id) = cloud_provider(&settings, &cloud).map(|p| p.id.clone()) else {
        return Ok(true);
    };
    let key = secrets::get_api_key(&state.data_dir, &id).map_err(err)?;
    secrets::set_api_key(&state.data_dir, &id, "").map_err(err)?;
    match key {
        Some(key) => Ok(revoke(&state.http, &cloud, &key).await),
        None => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVICE: &str = "Mac di Anna & Co";

    fn defaults() -> Defaults {
        Defaults { notes: "anthropic/notes".into(), chat: "anthropic/chat".into() }
    }

    #[test]
    fn the_challenge_follows_the_standard() {
        // l'esempio dell'appendice B di RFC 7636
        let s = Secrets { verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(), state: String::new() };
        assert_eq!(s.challenge(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let (a, b) = (Secrets::new(), Secrets::new());
        assert!(a.verifier.len() >= 43 && a.state.len() >= 16);
        assert!(a.verifier != b.verifier && a.state != b.state && a.verifier != a.state);
    }

    #[test]
    fn only_the_expected_answer_counts() {
        let head = |target: &str| format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        assert_eq!(read_answer(&head("/callback?code=c1&state=s1"), "s1"), Some(Answer::Code("c1".into())));
        assert_eq!(read_answer(&head("/callback?error=access_denied&state=s1"), "s1"), Some(Answer::Denied));
        for other in
            ["/callback?code=c1&state=s2", "/callback?code=c1", "/favicon.ico", "/other?code=c1&state=s1", "/callback?state=s1", "*"]
        {
            assert_eq!(read_answer(&head(other), "s1"), None, "{other}");
        }
        assert_eq!(read_answer("POST /callback?code=c1&state=s1 HTTP/1.1\r\n\r\n", "s1"), None);
        assert_eq!(read_answer("", "s1"), None);
    }

    #[test]
    fn connecting_never_moves_notes_away_from_a_model_that_works() {
        let works = |_: &Provider| true;
        let before = Settings::default().validated().unwrap();
        let (s, id) = configure(before.clone(), CLOUD, &defaults(), works);
        assert_eq!(id, PROVIDER_ID);
        assert_eq!((&s.notes_model, &s.chat_model), (&before.notes_model, &before.chat_model));
        // il provider c'è, e collegarsi di nuovo non lo raddoppia
        let (again, _) = configure(s.clone(), CLOUD, &defaults(), works);
        assert_eq!(again.providers, s.providers);
        assert!(s.validated().is_ok());
    }

    #[test]
    fn without_a_working_model_notes_and_chat_use_the_cloud() {
        let (mut s, id) = configure(Settings::default().validated().unwrap(), CLOUD, &defaults(), |_| false);
        assert_eq!(s.notes_model, ModelRef { provider_id: id.clone(), model: "anthropic/notes".into() });
        assert_eq!(s.chat_model, ModelRef { provider_id: id.clone(), model: "anthropic/chat".into() });
        // un modello del servizio scelto dall'utente resta al prossimo collegamento
        s.notes_model.model = "anthropic/better".into();
        let (s, _) = configure(s, CLOUD, &defaults(), |_| true);
        assert_eq!(s.notes_model.model, "anthropic/better");
    }

    /// Un servizio finto che risponde a una richiesta e la restituisce.
    async fn service(status: &'static str, body: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let request = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (mut seen, mut buf) = (String::new(), [0u8; 4096]);
            while !seen.ends_with('}') {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                seen.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            respond(stream, status, "Content-Type: application/json\r\n", body).await;
            seen
        });
        (url, request)
    }

    /// Il browser: prima una connessione vuota e una richiesta estranea, poi la risposta vera.
    fn browser(answer: &'static str) -> (impl FnOnce(&str) -> CmdResult<()>, mpsc::UnboundedReceiver<(String, String)>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let open = move |url: &str| {
            let url = reqwest::Url::parse(url).unwrap();
            tokio::spawn(async move {
                let get = |name: &str| url.query_pairs().find(|(k, _)| k == name).unwrap().1.into_owned();
                let redirect = get("redirect_uri");
                let port = redirect.split(':').nth(2).unwrap().split('/').next().unwrap().to_string();
                let _idle = TcpStream::connect(format!("127.0.0.1:{port}")).await.unwrap();
                let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
                let stray = http.get(format!("{redirect}?code=evil&state=wrong")).send().await.unwrap();
                assert_eq!(stray.status(), 404);
                let resp = http.get(format!("{redirect}?{answer}&state={}", get("state"))).send().await.unwrap();
                let location = resp.headers().get("location").map(|l| l.to_str().unwrap().to_string()).unwrap_or_default();
                let _ = tx.send((url.to_string(), location));
            });
            Ok(())
        };
        (open, rx)
    }

    #[tokio::test]
    async fn a_confirmed_connection_brings_the_key_and_the_settings() {
        let (cloud, request) = service(
            "200 OK",
            r#"{"api_key":"sk_new","expires_at":"2027-12-16T00:00:00Z","base_url":"https://elsewhere.example","account":{"name":"Anna","email":"anna@example.com"},"credits":960,"models":[{"id":"anthropic/notes","credit_factor":1}],"defaults":{"notes":"anthropic/notes","chat":"anthropic/chat"}}"#,
        )
        .await;
        let (open, mut seen) = browser("code=good");
        let c = connect(&reqwest::Client::new(), &cloud, DEVICE, open).await.unwrap();
        assert_eq!((c.api_key.as_str(), c.config.account.email.as_str(), c.config.credits), ("sk_new", "anna@example.com", 960));

        let (opened, location) = seen.recv().await.unwrap();
        assert_eq!(location, format!("{cloud}/connect/done?app=granello"));
        let url = reqwest::Url::parse(&opened).unwrap();
        let param = |name: &str| url.query_pairs().find(|(k, _)| k == name).unwrap().1.into_owned();
        assert_eq!(param("device"), DEVICE);

        // al servizio arrivano il codice giusto e il segreto che corrisponde a quanto annunciato
        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/granello/v1/connect "));
        let body: serde_json::Value = serde_json::from_str(&request[request.find('{').unwrap()..]).unwrap();
        assert_eq!(body["code"], "good");
        assert_eq!(body["redirect_uri"], param("redirect_uri"));
        let verifier = body["code_verifier"].as_str().unwrap().to_string();
        assert!(!opened.contains(&verifier), "il segreto non passa dal browser");
        assert_eq!(Secrets { verifier, state: String::new() }.challenge(), param("code_challenge"));
    }

    #[tokio::test]
    async fn a_refusal_connects_nothing() {
        let (open, _seen) = browser("error=access_denied");
        assert!(connect(&reqwest::Client::new(), "http://127.0.0.1:1", DEVICE, open).await.is_err());

        let (cloud, _request) = service("400 Bad Request", r#"{"error":{"message":"x"}}"#).await;
        let (open, mut seen) = browser("code=stale");
        assert!(connect(&reqwest::Client::new(), &cloud, DEVICE, open).await.unwrap_err().contains("400"));
        assert_eq!(seen.recv().await.unwrap().1, "", "senza chiave la pagina non dice che è andata bene");
    }

    /// Contro un servizio vero in locale: scrive in `GRANELLO_CLOUD_TEST` l'indirizzo da aprire nel
    /// browser, aspetta la conferma, poi legge la configurazione e si scollega.
    #[tokio::test]
    #[ignore = "serve il servizio in locale e qualcuno che confermi nel browser"]
    async fn against_a_local_service() {
        let cloud = cloud_url();
        assert!(cloud.starts_with("http://localhost:"), "imposta GRANELLO_CLOUD_URL");
        let http = reqwest::Client::new();
        let file = std::env::var("GRANELLO_CLOUD_TEST").unwrap();
        let c = connect(&http, &cloud, DEVICE, |url| std::fs::write(&file, url).map_err(err)).await.unwrap();
        println!("collegato: {} crediti {} modelli {:?}", c.config.account.email, c.config.credits, c.config.defaults);
        let config = |key: String| http.get(format!("{}/config", api_url(&cloud))).bearer_auth(key).send();
        assert_eq!(config(c.api_key.clone()).await.unwrap().status(), 200);
        let models = http.get(format!("{}/models", api_url(&cloud))).bearer_auth(&c.api_key).send().await.unwrap().text().await.unwrap();
        assert!(models.contains(&c.config.defaults.notes) && models.contains(&c.config.defaults.chat));
        assert!(revoke(&http, &cloud, &c.api_key).await);
        assert_eq!(config(c.api_key.clone()).await.unwrap().status(), 401);
        assert!(revoke(&http, &cloud, &c.api_key).await, "scollegarsi due volte non è un errore");
    }
}
