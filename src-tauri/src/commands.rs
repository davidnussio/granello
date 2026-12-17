use crate::audio::{self, Session, SessionConfig};
use crate::db::Db;
use crate::i18n::tr;
use crate::models::*;
use crate::transcribe::{self, TranscriberCache};
use crate::{attachments, calendar, contacts, gladia, keep, llm, prompts, recordings, secrets, vocabulary};
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

pub type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Un calendario configurato, con l'ultimo ICS scaricato.
#[derive(Default)]
pub struct CalendarFeed {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub fetched_at: Option<Instant>,
    pub ics: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Default)]
pub struct CalendarCache {
    /// Nell'ordine delle impostazioni.
    pub feeds: Vec<CalendarFeed>,
    pub notified: HashSet<String>,
}

impl CalendarCache {
    /// Allinea i feed ai calendari configurati, tenendo quanto già scaricato per quelli
    /// che non hanno cambiato indirizzo.
    fn sync(&mut self, calendars: &[Calendar]) {
        let mut old = std::mem::take(&mut self.feeds);
        self.feeds = calendars
            .iter()
            .map(|c| {
                let kept = old.iter().position(|f| f.id == c.id && f.url == c.url).map(|i| old.swap_remove(i));
                CalendarFeed { id: c.id.clone(), name: c.name.clone(), url: c.url.clone(), enabled: c.enabled, ..kept.unwrap_or_default() }
            })
            .collect();
    }

    /// Gli eventi dei calendari attivi e non nascosti nel vault aperto, in ordine di inizio. Lo
    /// stesso evento presente in più calendari compare una volta sola, dal primo che lo contiene.
    fn events_between(
        &self,
        from: chrono::DateTime<chrono::Utc>,
        to: chrono::DateTime<chrono::Utc>,
        hidden: &[String],
    ) -> Vec<CalendarEvent> {
        let mut seen = HashSet::new();
        let mut events = Vec::new();
        for f in self.feeds.iter().filter(|f| f.enabled && !hidden.contains(&f.id)) {
            let Some(ics) = &f.ics else { continue };
            for mut e in calendar::events_between(ics, from, to) {
                if seen.insert(e.id.clone()) {
                    e.calendar_id = f.id.clone();
                    events.push(e);
                }
            }
        }
        events.sort_by_key(|e| e.start);
        events
    }
}

/// Ordine dei lock, per non bloccarsi a vicenda: prima `db`, poi `main` o `vault`. Chi tiene
/// `main` o `vault` non prende `db`.
pub struct AppState {
    /// Il database del vault aperto: meeting, trascrizioni, progetti, persone, chat.
    pub db: Arc<Mutex<Db>>,
    /// Il database nella cartella dell'app: impostazioni, template ed elenco dei vault valgono
    /// per tutti i vault. Con il vault principale aperto è lo stesso file di `db`.
    pub main: Arc<Mutex<Db>>,
    /// Il vault aperto: dove stanno allegati, audio e registrazioni dei suoi meeting.
    pub vault: parking_lot::RwLock<crate::vaults::Open>,
    /// La cartella dell'app: modelli, chiavi e il vault principale.
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub transcribers: Arc<TranscriberCache>,
    pub session: Mutex<Option<Session>>,
    /// La dettatura di una richiesta per l'AI, se in corso.
    pub dictation: Mutex<Option<audio::Dictation>>,
    pub calendar: tokio::sync::Mutex<CalendarCache>,
    pub downloading: Mutex<HashSet<String>>,
    /// Client HTTP condiviso (pool di connessioni, timeout di connessione e di lettura).
    pub http: reqwest::Client,
    /// Client per i modelli AI: un modello locale può impiegare minuti a leggere una
    /// trascrizione lunga prima di emettere il primo token.
    pub llm_http: reqwest::Client,
    /// Generazioni AI in corso, per poterle annullare: stream_id -> flag di annullamento.
    pub streams: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Lavori in corso sul vault aperto: le trascrizioni (dopo lo stop di una registrazione i
    /// blocchi in coda si trascrivono ancora in background) e i lavori lunghi di [`Work`].
    pub working: Arc<std::sync::atomic::AtomicUsize>,
}

impl AppState {
    /// La cartella del vault aperto.
    pub fn vault_dir(&self) -> PathBuf {
        self.vault.read().dir.clone()
    }

    /// La cartella scelta nelle Impostazioni per le registrazioni vale per il vault principale:
    /// gli altri vault tengono tutto nella propria cartella.
    pub fn chosen_recordings<'a>(&self, settings: &'a Settings) -> Option<&'a str> {
        if self.vault.read().id == crate::vaults::MAIN_ID {
            settings.recordings_dir.as_deref()
        } else {
            None
        }
    }

    /// C'è qualcosa in corso sul vault aperto: registrazione (anche la coda di trascrizione
    /// dopo lo stop), dettatura, una generazione dell'AI o un altro lavoro lungo. Finché dura
    /// non si può passare a un altro vault.
    pub fn busy(&self) -> bool {
        self.session.lock().is_some()
            || self.working.load(Ordering::SeqCst) > 0
            || self.dictation.lock().is_some()
            || !self.streams.lock().is_empty()
    }

    /// Comincia un lavoro lungo sul vault aperto.
    pub fn work(&self) -> Work<'_> {
        self.working.fetch_add(1, Ordering::SeqCst);
        let v = self.vault.read();
        Work { state: self, vault: v.id.clone(), dir: v.dir.clone() }
    }
}

/// Un lavoro lungo sul vault aperto (affinamento online, generazione dell'AI, unione di
/// registrazioni). Finché esiste il vault non si cambia. Se il vault cambia lo stesso (il
/// lavoro è partito proprio mentre si cambiava), [`Work::db`] se ne accorge: il risultato
/// non finisce nel database di un altro vault.
pub struct Work<'a> {
    state: &'a AppState,
    vault: String,
    /// La cartella del vault su cui il lavoro è cominciato.
    pub dir: PathBuf,
}

impl Work<'_> {
    /// Il database del vault su cui il lavoro è cominciato, se è ancora quello aperto.
    pub fn db(&self) -> CmdResult<parking_lot::MutexGuard<'_, Db>> {
        let db = self.state.db.lock();
        if self.state.vault.read().id != self.vault {
            return Err(tr(
                "Hai aperto un altro vault mentre il lavoro era in corso: il risultato non è stato salvato. Riapri il vault e riprova.",
                "You opened another vault while this was running: the result was not saved. Reopen the vault and try again.",
            )
            .into());
        }
        Ok(db)
    }

    /// Errore se nel frattempo si è aperto un altro vault.
    pub fn check(&self) -> CmdResult<()> {
        self.db().map(drop)
    }
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        self.state.working.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `idle`: tempo massimo senza ricevere dati prima di considerare morta la connessione.
pub fn http_client(idle: Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Granello/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(idle)
        .build()
        .expect("client HTTP")
}

/// Registra una generazione annullabile e la rimuove quando esce dallo scope.
struct StreamGuard<'a> {
    state: &'a AppState,
    id: String,
    cancel: Arc<AtomicBool>,
}

impl<'a> StreamGuard<'a> {
    fn new(state: &'a AppState, id: &str) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        state.streams.lock().insert(id.to_string(), cancel.clone());
        Self { state, id: id.to_string(), cancel }
    }
}

impl Drop for StreamGuard<'_> {
    fn drop(&mut self) {
        self.state.streams.lock().remove(&self.id);
    }
}

#[tauri::command]
pub fn cancel_stream(state: State<AppState>, stream_id: String) {
    if let Some(flag) = state.streams.lock().get(&stream_id) {
        flag.store(true, Ordering::SeqCst);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeltaEvent<'a> {
    stream_id: &'a str,
    delta: &'a str,
}

// ---------------- meetings ----------------

#[tauri::command]
pub fn list_meetings(state: State<AppState>, query: Option<String>) -> CmdResult<Vec<MeetingSummary>> {
    state.db.lock().list_meetings(query.as_deref()).map_err(err)
}

#[tauri::command]
pub fn get_meeting(state: State<AppState>, id: String) -> CmdResult<MeetingDetail> {
    let db = state.db.lock();
    let meeting = db.get_meeting(&id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
    let segments = db.segments(&id).map_err(err)?;
    Ok(MeetingDetail { meeting, segments })
}

#[tauri::command]
pub fn create_meeting(
    state: State<AppState>,
    title: String,
    calendar_event_id: Option<String>,
    attendees: Option<Vec<String>>,
    template_id: Option<String>,
) -> CmdResult<Meeting> {
    let db = state.db.lock();
    if let Some(ev) = calendar_event_id.as_deref() {
        if let Some(existing) = db.meeting_for_event(ev).map_err(err)? {
            return db.get_meeting(&existing).map_err(err)?.ok_or_else(|| "meeting".into());
        }
    }
    // i template stanno nel database principale: le note di partenza arrivano da lì
    let notes = match template_id.as_deref() {
        Some(t) => state.main.lock().get_template(t).map_err(err)?.map(|t| t.notes_md).unwrap_or_default(),
        None => String::new(),
    };
    db.create_meeting_with(
        &title,
        calendar_event_id.as_deref(),
        &attendees.unwrap_or_default(),
        template_id.as_deref(),
        &notes,
        state.vault.read().min_privacy,
    )
    .map_err(err)
}

#[tauri::command]
pub fn update_meeting(
    state: State<AppState>,
    id: String,
    title: Option<String>,
    notes_md: Option<String>,
    enhanced_md: Option<String>,
    template_id: Option<String>,
) -> CmdResult<()> {
    state.db.lock().update_meeting(&id, title.as_deref(), notes_md.as_deref(), enhanced_md.as_deref(), template_id.as_deref()).map_err(err)
}

/// Aggiorna partecipanti, gruppi e/o tag di un meeting (i campi assenti restano invariati).
#[tauri::command]
pub fn update_meeting_meta(
    state: State<AppState>,
    id: String,
    attendees: Option<Vec<String>>,
    group_ids: Option<Vec<String>>,
    tags: Option<Vec<String>>,
) -> CmdResult<Meeting> {
    // le email note dal calendario finiscono in rubrica insieme ai nomi
    let known_emails: Vec<(String, Option<String>)> = match &attendees {
        Some(_) => calendar_people(&state),
        None => Vec::new(),
    };
    let from_contacts = attendees.is_some() && contacts_enabled(&state);
    let db = state.db.lock();
    if let Some(names) = attendees {
        let people: Vec<(String, Option<String>)> = normalize_names(names, 80, MAX_ATTENDEES)
            .into_iter()
            .map(|name| {
                let email = known_emails.iter().find(|(n, _)| same_name(n, &name)).and_then(|(_, e)| e.clone());
                // con la rubrica del Mac attiva, l'email di chi in Granello non ne ha ancora una
                let email = email.or_else(|| {
                    (from_contacts && db.person_email(&name).ok().flatten().is_none()).then(|| contacts::email_for(&name)).flatten()
                });
                (name, email)
            })
            .collect();
        // «E. Rossi» scritto a mano o arrivato dal calendario è Elena Rossi, se è uno dei suoi nomi
        let people = db.canonical_people(&people).map_err(err)?;
        db.set_attendees(&id, &people).map_err(err)?;
    }
    if let Some(groups) = group_ids {
        db.set_meeting_groups(&id, &groups).map_err(err)?;
    }
    if let Some(tags) = tags {
        db.set_tags(&id, &normalize_tags(tags)).map_err(err)?;
    }
    db.get_meeting(&id).map_err(err)?.ok_or_else(|| tr("Nota non trovata", "Note not found").into())
}

/// Persone presenti negli eventi del calendario in cache. Non aspetta mai: se il calendario
/// è in aggiornamento in questo momento, semplicemente non propone nulla.
fn calendar_people(state: &AppState) -> Vec<(String, Option<String>)> {
    state
        .calendar
        .try_lock()
        .ok()
        .map(|c| {
            let mut people: Vec<(String, Option<String>)> = Vec::new();
            for ics in c.feeds.iter().filter(|f| f.enabled).filter_map(|f| f.ics.as_deref()) {
                for (name, email) in calendar::all_attendees(ics) {
                    if !people.iter().any(|(n, _)| same_name(n, &name)) {
                        people.push((name, email));
                    }
                }
            }
            people
        })
        .unwrap_or_default()
}

// ---------- tag e persone ----------

/// Quanti meeting di esempio sono caricati (0 = nessuno).
#[tauri::command]
pub fn demo_status(state: State<AppState>) -> CmdResult<usize> {
    state.db.lock().demo_count().map_err(err)
}

/// Carica i meeting di esempio nella lingua dell'interfaccia. Ritorna quanti sono.
#[tauri::command]
pub fn load_demo(state: State<AppState>) -> CmdResult<usize> {
    let data = crate::demo::load(crate::i18n::lang()).map_err(err)?;
    let db = state.db.lock();
    db.insert_demo(&data).map_err(err)?;
    // anche i meeting di esempio rispettano la privacy minima del vault
    db.raise_privacy(state.vault.read().min_privacy).map_err(err)?;
    Ok(data.meetings.len())
}

/// Toglie i meeting di esempio; i meeting dell'utente non vengono toccati.
#[tauri::command]
pub fn remove_demo(state: State<AppState>) -> CmdResult<usize> {
    if state.session.lock().as_ref().is_some_and(|s| s.meeting_id.starts_with(crate::demo::ID_PREFIX)) {
        return Err(
            tr("Ferma la registrazione prima di togliere i dati di esempio", "Stop the recording before removing the sample data").into()
        );
    }
    // i nomi di progetti e persone sono gli stessi nelle due lingue
    let data = crate::demo::load(crate::i18n::lang()).map_err(err)?;
    state.db.lock().remove_demo(&data).map_err(err)
}

#[tauri::command]
pub fn list_projects(state: State<AppState>) -> CmdResult<Vec<Project>> {
    state.db.lock().list_projects().map_err(err)
}

/// Crea un progetto (`id` assente) o ne cambia nome, colore e descrizione.
#[tauri::command]
pub fn save_project(
    state: State<AppState>,
    id: Option<String>,
    name: String,
    color: String,
    description: String,
    parent_id: Option<String>,
) -> CmdResult<Project> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    if name.is_empty() {
        return Err(tr("Dai un nome al progetto", "Give the project a name").into());
    }
    // un colore che non si conosce vale come nessuno: il progetto prende quello predefinito
    let color = if PROJECT_COLORS.contains(&color.as_str()) { color.as_str() } else { "" };
    let description: String = description.trim().chars().take(600).collect();
    let parent = parent_id.filter(|p| !p.is_empty());
    state.db.lock().save_project(id.as_deref().unwrap_or(""), &name, color, &description, parent.as_deref()).map_err(err)
}

/// Archivia un progetto chiuso, o lo riporta tra quelli attivi.
#[tauri::command]
pub fn archive_project(state: State<AppState>, id: String, archived: bool) -> CmdResult<Vec<Project>> {
    let db = state.db.lock();
    db.archive_project(&id, archived).map_err(err)?;
    db.list_projects().map_err(err)
}

/// Elimina un progetto: i suoi meeting restano, senza progetto.
#[tauri::command]
pub fn delete_project(state: State<AppState>, id: String) -> CmdResult<Vec<Project>> {
    let db = state.db.lock();
    db.delete_project(&id).map_err(err)?;
    db.list_projects().map_err(err)
}

#[tauri::command]
pub fn list_groups(state: State<AppState>) -> CmdResult<Vec<Group>> {
    state.db.lock().list_groups().map_err(err)
}

/// Crea un gruppo (`id` assente) o ne cambia nome, colore, descrizione, genitore, tipo e membri.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn save_group(
    state: State<AppState>,
    id: Option<String>,
    name: String,
    color: String,
    description: String,
    parent_id: Option<String>,
    kind: GroupKind,
    members: Vec<String>,
    emails: Option<Vec<String>>,
) -> CmdResult<Group> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    if name.is_empty() {
        return Err(tr("Dai un nome al gruppo", "Give the group a name").into());
    }
    let color = if PROJECT_COLORS.contains(&color.as_str()) { color.as_str() } else { "" };
    let description: String = description.trim().chars().take(600).collect();
    let parent = parent_id.filter(|p| !p.is_empty());
    let members = normalize_names(members, 80, MAX_GROUP_MEMBERS);
    // le mailing list: indirizzi veri, minuscoli, senza doppioni
    let emails: Vec<String> = normalize_names(
        emails.unwrap_or_default().into_iter().map(|e| e.trim().to_lowercase()).filter(|e| e.contains('@')).collect(),
        120,
        20,
    );
    state
        .db
        .lock()
        .save_group(id.as_deref().unwrap_or(""), &name, color, &description, parent.as_deref(), kind, &members, &emails)
        .map_err(err)
}

/// Aggiunge e toglie persone da un gruppo.
#[tauri::command]
pub fn change_group_members(state: State<AppState>, id: String, add: Vec<String>, remove: Vec<String>) -> CmdResult<Group> {
    let add = normalize_names(add, 80, MAX_GROUP_MEMBERS);
    state.db.lock().change_group_members(&id, &add, &remove).map_err(err)
}

/// Elimina un gruppo: le note e le persone restano.
#[tauri::command]
pub fn delete_group(state: State<AppState>, id: String) -> CmdResult<Vec<Group>> {
    let db = state.db.lock();
    db.delete_group(&id).map_err(err)?;
    db.list_groups().map_err(err)
}

/// Mette uno o più meeting in un progetto, o li toglie dal loro (`project_id` assente).
#[tauri::command]
pub fn set_meetings_project(state: State<AppState>, ids: Vec<String>, project_id: Option<String>) -> CmdResult<()> {
    state.db.lock().set_meetings_project(&ids, project_id.as_deref()).map_err(err)
}

/// Fissa uno o più meeting in cima alla barra laterale, o li toglie dai fissati.
#[tauri::command]
pub fn set_meetings_pinned(state: State<AppState>, ids: Vec<String>, pinned: bool) -> CmdResult<()> {
    state.db.lock().set_meetings_pinned(&ids, pinned).map_err(err)
}

/// Apre la stampa di sistema sulla finestra: da lì si stampa o si salva in PDF. Dal
/// JavaScript `window.print()` non è affidabile nella webview di macOS.
#[tauri::command]
pub fn print_window(window: tauri::WebviewWindow) -> CmdResult<()> {
    window.print().map_err(err)
}

/// Aggiunge e toglie tag a più meeting insieme (la selezione multipla della Libreria).
#[tauri::command]
pub fn tag_meetings(state: State<AppState>, ids: Vec<String>, add: Vec<String>, remove: Vec<String>) -> CmdResult<()> {
    state.db.lock().tag_meetings(&ids, &normalize_tags(add), &normalize_tags(remove)).map_err(err)
}

/// Decisioni, azioni e citazioni di tutti i meeting, lette dalle note.
#[tauri::command]
pub fn list_items(state: State<AppState>) -> CmdResult<Vec<crate::items::Item>> {
    state.db.lock().list_items().map_err(err)
}

/// Spunta un'azione nella nota dov'è scritta, o la riapre.
#[tauri::command]
pub fn set_action_done(state: State<AppState>, id: String, done: bool) -> CmdResult<()> {
    if state.db.lock().set_action_done(&id, done).map_err(err)? {
        return Ok(());
    }
    Err(tr(
        "L'azione non c'è più: il testo della nota è cambiato. Apri la nota per vederla com'è adesso.",
        "The action is no longer there: the note's text has changed. Open the note to see it as it is now.",
    )
    .into())
}

#[tauri::command]
pub fn list_tags(state: State<AppState>) -> CmdResult<Vec<TagCount>> {
    state.db.lock().all_tags().map_err(err)
}

#[tauri::command]
pub fn list_people(state: State<AppState>) -> CmdResult<Vec<Person>> {
    state.db.lock().list_people().map_err(err)
}

#[tauri::command]
pub fn delete_person(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.db.lock().delete_person(id).map_err(err)
}

/// Cambia nome ed email di una persona; il nome nuovo arriva nei meeting e nelle note.
#[tauri::command]
pub fn update_person(
    state: State<AppState>,
    id: i64,
    name: String,
    email: Option<String>,
    role: Option<String>,
    aliases: Option<Vec<String>>,
) -> CmdResult<Vec<Person>> {
    let db = state.db.lock();
    db.update_person_details(id, &name, email.as_deref(), role.as_deref(), aliases.as_deref()).map_err(err)?;
    db.list_people().map_err(err)
}

/// Gruppi da proporre: le persone che si ritrovano spesso nelle note, e gli invitati degli
/// eventi ricorrenti del calendario (lo stesso evento più volte nei prossimi giorni).
#[tauri::command]
pub async fn suggested_groups(state: State<'_, AppState>) -> CmdResult<Vec<SuggestedGroup>> {
    let events = current_events(&state).await;
    let db = state.db.lock();
    let mut out = db.suggested_groups().map_err(err)?;
    let groups = db.list_groups().map_err(err)?;
    let key = |names: &[String]| {
        let mut k: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        k.sort();
        k
    };
    let mut seen: Vec<Vec<String>> = groups.iter().map(|g| key(&g.all_members)).chain(out.iter().map(|s| key(&s.members))).collect();
    // un evento ricorrente compare più volte, con lo stesso UID prima della @
    let mut series: Vec<(String, &CalendarEvent, usize)> = Vec::new();
    for e in &events {
        let uid = e.id.split('@').next().unwrap_or(&e.id).to_string();
        match series.iter_mut().find(|(u, _, _)| *u == uid) {
            Some((_, _, n)) => *n += 1,
            None => series.push((uid, e, 1)),
        }
    }
    for (_, event, count) in series {
        if count < 2 {
            continue;
        }
        let members: Vec<String> = db.canonical_people(&event.people).map_err(err)?.into_iter().map(|(n, _)| n).collect();
        if !(3..=TEAM_SIZE).contains(&members.len()) || seen.contains(&key(&members)) {
            continue;
        }
        seen.push(key(&members));
        out.push(SuggestedGroup { name: event.title.clone(), members, meetings: 0, recurring: true, meeting_ids: Vec::new() });
    }
    Ok(out)
}

/// Mette un gruppo nelle note da cui è nata la proposta.
#[tauri::command]
pub fn add_group_to_meetings(state: State<AppState>, id: String, meeting_ids: Vec<String>) -> CmdResult<Vec<Group>> {
    let db = state.db.lock();
    db.add_group_to_meetings(&id, &meeting_ids).map_err(err)?;
    db.list_groups().map_err(err)
}

/// Le coppie di persone che sembrano la stessa, da unire.
#[tauri::command]
pub fn possible_duplicates(state: State<AppState>) -> CmdResult<Vec<Duplicate>> {
    state.db.lock().possible_duplicates().map_err(err)
}

/// Unisce `from` in `into`: resta `into`, con i meeting di tutte e due.
#[tauri::command]
pub fn merge_people(state: State<AppState>, from: i64, into: i64) -> CmdResult<Vec<Person>> {
    let db = state.db.lock();
    db.merge_people(from, into).map_err(err)?;
    db.list_people().map_err(err)
}

/// Quanto si può leggere della rubrica del Mac.
#[tauri::command]
pub fn contacts_access() -> contacts::Access {
    contacts::access()
}

/// Chiede a macOS il permesso di leggere la rubrica; aspetta la risposta dell'utente.
#[tauri::command]
pub async fn request_contacts_access() -> CmdResult<contacts::Access> {
    tokio::task::spawn_blocking(contacts::request_access).await.map_err(err)
}

/// Fa scegliere un file vCard e ne legge le persone, senza aggiungerle: le sceglie l'utente.
/// Le proposte scartate di un tipo («dupe», «group», «hint», «event»).
#[tauri::command]
pub fn list_dismissals(state: State<AppState>, kind: String) -> CmdResult<Vec<String>> {
    state.db.lock().list_dismissals(&kind).map_err(err)
}

/// Scarta delle proposte: non tornano, neanche sugli altri Mac.
#[tauri::command]
pub fn dismiss(state: State<AppState>, kind: String, keys: Vec<String>) -> CmdResult<()> {
    state.db.lock().dismiss(&kind, &keys).map_err(err)
}

/// Esporta rubrica e gruppi in un file CSV scelto dall'utente. Ritorna dove l'ha salvato, o
/// `None` se ha annullato.
#[tauri::command]
pub async fn export_people(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Option<String>> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let csv = state.db.lock().export_people_csv().map_err(err)?;
    let mut dialog = app
        .dialog()
        .file()
        .set_title(tr("Esporta persone e gruppi", "Export people and groups"))
        .set_file_name(tr("persone.csv", "people.csv"))
        .add_filter("CSV", &["csv"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dialog.save_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.map_err(err)? else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(err)?;
    // con il BOM Excel riconosce gli accenti
    std::fs::write(&path, format!("\u{feff}{csv}")).map_err(err)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn pick_vcard(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Option<Vec<ImportedPerson>>> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    const MAX_BYTES: u64 = 20 * 1024 * 1024;

    let mut dialog = app
        .dialog()
        .file()
        .set_title(tr("Scegli un file di contatti", "Choose a contacts file"))
        .add_filter(tr("Contatti (vCard o CSV)", "Contacts (vCard or CSV)"), &["vcf", "vcard", "csv", "tsv", "txt"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dialog.pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.map_err(err)? else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(err)?;
    let size = std::fs::metadata(&path).map_err(err)?.len();
    if size > MAX_BYTES {
        return Err(tr(
            "Il file è troppo grande per una rubrica (più di 20 MB): esporta solo i contatti che ti servono.",
            "The file is too big for an address book (over 20 MB): export only the contacts you need.",
        )
        .into());
    }
    // leggere un file grande non ferma il resto dell'app
    let rows: Vec<contacts::Row> = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<contacts::Row>> {
        let bytes = std::fs::read(&path)?;
        let text = String::from_utf8_lossy(&bytes);
        // un vCard comincia con BEGIN:VCARD; tutto il resto si legge come un elenco CSV
        Ok(if text.trim_start().to_ascii_uppercase().starts_with("BEGIN:VCARD") {
            contacts::parse_vcard_rows(&text)
        } else {
            contacts::parse_csv(&text)
        })
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    if rows.is_empty() {
        return Err(tr(
            "Nel file non ci sono contatti con un nome: scegli un file .vcf (da Contatti, Google o Outlook) o un CSV con una colonna per il nome.",
            "The file has no contacts with a name: choose a .vcf file (from Contacts, Google or Outlook) or a CSV with a column for the name.",
        )
        .into());
    }
    let db = state.db.lock();
    let known = db.list_people().map_err(err)?;
    // come la vede la rubrica: dall'email prima, un omonimo con un'altra email è un'altra persona
    let pairs: Vec<(String, Option<String>)> = rows.iter().map(|r| (r.name.clone(), r.email.clone())).collect();
    let canonical = db.canonical_each(&pairs).map_err(err)?;
    let mut out = Vec::with_capacity(rows.len());
    for (r, (name, email)) in rows.into_iter().zip(canonical) {
        out.push(ImportedPerson { known: known.iter().any(|p| same_name(&p.name, &name)), name, email, role: r.role, groups: r.groups });
    }
    Ok(Some(out))
}

/// Aggiunge alla rubrica le persone scelte (da un file vCard). Chi c'è già riceve l'email,
/// se non ne aveva una.
#[tauri::command]
pub fn add_people(state: State<AppState>, people: Vec<ImportedPerson>) -> CmdResult<Vec<Person>> {
    let db = state.db.lock();
    // con ruolo e gruppi, se il file li aveva: i gruppi che mancano si creano
    db.import_people(&people).map_err(err)?;
    db.list_people().map_err(err)
}

/// Completa con la rubrica del Mac le email delle persone che non ne hanno. Restituisce
/// quante ne ha trovate.
#[tauri::command]
pub async fn fill_emails_from_contacts(state: State<'_, AppState>) -> CmdResult<usize> {
    if !contacts::access().readable() {
        return Err(tr(
            "Granello non può leggere la rubrica: consentilo in Impostazioni di Sistema → Privacy e sicurezza → Contatti.",
            "Granello can't read your contacts: allow it in System Settings → Privacy & Security → Contacts.",
        )
        .into());
    }
    let missing = state.db.lock().people_without_email().map_err(err)?;
    let found: Vec<(i64, String)> = tokio::task::spawn_blocking(move || {
        missing.into_iter().filter_map(|(id, name)| contacts::email_for(&name).map(|e| (id, e))).collect()
    })
    .await
    .map_err(err)?;
    let db = state.db.lock();
    let mut filled = 0;
    for (id, email) in found {
        if db.fill_person_email(id, &email).map_err(err)? {
            filled += 1;
        }
    }
    Ok(filled)
}

/// Legge la rubrica del Mac solo se l'utente l'ha attivata e macOS lo permette.
fn contacts_enabled(state: &AppState) -> bool {
    contacts_turned_on(state) && contacts::access().readable()
}

/// L'utente ha attivato la rubrica in Impostazioni → Persone. Le impostazioni stanno nel
/// database dell'app, non in quello del vault aperto: valgono per tutti i vault.
fn contacts_turned_on(state: &AppState) -> bool {
    state.main.lock().get_settings().map(|s| s.contacts_suggestions).unwrap_or(false)
}

/// Completamento automatico dei partecipanti: prima la rubrica (usati di recente),
/// poi i nomi letti dal calendario che in rubrica non ci sono ancora.
#[tauri::command]
pub fn suggest_people(state: State<AppState>, query: String) -> CmdResult<Vec<PersonSuggestion>> {
    const LIMIT: usize = 8;
    let q = query.trim().to_lowercase();
    let mut out: Vec<PersonSuggestion> = state
        .db
        .lock()
        .search_people(&q, LIMIT)
        .map_err(err)?
        .into_iter()
        .map(|p| {
            // trovata da uno degli altri nomi: la proposta dice quale
            let alias =
                (!p.name.to_lowercase().contains(&q)).then(|| p.aliases.iter().find(|a| a.to_lowercase().contains(&q)).cloned()).flatten();
            PersonSuggestion { name: p.name, email: p.email, alias, source: "people".into() }
        })
        .collect();
    for (name, email) in calendar_people(&state) {
        if out.len() >= LIMIT {
            break;
        }
        let matches = name.to_lowercase().contains(&q) || email.as_deref().map(|e| e.to_lowercase().contains(&q)).unwrap_or(false);
        if matches && !out.iter().any(|o| same_name(&o.name, &name)) {
            out.push(PersonSuggestion { name, email, alias: None, source: "calendar".into() });
        }
    }
    // per ultima la rubrica del Mac: solo se attivata, e solo chi non è già proposto
    if out.len() < LIMIT && contacts_enabled(&state) {
        for (name, email) in contacts::search(&q, LIMIT) {
            if out.len() >= LIMIT {
                break;
            }
            if !out.iter().any(|o| same_name(&o.name, &name)) {
                out.push(PersonSuggestion { name, email, alias: None, source: "contacts".into() });
            }
        }
    }
    Ok(out)
}

/// L'evento di calendario che si svolge all'ora del meeting, se ha partecipanti:
/// serve a proporre "importa i partecipanti da…" sui meeting creati a mano.
#[tauri::command]
pub async fn calendar_match(state: State<'_, AppState>, meeting_id: String) -> CmdResult<Option<CalendarEvent>> {
    const SLACK_MS: i64 = 10 * 60_000;
    let (when, linked) = {
        let db = state.db.lock();
        let m = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        (m.started_at.unwrap_or(m.created_at), m.calendar_event_id)
    };
    let events = current_events(&state).await;
    let pick = events
        .iter()
        .filter(|e| !e.attendees.is_empty())
        // l'evento a cui il meeting è già collegato vince; altrimenti quello in corso a quell'ora
        .find(|e| linked.as_deref() == Some(e.id.as_str()))
        .or_else(|| {
            events
                .iter()
                .filter(|e| !e.attendees.is_empty() && e.start - SLACK_MS <= when && when < e.end)
                .min_by_key(|e| (e.start - when).abs())
        });
    let Some(mut event) = pick.cloned() else {
        return Ok(None);
    };
    // gli invitati come sono in rubrica: «E. Rossi» (o la sua email) è Elena Rossi
    let known = state.db.lock().canonical_people(&event.people).map_err(err)?;
    event.attendees = known.into_iter().map(|(name, _)| name).collect();
    Ok(Some(event))
}

#[tauri::command]
pub fn delete_meeting(state: State<AppState>, id: String) -> CmdResult<()> {
    if state.session.lock().as_ref().map(|s| s.meeting_id == id).unwrap_or(false) {
        return Err(tr("Ferma la registrazione prima di eliminare la nota", "Stop the recording before deleting the note").into());
    }
    let db = state.db.lock();
    let meeting = db.get_meeting(&id).map_err(err)?;
    // le registrazioni salvate se ne vanno con il meeting: prima i file, le righe seguono
    for r in db.recordings(Some(&id)).unwrap_or_default() {
        let _ = std::fs::remove_file(&r.path);
        recordings::forget_waveform(&state.vault_dir(), r.id);
    }
    db.delete_meeting(&id).map_err(err)?;
    keep::remove(&state.vault_dir(), &id);
    // gli allegati citati solo da questo meeting se ne vanno con lui
    if let Some(m) = meeting {
        let text = format!("{}\n{}", m.notes_md, m.enhanced_md.unwrap_or_default());
        for path in attachments::referenced(&text) {
            if !db.attachment_in_use(&path).unwrap_or(true) {
                attachments::remove(&state.vault_dir(), &path);
            }
        }
    }
    Ok(())
}

// ---------------- privacy ----------------

#[cfg(test)]
mod privacy_tests {
    use super::*;

    #[test]
    fn system_locale_keeps_the_chosen_region() {
        assert_eq!(locale_tag("en_US@rg=chzzzz").as_deref(), Some("en-CH"));
        assert_eq!(locale_tag("it_CH").as_deref(), Some("it-CH"));
        assert_eq!(locale_tag("en_US\n").as_deref(), Some("en-US"));
        assert_eq!(locale_tag("de").as_deref(), Some("de"));
        assert_eq!(locale_tag("fr_FR@calendar=gregorian;rg=cazzzz").as_deref(), Some("fr-CA"));
        assert_eq!(locale_tag(""), None);
    }

    #[test]
    fn only_servers_on_this_mac_are_local() {
        let provider = |kind, url: &str| Provider { kind, base_url: url.into(), ..Default::default() };
        for url in ["http://localhost:1234/v1", "http://127.0.0.1:11434/v1", "http://[::1]:8080/v1", "http://ollama.localhost/v1"] {
            assert!(provider_is_local(&provider(ProviderKind::Openai, url)), "{url}");
        }
        for url in ["https://api.openai.com/v1", "http://192.168.1.20:1234/v1", "http://localhost.example.com/v1", "", "non è un indirizzo"]
        {
            assert!(!provider_is_local(&provider(ProviderKind::Openai, url)), "{url}");
        }
        // Anthropic è sempre online, qualunque indirizzo abbia
        assert!(!provider_is_local(&provider(ProviderKind::Anthropic, "http://localhost:1234")));
    }
}

/// Quanto di questo meeting può uscire dal Mac, a prescindere dalle impostazioni generali.
#[tauri::command]
pub fn set_meeting_privacy(state: State<AppState>, id: String, privacy: Privacy) -> CmdResult<()> {
    let min = state.vault.read().min_privacy;
    if privacy < min {
        return Err(tr(
            "Questo vault non permette un livello di privacy più basso. Cambialo in Impostazioni → Vault.",
            "This vault does not allow a lower privacy level. Change it in Settings → Vaults.",
        )
        .into());
    }
    state.db.lock().set_privacy(&id, privacy).map_err(err)?;
    // con un livello di privacy l'audio non deve più poter uscire: quello conservato si cancella
    if privacy != Privacy::Open {
        keep::remove(&state.vault_dir(), &id);
    }
    Ok(())
}

/// Una parte di trascrizione su cui agire: un segmento e, se non è tutto, i caratteri da-a.
#[derive(serde::Deserialize)]
pub struct TranscriptPart {
    id: i64,
    start: Option<usize>,
    end: Option<usize>,
}

/// Oscura subito e per sempre le parti indicate: il testo originale viene cancellato.
/// Ritorna la trascrizione aggiornata.
#[tauri::command]
pub fn redact_transcript(state: State<AppState>, meeting_id: String, parts: Vec<TranscriptPart>) -> CmdResult<Vec<TranscriptSegment>> {
    let parts: Vec<(i64, Option<(usize, usize)>)> = parts.iter().map(|p| (p.id, p.start.zip(p.end))).collect();
    let db = state.db.lock();
    db.redact(&meeting_id, &parts).map_err(err)?;
    // l'audio conservato contiene ancora ciò che è stato oscurato: non deve più poter uscire
    keep::remove(&state.vault_dir(), &meeting_id);
    // lo stesso vale per le registrazioni salvate: le parole oscurate lì si sentirebbero ancora
    for r in db.recordings(Some(&meeting_id)).unwrap_or_default() {
        let _ = std::fs::remove_file(&r.path);
        recordings::forget_waveform(&state.vault_dir(), r.id);
        let _ = db.delete_recording(r.id);
    }
    db.segments(&meeting_id).map_err(err)
}

/// Segna i segmenti come "da verificare" (`review` true) oppure li libera (false).
/// Ritorna la trascrizione aggiornata.
#[tauri::command]
pub fn review_transcript(state: State<AppState>, meeting_id: String, ids: Vec<i64>, review: bool) -> CmdResult<Vec<TranscriptSegment>> {
    let db = state.db.lock();
    db.set_review(&meeting_id, &ids, review).map_err(err)?;
    db.segments(&meeting_id).map_err(err)
}

// ---------------- registrazioni salvate ----------------

/// Permette al player dell'interfaccia di leggere i file di una cartella di registrazioni.
pub fn allow_recordings_dir(app: &AppHandle, data_dir: &std::path::Path, chosen: Option<&str>) {
    use tauri::Manager;
    for dir in [recordings::default_dir(data_dir), recordings::dir(data_dir, chosen)] {
        if let Err(e) = app.asset_protocol_scope().allow_directory(&dir, false) {
            log::error!("accesso alla cartella delle registrazioni {}: {e}", dir.display());
        }
    }
}

/// Cosa serve alle Impostazioni: dove finiscono le registrazioni e se c'è ffmpeg.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingsInfo {
    dir: String,
    default_dir: String,
    ffmpeg: bool,
}

#[tauri::command]
pub fn recordings_info(state: State<AppState>) -> CmdResult<RecordingsInfo> {
    let settings = state.main.lock().get_settings().map_err(err)?;
    Ok(RecordingsInfo {
        dir: recordings::dir(&state.vault_dir(), state.chosen_recordings(&settings)).to_string_lossy().into(),
        default_dir: recordings::default_dir(&state.vault_dir()).to_string_lossy().into(),
        ffmpeg: recordings::ffmpeg().is_some(),
    })
}

/// Le registrazioni salvate (di un meeting, se indicato). Quelle il cui file non c'è più
/// (cancellato a mano, disco scollegato) restano in elenco: l'interfaccia lo segnala.
#[tauri::command]
pub fn list_recordings(app: AppHandle, state: State<AppState>, meeting_id: Option<String>) -> CmdResult<Vec<Recording>> {
    use tauri::Manager;
    let list = state.db.lock().recordings(meeting_id.as_deref()).map_err(err)?;
    // una registrazione fatta prima di cambiare cartella sta ancora in quella vecchia
    for r in &list {
        if let Some(dir) = std::path::Path::new(&r.path).parent() {
            let _ = app.asset_protocol_scope().allow_directory(dir, false);
        }
    }
    Ok(list)
}

fn find_recording(state: &AppState, id: i64) -> CmdResult<Recording> {
    let all = state.db.lock().recordings(None).map_err(err)?;
    all.into_iter().find(|r| r.id == id).ok_or_else(|| tr("Registrazione non trovata", "Recording not found").into())
}

/// Cancella una registrazione: il file e la sua voce in elenco. Note e trascrizione restano.
#[tauri::command]
pub fn delete_recording(state: State<AppState>, id: i64) -> CmdResult<()> {
    let recording = find_recording(&state, id)?;
    if state.session.lock().as_ref().is_some_and(|s| s.meeting_id == recording.meeting_id) {
        return Err(tr("Ferma la registrazione prima di eliminarla", "Stop the recording before deleting it").into());
    }
    let _ = std::fs::remove_file(&recording.path);
    recordings::forget_waveform(&state.vault_dir(), id);
    state.db.lock().delete_recording(id).map_err(err)
}

/// Unisce le registrazioni di un meeting in una sola, dalla più vecchia (serve ffmpeg).
/// Quella che resta prende il posto della prima; le altre spariscono dall'elenco e dal disco.
#[tauri::command]
pub async fn merge_recordings(state: State<'_, AppState>, meeting_id: String) -> CmdResult<()> {
    if state.session.lock().as_ref().is_some_and(|s| s.meeting_id == meeting_id) {
        return Err(tr("Attendi la fine della registrazione", "Wait for the recording to finish").into());
    }
    let work = state.work();
    let tool = recordings::ffmpeg().ok_or_else(|| {
        tr(
            "Per unire le registrazioni serve ffmpeg, che su questo computer non c'è",
            "Merging recordings needs ffmpeg, which isn't on this computer",
        )
    })?;
    // solo quelle chiuse e con il file ancora al suo posto, in ordine di tempo
    let mut parts: Vec<Recording> = work
        .db()?
        .recordings(Some(&meeting_id))
        .map_err(err)?
        .into_iter()
        .filter(|r| r.duration_ms > 0 && std::path::Path::new(&r.path).is_file())
        .collect();
    parts.sort_by_key(|r| (r.started_at, r.id));
    if parts.len() < 2 {
        return Err(tr("Servono almeno due registrazioni da unire", "At least two recordings are needed to merge").into());
    }
    let first = PathBuf::from(&parts[0].path);
    let inputs: Vec<PathBuf> = parts.iter().map(|r| PathBuf::from(&r.path)).collect();
    let temp = first.with_extension("merge.m4a");
    let duration_ms = {
        let (inputs, temp) = (inputs.clone(), temp.clone());
        tokio::task::spawn_blocking(move || recordings::merge(&tool, &inputs, &temp)).await.map_err(err)?.map_err(err)?
    };
    // i pezzi si tolgono solo adesso che il file unito esiste
    for input in &inputs {
        let _ = std::fs::remove_file(input);
    }
    let output = first.with_extension("m4a");
    std::fs::rename(&temp, &output).map_err(err)?;
    let bytes = std::fs::metadata(&output).map(|m| m.len()).unwrap_or(0);
    let duration_ms = if duration_ms > 0 { duration_ms } else { parts.iter().map(|r| r.duration_ms).sum() };
    let db = work.db()?;
    db.update_recording(parts[0].id, &output.to_string_lossy(), duration_ms, bytes as i64, parts.iter().any(|r| r.trimmed)).map_err(err)?;
    for r in &parts {
        recordings::forget_waveform(&work.dir, r.id);
    }
    for r in &parts[1..] {
        db.delete_recording(r.id).map_err(err)?;
    }
    Ok(())
}

/// La forma d'onda di una registrazione (`recordings::WAVE_BARS` valori da 0 a 255), per il
/// player. Si calcola la prima volta e poi si rilegge dalla cartella dei dati.
#[tauri::command]
pub async fn recording_waveform(state: State<'_, AppState>, id: i64) -> CmdResult<Vec<u8>> {
    let recording = find_recording(&state, id)?;
    if recording.duration_ms == 0 {
        return Ok(Vec::new());
    }
    let cache = recordings::waveform_cache(&state.vault_dir(), id, recording.bytes);
    if let Ok(saved) = std::fs::read(&cache) {
        if saved.len() == recordings::WAVE_BARS {
            return Ok(saved);
        }
    }
    let path = PathBuf::from(&recording.path);
    let bars = tokio::task::spawn_blocking(move || recordings::waveform(&path, recordings::WAVE_BARS)).await.map_err(err)?.map_err(err)?;
    if let Some(dir) = cache.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&cache, &bars);
    Ok(bars)
}

/// Toglie le pause senza audio da una registrazione già salvata (serve ffmpeg).
#[tauri::command]
pub async fn trim_recording(state: State<'_, AppState>, id: i64) -> CmdResult<Vec<Recording>> {
    let work = state.work();
    let recording = find_recording(&state, id)?;
    if state.session.lock().as_ref().is_some_and(|s| s.meeting_id == recording.meeting_id) {
        return Err(tr("Attendi la fine della registrazione", "Wait for the recording to finish").into());
    }
    let path = PathBuf::from(&recording.path);
    let done = tokio::task::spawn_blocking(move || recordings::trim(&path)).await.map_err(err)?.map_err(err)?;
    let db = work.db()?;
    db.update_recording(id, &done.path.to_string_lossy(), done.duration_ms, done.bytes as i64, true).map_err(err)?;
    recordings::forget_waveform(&work.dir, id);
    db.recordings(None).map_err(err)
}

/// Apre la finestra di sistema per scegliere una cartella. `None` se la scelta viene annullata.
pub(crate) async fn pick_folder(app: &AppHandle, title: &str) -> CmdResult<Option<String>> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title(title);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dialog.pick_folder(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.map_err(err)? else {
        return Ok(None);
    };
    Ok(Some(picked.into_path().map_err(err)?.to_string_lossy().into()))
}

/// Fa scegliere la cartella delle registrazioni. `None` se la scelta viene annullata.
#[tauri::command]
pub async fn pick_recordings_dir(app: AppHandle) -> CmdResult<Option<String>> {
    pick_folder(&app, tr("Cartella delle registrazioni", "Recordings folder")).await
}

// ---------------- affinamento online ----------------

fn gladia_key(state: &AppState) -> Option<String> {
    secrets::get_api_key(&state.data_dir, gladia::KEY_ID).ok().flatten()
}

/// C'è dell'audio conservato per questo meeting, in attesa dell'affinamento online?
#[tauri::command]
pub fn kept_audio(state: State<AppState>, meeting_id: String) -> bool {
    keep::exists(&state.vault_dir(), &meeting_id)
}

/// Cancella l'audio conservato senza caricarlo: la trascrizione locale resta com'è.
#[tauri::command]
pub fn discard_audio(state: State<AppState>, meeting_id: String) -> CmdResult<()> {
    if state.session.lock().as_ref().is_some_and(|s| s.meeting_id == meeting_id) {
        return Err(tr("Ferma la registrazione prima di eliminare l'audio", "Stop the recording before deleting the audio").into());
    }
    keep::remove(&state.vault_dir(), &meeting_id);
    Ok(())
}

/// Carica l'audio conservato su Gladia e sostituisce la trascrizione locale con quella online,
/// che distingue i parlanti. Poi cancella l'audio. È l'unico punto in cui l'audio esce dal Mac.
#[tauri::command]
pub async fn refine_transcript(state: State<'_, AppState>, meeting_id: String) -> CmdResult<Vec<TranscriptSegment>> {
    let work = state.work();
    let (language, terms) = {
        if state.session.lock().as_ref().is_some_and(|s| s.meeting_id == meeting_id) {
            return Err(tr("Attendi la fine della trascrizione locale", "Wait for the local transcription to finish").into());
        }
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        let meeting = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        if !settings.online_transcription {
            return Err(tr("L'affinamento online è spento nelle Impostazioni", "Online refinement is off in Settings").into());
        }
        if meeting.privacy != Privacy::Open {
            return Err(tr(
                "La privacy di questa nota tiene l'audio su questo computer",
                "This note's privacy keeps the audio on this computer",
            )
            .into());
        }
        if db.pending_reviews(&meeting_id).map_err(err)? > 0 {
            return Err(
                tr("Ci sono parti da verificare: decidi prima su quelle", "There are parts to review: decide on those first").into()
            );
        }
        (settings.language, settings.vocabulary)
    };
    let key = gladia_key(&state).ok_or(tr("Imposta la chiave di Gladia nelle Impostazioni", "Set the Gladia key in Settings"))?;
    let path = keep::path(&work.dir, &meeting_id)
        .filter(|p| p.is_file())
        .ok_or(tr("Non c'è audio conservato per questa nota", "There is no kept audio for this note"))?;
    let utterances = gladia::transcribe(&state.http, gladia::BASE_URL, &key, &path, &language, &terms).await.map_err(err)?;
    if utterances.is_empty() {
        return Err(tr(
            "Gladia non ha trovato parlato nell'audio: la trascrizione locale resta com'è",
            "Gladia found no speech in the audio: the local transcript is unchanged",
        )
        .into());
    }
    // l'audio parte dal punto del meeting in cui è cominciata la registrazione conservata:
    // dopo una ripresa non è l'inizio, e ciò che viene prima non va toccato
    let origin = keep::origin(&work.dir, &meeting_id);
    let db = work.db()?;
    // i parlanti di questa registrazione non sono quelli delle precedenti: i numeri proseguono
    let taken = db
        .segments(&meeting_id)
        .map_err(err)?
        .iter()
        .filter(|s| s.start_ms < origin)
        .filter_map(|s| {
            s.source.strip_prefix("Parlante ").or_else(|| s.source.strip_prefix("Speaker ")).and_then(|n| n.parse::<u32>().ok())
        })
        .max()
        .unwrap_or(0);
    let rows: Vec<(String, i64, i64, String)> = utterances
        .into_iter()
        .map(|u| {
            let who = match u.speaker {
                Some(n) => trf!("Parlante {}", "Speaker {}", taken + n + 1),
                None => "them".to_string(),
            };
            (who, origin + u.start_ms, origin + u.end_ms, vocabulary::fix(&u.text, &terms))
        })
        .collect();
    db.replace_segments(&meeting_id, origin, &rows).map_err(err)?;
    keep::remove(&work.dir, &meeting_id);
    db.segments(&meeting_id).map_err(err)
}

/// Il nome di un parlante come si salva: spazi ripuliti; "me" resta l'utente. `None` se non valido.
fn speaker_name(name: &str) -> Option<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty() && name != "them" && name != "file" && name.chars().count() <= 60).then_some(name)
}

/// Da adesso sta parlando `name`: al microfono (più persone allo stesso Mac; "me" per l'utente)
/// o nella chiamata ("them" torna agli altri in generale). Senza canale vale il microfono.
#[tauri::command]
pub fn set_speaker(state: State<AppState>, meeting_id: String, name: String, channel: Option<audio::Channel>) -> CmdResult<()> {
    let channel = channel.unwrap_or(audio::Channel::Mic);
    let name = match (channel, name.trim()) {
        (audio::Channel::Call, "them") => "them".to_string(),
        // nella chiamata non ci sei tu: la tua voce arriva dal microfono
        (audio::Channel::Call, "me") => return Err(tr("Nome del parlante non valido", "Invalid speaker name").into()),
        _ => speaker_name(&name).ok_or(tr("Nome del parlante non valido", "Invalid speaker name"))?,
    };
    let session = state.session.lock();
    match session.as_ref().filter(|s| s.meeting_id == meeting_id) {
        Some(s) => {
            s.set_speaker(channel, &name);
            Ok(())
        }
        None => Err(tr("Su questa nota non si sta registrando", "This note is not being recorded").into()),
    }
}

/// Chi è indicato adesso al microfono e nella chiamata.
#[derive(Serialize)]
pub struct CurrentSpeakers {
    pub mic: String,
    pub call: String,
}

/// Chi sta parlando secondo l'ultima indicazione, per ritrovarlo riaprendo la nota a metà
/// registrazione. `None` se su questa nota non si sta registrando.
#[tauri::command]
pub fn current_speakers(state: State<AppState>, meeting_id: String) -> Option<CurrentSpeakers> {
    let session = state.session.lock();
    session.as_ref().filter(|s| s.meeting_id == meeting_id && !s.importing).map(|s| {
        let (mic, call) = s.current_speakers();
        CurrentSpeakers { mic, call }
    })
}

/// Attribuisce parti già trascritte a un parlante ("me" per l'utente). Ritorna la trascrizione aggiornata.
#[tauri::command]
pub fn assign_speaker(state: State<AppState>, meeting_id: String, ids: Vec<i64>, name: String) -> CmdResult<Vec<TranscriptSegment>> {
    let name = speaker_name(&name).ok_or(tr("Nome del parlante non valido", "Invalid speaker name"))?;
    let db = state.db.lock();
    db.set_source(&meeting_id, &ids, &name).map_err(err)?;
    db.segments(&meeting_id).map_err(err)
}

/// Corregge in tutta la trascrizione di una nota una parola trascritta male. Con `remember` la
/// forma giusta entra nel vocabolario, così le prossime trascrizioni la scrivono già così.
/// Ritorna la trascrizione aggiornata.
#[tauri::command]
pub fn correct_transcript(
    state: State<AppState>,
    meeting_id: String,
    wrong: String,
    right: String,
    remember: bool,
) -> CmdResult<Vec<TranscriptSegment>> {
    let right = right.split_whitespace().collect::<Vec<_>>().join(" ");
    if right.is_empty() || right.chars().count() > vocabulary::MAX_CHARS {
        return Err(trf!(
            "Scrivi la parola giusta (al massimo {} caratteri)",
            "Write the right word ({} characters at most)",
            vocabulary::MAX_CHARS
        ));
    }
    if remember {
        let main = state.main.lock();
        let mut settings = main.get_settings().map_err(err)?;
        settings.vocabulary = vocabulary::add(&settings.vocabulary, &right).ok_or_else(|| {
            trf!(
                "Il vocabolario è pieno ({} parole): togline qualcuna nelle Impostazioni",
                "The vocabulary is full ({} words): remove some in Settings",
                vocabulary::MAX_TERMS
            )
        })?;
        main.save_settings(&settings).map_err(err)?;
    }
    let db = state.db.lock();
    db.correct_words(&meeting_id, &wrong, &right).map_err(err)?;
    db.segments(&meeting_id).map_err(err)
}

/// Dà un nome a un parlante riconosciuto dall'affinamento online (es. "Parlante 1" → "Marco").
#[tauri::command]
pub fn rename_speaker(state: State<AppState>, meeting_id: String, from: String, to: String) -> CmdResult<Vec<TranscriptSegment>> {
    let to = to.split_whitespace().collect::<Vec<_>>().join(" ");
    const RESERVED: [&str; 3] = ["me", "them", "file"];
    if to.is_empty() || RESERVED.contains(&to.as_str()) || RESERVED.contains(&from.as_str()) {
        return Err(tr("Nome del parlante non valido", "Invalid speaker name").into());
    }
    let db = state.db.lock();
    db.rename_source(&meeting_id, &from, &to).map_err(err)?;
    db.segments(&meeting_id).map_err(err)
}

// ---------------- allegati ----------------

/// Salva tra gli allegati un file incollato o trascinato nella nota (contenuto in base64).
#[tauri::command]
pub fn save_attachment(state: State<AppState>, name: String, data: String) -> CmdResult<attachments::Attachment> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|_| tr("Contenuto del file non valido", "Invalid file content"))?;
    attachments::store(&state.vault_dir(), &name, &bytes).map_err(err)
}

/// Fa scegliere un file e lo copia tra gli allegati. Ritorna None se la scelta viene annullata.
#[tauri::command]
pub async fn pick_attachment(app: AppHandle, state: State<'_, AppState>, images_only: bool) -> CmdResult<Option<attachments::Attachment>> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;

    let mut dialog = app.dialog().file();
    if images_only {
        dialog = dialog
            .set_title(tr("Scegli un'immagine", "Choose an image"))
            .add_filter(tr("Immagini", "Images"), &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"]);
    } else {
        dialog = dialog.set_title(tr("Scegli un file", "Choose a file"));
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dialog.pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.map_err(err)? else {
        return Ok(None);
    };
    let source = picked.into_path().map_err(err)?;
    let data_dir = state.vault_dir();
    tokio::task::spawn_blocking(move || attachments::import(&data_dir, &source)).await.map_err(err)?.map(Some).map_err(err)
}

/// Cattura lo schermo e lo copia tra gli allegati: tutto e subito, oppure (`area`) la parte che
/// si sceglie trascinando. `display` è lo schermo scelto a mano (vedi `list_displays`); senza, o
/// se non è collegato, si prende il più probabile. Ritorna None se la scelta viene annullata. Parte solo da un comando
/// dato nella nota, mai da sola.
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn capture_screenshot(
    app: AppHandle,
    state: State<'_, AppState>,
    area: bool,
    display: Option<String>,
) -> CmdResult<Option<attachments::Attachment>> {
    use crate::screen;
    use tauri::Manager;

    let data_dir = state.vault_dir();
    let access_before = attachments::screen_access();
    // senza permesso l'immagine mostrerebbe solo la scrivania: macOS lo chiede qui
    if !area && !access_before && !objc2_core_graphics::CGRequestScreenCaptureAccess() {
        log::info!("schermata: manca l'accesso allo schermo");
        return Err(tr(
            "Granello non può vedere lo schermo. Consentilo in Impostazioni di Sistema → Privacy e sicurezza → Registrazione schermo e audio di sistema, poi riapri Granello.",
            "Granello cannot see the screen. Allow it in System Settings → Privacy & Security → Screen & System Audio Recording, then reopen Granello.",
        )
        .into());
    }
    let display = screen::target_display(display.as_deref());
    // per scegliere un'area Granello si fa da parte: davanti torna l'app che c'era prima (la
    // call, le slide). Lo schermo intero invece lo lascia dov'è, se questo macOS lo permette
    let hide = area || !screen::available();
    if hide {
        let _ = app.hide();
    }
    let taken = tokio::task::spawn_blocking(move || {
        if area {
            return attachments::capture_area(&data_dir);
        }
        if hide {
            // il tempo che la finestra sparisca davvero
            std::thread::sleep(Duration::from_millis(250));
        }
        attachments::capture_screen(&data_dir, display)
    })
    .await;
    if hide {
        let _ = app.show();
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_focus();
        }
    }
    let taken = taken.map_err(err)?.map_err(err)?;
    // solo lo stato del permesso e l'esito: mai il contenuto o il nome del file
    log::info!(
        "schermata: {}, accesso allo schermo prima {access_before}, dopo {}, {}",
        if area { "area" } else { "schermo intero" },
        attachments::screen_access(),
        if taken.is_some() { "salvata" } else { "annullata" }
    );
    Ok(taken)
}

/// Gli schermi collegati, per scegliere quale catturare. Non è `async` apposta: così gira sul
/// thread principale, l'unico da cui macOS dice i nomi.
#[cfg(target_os = "macos")]
#[tauri::command]
pub fn list_displays() -> Vec<crate::screen::Display> {
    crate::screen::list()
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn list_displays() -> Vec<String> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub async fn capture_screenshot() -> CmdResult<Option<attachments::Attachment>> {
    Err(tr(
        "La cattura dello schermo c'è solo su macOS: incolla una schermata nella nota.",
        "Screen capture is available only on macOS: paste a screenshot into the note.",
    )
    .into())
}

/// Elimina un allegato che una modifica ha sostituito (un'immagine ritagliata o coperta), anche
/// dalla cartella di sync. Ritorna false, e non elimina nulla, se qualcosa lo cita ancora.
#[tauri::command]
pub fn discard_attachment(state: State<AppState>, path: String) -> CmdResult<bool> {
    let vault = state.vault.read().id.clone();
    let synced = crate::vaults::sync_dir(&state.main.lock(), &vault);
    let templates = state.main.lock().list_templates().map_err(err)?;
    if state.db.lock().attachment_in_use(&path).map_err(err)? || templates.iter().any(|t| t.instructions.contains(&path)) {
        return Ok(false);
    }
    attachments::remove(&state.vault_dir(), &path);
    if let Some(dir) = synced {
        crate::sync::remove_file(&dir, &path);
    }
    Ok(true)
}

/// Un'immagine allegata come data URL, da mostrare nell'editor.
#[tauri::command]
pub async fn read_attachment(state: State<'_, AppState>, path: String) -> CmdResult<String> {
    let data_dir = state.vault_dir();
    tokio::task::spawn_blocking(move || attachments::image_data_url(&data_dir, &path)).await.map_err(err)?.map_err(err)
}

/// Apre un allegato con l'app predefinita per quel tipo di file.
#[tauri::command]
pub fn open_attachment(app: AppHandle, state: State<AppState>, path: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let file = attachments::resolve(&state.vault_dir(), &path).map_err(err)?;
    app.opener().open_path(file.to_string_lossy(), None::<&str>).map_err(err)
}

/// Il titolo della pagina a quell'indirizzo, per l'anteprima di un link. None se la pagina
/// non risponde o non ha un titolo: l'anteprima mostra comunque il sito.
#[tauri::command]
pub async fn link_title(state: State<'_, AppState>, url: String) -> CmdResult<Option<String>> {
    const MAX_HTML: usize = 256 * 1024;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(tr("L'indirizzo deve iniziare con http:// o https://", "The address must start with http:// or https://").into());
    }
    let request = state
        .http
        .get(&url)
        .header("accept", "text/html")
        .header("user-agent", "Mozilla/5.0 (Macintosh) Granello")
        .timeout(Duration::from_secs(8));
    let Ok(resp) = request.send().await else {
        return Ok(None);
    };
    if !resp.status().is_success() {
        return Ok(None);
    }
    // il titolo sta all'inizio della pagina: non serve scaricarla tutta
    let mut html = Vec::new();
    let mut body = resp.bytes_stream();
    while let Some(Ok(chunk)) = body.next().await {
        html.extend_from_slice(&chunk);
        if html.len() >= MAX_HTML {
            break;
        }
    }
    Ok(attachments::page_title(&String::from_utf8_lossy(&html)))
}

// ---------------- registrazione ----------------

#[tauri::command]
pub fn list_audio_devices() -> Vec<String> {
    audio::list_input_devices()
}

#[tauri::command]
pub fn start_recording(app: AppHandle, state: State<AppState>, meeting_id: String) -> CmdResult<()> {
    start_session(&app, &state, meeting_id, None)
}

/// Avvia una sessione di trascrizione sul meeting: dal vivo, oppure da `file` se indicato.
pub(crate) fn start_session(app: &AppHandle, state: &AppState, meeting_id: String, file: Option<PathBuf>) -> CmdResult<()> {
    let mut session = state.session.lock();
    if let Some(s) = session.as_ref() {
        if s.meeting_id == meeting_id && !s.importing && file.is_none() {
            return Ok(());
        }
        return Err(session_busy(s).into());
    }
    let (settings, meeting, base_ms) = {
        let db = state.db.lock();
        let settings = state.main.lock().get_settings().map_err(err)?;
        let meeting = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        let base_ms = db.transcript_end_ms(&meeting_id).map_err(err)?;
        (settings, meeting, base_ms)
    };
    // Il prompt iniziale aiuta whisper con nomi e termini del meeting (vedi `vocabulary`).
    let mut names: Vec<&str> = Vec::new();
    if !settings.user_name.is_empty() {
        names.push(&settings.user_name);
    }
    names.extend(meeting.attendees.iter().map(String::as_str).filter(|a| !same_name(a, &settings.user_name)));
    let prompt = vocabulary::whisper_prompt(&names, &settings.vocabulary, &meeting.title);

    let cfg = SessionConfig {
        meeting_id: meeting_id.clone(),
        mic_device: settings.mic_device.clone(),
        system_device: settings.system_device.clone(),
        language: settings.language.clone(),
        model_path: transcribe::model_path(&state.models_dir, &settings.whisper_model),
        prompt,
        vocabulary: settings.vocabulary.clone(),
        base_ms,
        // l'audio si conserva solo per l'affinamento online: opzione attiva, chiave presente,
        // meeting senza vincoli di privacy
        speakers: Default::default(),
        save_recording: settings
            .save_recordings
            .then(|| -> Option<audio::SaveRecording> {
                let started_at = chrono::Utc::now().timestamp_millis();
                let dir = recordings::dir(&state.vault_dir(), state.chosen_recordings(&settings));
                let path = dir.join(recordings::file_name(started_at, &meeting_id));
                // se la cartella non si può usare (disco scollegato) si registra lo stesso, senza salvare
                std::fs::create_dir_all(&dir).map_err(|e| log::error!("cartella delle registrazioni {}: {e}", dir.display())).ok()?;
                let id = state.db.lock().add_recording(&meeting_id, &path.to_string_lossy(), started_at).ok()?;
                Some(audio::SaveRecording { id, path, trim: settings.trim_silence })
            })
            .flatten(),
        keep_audio: (file.is_none() && settings.online_transcription && meeting.privacy == Privacy::Open && gladia_key(state).is_some())
            .then(|| keep::begin(&state.vault_dir(), &meeting_id, base_ms))
            .flatten(),
    };
    let (db, cache) = (state.db.clone(), state.transcribers.clone());
    let s = match &file {
        Some(path) => Session::start_import(app.clone(), db, cache, cfg, path),
        None => Session::start(app.clone(), db, cache, cfg),
    }
    .map_err(err)?;
    state.db.lock().mark_started(&meeting_id).map_err(err)?;
    *session = Some(s);
    // una registrazione dal vivo partita a mano prende il posto di quella programmata
    if file.is_none() && state.db.lock().unschedule_recording(&meeting_id).unwrap_or(false) {
        crate::schedule::changed(app);
    }
    let _ = app.emit("recording-started", meeting_id);
    Ok(())
}

fn session_busy(s: &Session) -> &'static str {
    if s.importing {
        tr("È già in corso la trascrizione di un file audio", "An audio file is already being transcribed")
    } else {
        tr("È già in corso una registrazione su un'altra nota", "Another note is already being recorded")
    }
}

/// Fa scegliere un file audio (o un video) e lo trascrive nel meeting, in coda alla
/// trascrizione esistente. Ritorna false se la scelta del file viene annullata.
/// Il percorso non passa dall'interfaccia: il file lo sceglie l'utente nella finestra di sistema.
#[tauri::command]
pub async fn import_audio(app: AppHandle, state: State<'_, AppState>, meeting_id: String) -> CmdResult<bool> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;

    if let Some(s) = state.session.lock().as_ref() {
        return Err(session_busy(s).into());
    }
    let mut dialog = app
        .dialog()
        .file()
        .set_title(tr("Scegli un file audio", "Choose an audio file"))
        .add_filter(tr("Audio e video", "Audio and video"), crate::decode::EXTENSIONS);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dialog.pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.map_err(err)? else {
        return Ok(false);
    };
    let path = picked.into_path().map_err(err)?;
    log::info!("trascrizione da file per {meeting_id}");
    // caricare il modello e aprire il file può richiedere qualche secondo
    tokio::task::spawn_blocking(move || {
        let state = app.state::<AppState>();
        start_session(&app, &state, meeting_id, Some(path))
    })
    .await
    .map_err(err)??;
    Ok(true)
}

/// Sceglie il dispositivo da cui arriva l'audio degli altri partecipanti (`None` = solo
/// microfono). Vale da subito anche per la registrazione in corso.
#[tauri::command]
pub fn set_system_device(state: State<AppState>, device: Option<String>) -> CmdResult<()> {
    let device = device.filter(|d| !d.is_empty());
    {
        let mut settings = state.main.lock().get_settings().map_err(err)?;
        settings.system_device = device.clone();
        state.main.lock().save_settings(&settings).map_err(err)?;
    }
    if let Some(s) = state.session.lock().as_ref() {
        s.set_system_device(device);
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_recording(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let s = state.session.lock().take();
    if let Some(s) = s {
        let id = s.meeting_id.clone();
        tokio::task::spawn_blocking(move || s.stop()).await.map_err(err)?;
        let _ = app.emit("recording-stopped", id);
    }
    Ok(())
}

#[tauri::command]
pub fn recording_status(state: State<AppState>) -> RecordingStatus {
    let s = state.session.lock();
    RecordingStatus {
        meeting_id: s.as_ref().map(|s| s.meeting_id.clone()),
        recording: s.is_some(),
        importing: s.as_ref().is_some_and(|s| s.importing),
        pending_chunks: s.as_ref().map(|s| s.pending.load(Ordering::SeqCst)).unwrap_or(0),
    }
}

/// A che punto del meeting è la registrazione dal vivo, per segnare un momento nelle note.
/// `None` se su quel meeting non si sta registrando.
#[tauri::command]
pub fn recording_position(state: State<AppState>, meeting_id: String) -> Option<i64> {
    let s = state.session.lock();
    s.as_ref().filter(|s| s.meeting_id == meeting_id).and_then(|s| s.position_ms())
}

/// Comincia ad ascoltare il microfono per dettare una richiesta o, con `long`, nella nota. Una
/// dettatura già in corso viene scartata.
#[tauri::command]
pub fn dictation_start(state: State<AppState>, long: Option<bool>) -> CmdResult<()> {
    let settings = state.main.lock().get_settings().map_err(err)?;
    if !transcribe::model_path(&state.models_dir, &settings.whisper_model).exists() {
        return Err(tr(
            "Per dettare serve il modello di trascrizione: scaricalo dalle Impostazioni",
            "Dictation needs the transcription model: download it in Settings",
        )
        .into());
    }
    let mut slot = state.dictation.lock();
    if let Some(old) = slot.take() {
        std::thread::spawn(move || drop(old.stop()));
    }
    *slot = Some(audio::Dictation::start(settings.mic_device, long.unwrap_or(false)).map_err(err)?);
    Ok(())
}

/// Trascrive in locale l'audio di una dettatura, con il vocabolario.
fn dictation_text(state: &AppState, samples: Vec<f32>) -> CmdResult<impl FnOnce() -> CmdResult<String> + Send + 'static> {
    let (settings, cache) = (state.main.lock().get_settings().map_err(err)?, state.transcribers.clone());
    let model = transcribe::model_path(&state.models_dir, &settings.whisper_model);
    Ok(move || {
        // meno di tre decimi di secondo: un clic per sbaglio
        if samples.len() < transcribe::SAMPLE_RATE as usize * 3 / 10 {
            return Ok(String::new());
        }
        let prompt = vocabulary::whisper_prompt(&[], &settings.vocabulary, "");
        let segments = cache.get(&model).and_then(|t| t.transcribe(&samples, &settings.language, &prompt)).map_err(err)?;
        let text = segments.iter().map(|s| s.text.trim()).filter(|t| !transcribe::is_hallucination(t)).collect::<Vec<_>>().join(" ");
        Ok(vocabulary::fix(&text, &settings.vocabulary))
    })
}

/// Mentre si detta: il testo delle frasi finite da quando lo si è chiesto l'ultima volta (vuoto
/// se non ce ne sono). La registrazione continua.
#[tauri::command]
pub async fn dictation_take(state: State<'_, AppState>) -> CmdResult<String> {
    // il lucchetto si lascia subito: togliere l'audio è un attimo, trascriverlo no
    let samples = match state.dictation.lock().as_ref() {
        Some(d) => d.take_phrase(),
        None => return Ok(String::new()),
    };
    if samples.is_empty() {
        return Ok(String::new());
    }
    let job = dictation_text(&state, samples)?;
    tokio::task::spawn_blocking(job).await.map_err(err)?
}

/// Ferma la dettatura e ritorna il testo detto (quello non ancora preso con `dictation_take`),
/// trascritto in locale. Con `discard` l'audio viene buttato e torna una stringa vuota.
#[tauri::command]
pub async fn dictation_stop(state: State<'_, AppState>, discard: Option<bool>) -> CmdResult<String> {
    let Some(dictation) = state.dictation.lock().take() else {
        return Ok(String::new());
    };
    if discard.unwrap_or(false) {
        tokio::task::spawn_blocking(move || drop(dictation.stop())).await.map_err(err)?;
        return Ok(String::new());
    }
    let samples = tokio::task::spawn_blocking(move || dictation.stop()).await.map_err(err)?;
    let job = dictation_text(&state, samples)?;
    tokio::task::spawn_blocking(job).await.map_err(err)?
}

// ---------------- AI ----------------

/// Un modello pronto all'uso: provider, indirizzo, chiave e nome del modello.
pub(crate) struct ResolvedModel {
    pub(crate) provider: Provider,
    api_key: Option<String>,
    model: String,
}

/// Un provider è locale se il suo server gira su questo computer: solo così il testo non esce.
fn provider_is_local(provider: &Provider) -> bool {
    if provider.kind != ProviderKind::Openai {
        return false;
    }
    let Ok(url) = reqwest::Url::parse(provider.base_url.trim()) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Perché un meeting può essere elaborato solo da un modello locale, se è così:
/// è in modalità blindata, oppure ha parti della trascrizione ancora da verificare.
pub(crate) fn local_only(db: &Db, meeting: &Meeting) -> CmdResult<Option<String>> {
    if meeting.privacy == Privacy::Hardened {
        return Ok(Some(tr("Questa nota è in modalità blindata", "This note is in hardened mode").into()));
    }
    let pending = db.pending_reviews(&meeting.id).map_err(err)?;
    Ok((pending > 0).then(|| {
        trf!("Questa nota ha {pending} parti della trascrizione da verificare", "This note has {pending} transcript parts to review")
    }))
}

/// Il modello da usare per un meeting. Se il meeting chiede un modello locale (`reason`) e
/// quello scelto non lo è, si ripiega sull'altro modello configurato se è locale; altrimenti
/// la funzione non è disponibile e l'errore dice perché.
pub(crate) fn resolve_model_for(
    state: &AppState,
    settings: &Settings,
    which: &ModelRef,
    reason: Option<String>,
) -> CmdResult<ResolvedModel> {
    let Some(reason) = reason else {
        return resolve_model(state, settings, which);
    };
    let local = [which, &settings.notes_model, &settings.chat_model]
        .into_iter()
        .find(|m| settings.providers.iter().any(|p| p.id == m.provider_id && provider_is_local(p)));
    match local {
        Some(model) => resolve_model(state, settings, model),
        None => Err(trf!(
            "{reason}: può elaborarlo solo un modello che gira su questo computer, e non ce n'è uno configurato.",
            "{reason}: only a model running on this computer may process it, and none is configured."
        )),
    }
}

fn resolve_model(state: &AppState, settings: &Settings, which: &ModelRef) -> CmdResult<ResolvedModel> {
    let provider = settings.providers.iter().find(|p| p.id == which.provider_id).cloned().ok_or(tr(
        "Il provider AI scelto non esiste più: controlla le Impostazioni",
        "The selected AI provider no longer exists: check Settings",
    ))?;
    let api_key = secrets::get_api_key(&state.data_dir, &provider.id).map_err(err)?;
    if provider.kind == ProviderKind::Anthropic && api_key.is_none() {
        return Err(trf!("Configura la API key di {} nelle Impostazioni", "Set the {} API key in Settings", provider.name));
    }
    Ok(ResolvedModel { provider, api_key, model: which.model.clone() })
}

impl ResolvedModel {
    fn request<'a>(&'a self, system: &'a str, messages: &'a [llm::Msg], max_tokens: u32, cache: bool) -> llm::Request<'a> {
        llm::Request {
            kind: self.provider.kind,
            provider_name: &self.provider.name,
            base_url: &self.provider.base_url,
            api_key: self.api_key.as_deref(),
            model: &self.model,
            system,
            messages,
            max_tokens,
            cache_system: cache,
        }
    }

    /// I server locali troncano in silenzio i prompt più lunghi del contesto: se l'utente
    /// ha indicato la finestra del modello, meglio un errore chiaro di note inventate a metà.
    fn check_context(&self, system: &str, messages: &[llm::Msg]) -> CmdResult<()> {
        let Some(limit) = self.provider.context_tokens else {
            return Ok(());
        };
        let chars: usize = system.chars().count() + messages.iter().map(|m| m.content.chars().count()).sum::<usize>();
        let estimated = estimate_tokens(chars);
        if estimated > limit as usize {
            return Err(trf!(
                "Il testo da inviare (circa {estimated} token) supera il contesto di {} ({limit} token). \
Aumenta il contesto del modello o scegline uno più capiente.",
                "The text to send (about {estimated} tokens) exceeds the context of {} ({limit} tokens). \
Increase the model's context or pick a model with a larger one.",
                self.provider.name
            ));
        }
        Ok(())
    }
}

/// Stima prudente: l'italiano sta intorno a 3 caratteri per token.
fn estimate_tokens(chars: usize) -> usize {
    chars.div_ceil(3)
}

#[tauri::command]
pub async fn enhance_notes(app: AppHandle, state: State<'_, AppState>, meeting_id: String, stream_id: String) -> CmdResult<String> {
    // registrata subito: «Interrompi» premuto mentre si prepara la richiesta vale anche lui
    let guard = StreamGuard::new(&state, &stream_id);
    let work = state.work();
    let (model, system, user) = {
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        let meeting = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        // i gruppi per nome e dimensione, mai i loro membri
        let meeting = db.with_groups(meeting).map_err(err)?;
        let segments = db.segments(&meeting_id).map_err(err)?;
        if meeting.notes_md.trim().is_empty() && segments.is_empty() {
            return Err(tr(
                "Non c'è niente da arricchire: scrivi qualcosa o avvia la registrazione",
                "There is nothing to enhance: write something or start recording",
            )
            .into());
        }
        let template = meeting
            .template_id
            .as_deref()
            .and_then(|t| state.main.lock().get_template(t).ok().flatten())
            .or_else(|| state.main.lock().get_template("generale").ok().flatten());
        let system = prompts::enhance_system(&settings.language);
        let user = prompts::enhance_user(&meeting, template.as_ref(), &segments, &settings.user_name, &settings.vocabulary);
        (resolve_model_for(&state, &settings, &settings.notes_model, local_only(&db, &meeting)?)?, system, user)
    };
    let messages = [llm::Msg::user(user)];
    model.check_context(&system, &messages)?;
    let done = llm::stream_message(&state.llm_http, &model.request(&system, &messages, ENHANCE_MAX_TOKENS, false), &guard.cancel, |d| {
        let _ = app.emit("llm-delta", DeltaEvent { stream_id: &stream_id, delta: d });
    })
    .await
    .map_err(err)?;
    drop(guard);
    let mut text = strip_code_fence(&done.text);
    if text.trim().is_empty() {
        // non sovrascrivere note esistenti con una risposta vuota
        return Err(tr("Claude non ha prodotto note. Riprova.", "The model produced no notes. Try again.").into());
    }
    if done.truncated {
        text.push_str(tr(
            "\n\n*[Note troncate: la risposta ha raggiunto il limite di lunghezza. Rigenera per riprovare.]*",
            "\n\n*[Notes truncated: the answer hit the length limit. Regenerate to try again.]*",
        ));
    }
    work.db()?.update_meeting(&meeting_id, None, None, Some(&text), None).map_err(err)?;
    Ok(text)
}

/// Un momento segnato nelle note, con ciò che si stava dicendo.
#[derive(serde::Serialize)]
pub struct MomentFill {
    ms: i64,
    text: String,
}

const MAX_MOMENTS: usize = 40;

/// Per ogni momento segnato (`moments`, in ms dall'inizio del meeting) chiede al modello cosa
/// si stava dicendo lì. Ritorna solo i momenti per cui la trascrizione dice qualcosa.
/// Le note le aggiorna l'interfaccia: l'utente potrebbe averle cambiate nel frattempo.
#[tauri::command]
pub async fn fill_moments(state: State<'_, AppState>, meeting_id: String, moments: Vec<i64>) -> CmdResult<Vec<MomentFill>> {
    let work = state.work();
    let (model, system, user, asked) = {
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        let meeting = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        // i gruppi per nome e dimensione, mai i loro membri
        let meeting = db.with_groups(meeting).map_err(err)?;
        let segments = db.segments(&meeting_id).map_err(err)?;
        let mut asked: Vec<(i64, String)> = Vec::new();
        for ms in moments {
            if asked.len() >= MAX_MOMENTS || asked.iter().any(|(m, _)| *m == ms) {
                continue;
            }
            let excerpt = prompts::moment_excerpt(&segments, ms, &settings.user_name);
            if !excerpt.is_empty() {
                asked.push((ms, excerpt));
            }
        }
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let system = prompts::moments_system(&settings.language);
        let user = prompts::moments_user(&meeting, &asked, &settings.vocabulary);
        (resolve_model_for(&state, &settings, &settings.notes_model, local_only(&db, &meeting)?)?, system, user, asked)
    };
    let messages = [llm::Msg::user(user)];
    model.check_context(&system, &messages)?;
    let cancel = AtomicBool::new(false);
    let done = llm::stream_message(&state.llm_http, &model.request(&system, &messages, MOMENTS_MAX_TOKENS, false), &cancel, |_| {})
        .await
        .map_err(err)?;
    // i momenti sono di un meeting del vault in cui è partita la richiesta
    work.check()?;
    let texts = prompts::parse_moments(&done.text, asked.len());
    Ok(asked.into_iter().zip(texts).filter_map(|((ms, _), text)| text.map(|text| MomentFill { ms, text })).collect())
}

/// Una richiesta dell'editor all'AI: una domanda sul meeting, un blocco da creare o modificare,
/// un testo da riscrivere, uno schizzo da trasformare in diagramma.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistRequest {
    /// Il meeting da cui parte: le sue note e la trascrizione fanno da contesto.
    meeting_id: Option<String>,
    kind: prompts::AssistKind,
    instruction: String,
    /// Il blocco o il testo su cui lavorare.
    current: Option<String>,
    /// Descrizione del formato Markdown del blocco (solo per `block`).
    format: Option<String>,
    /// Immagine PNG in base64 (solo per `sketch`).
    image: Option<String>,
}

/// Oltre questa dimensione l'immagine non è uno schizzo della lavagna.
const MAX_IMAGE_BASE64: usize = 6 * 1024 * 1024;

#[tauri::command]
pub async fn ai_assist(state: State<'_, AppState>, request: AssistRequest) -> CmdResult<String> {
    use prompts::AssistKind;
    let AssistRequest { meeting_id, kind, instruction, current, format, image } = request;
    if !matches!(kind, AssistKind::Sketch | AssistKind::Title) && instruction.trim().is_empty() {
        return Err(tr("Scrivi cosa chiedere all'AI", "Write what to ask the AI").into());
    }
    let image = match (kind, image) {
        (AssistKind::Sketch, Some(png)) if !png.is_empty() && png.len() <= MAX_IMAGE_BASE64 => Some(png),
        (AssistKind::Sketch, _) => return Err(tr("Lo schizzo è vuoto o troppo grande", "The sketch is empty or too large").into()),
        _ => None,
    };
    let work = state.work();
    let (model, system, user) = {
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        // lo schizzo si legge da solo, senza note né trascrizione; ma anche lui è contenuto
        // del meeting, quindi il vincolo del modello locale vale per ogni richiesta
        let mut reason = None;
        let context = match meeting_id.as_deref() {
            Some(id) => {
                let meeting = db.get_meeting(id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
                // i gruppi per nome e dimensione, mai i loro membri
                let meeting = db.with_groups(meeting).map_err(err)?;
                reason = local_only(&db, &meeting)?;
                if kind == AssistKind::Sketch {
                    None
                } else {
                    let segments = db.segments(id).map_err(err)?;
                    Some(prompts::enhance_user(&meeting, None, &segments, &settings.user_name, &settings.vocabulary))
                }
            }
            None => None,
        };
        let system = prompts::assist_system(kind, &settings.language, format.as_deref());
        let user = prompts::assist_user(kind, context.as_deref(), instruction.trim(), current.as_deref());
        (resolve_model_for(&state, &settings, &settings.notes_model, reason)?, system, user)
    };
    let message = llm::Msg::user(user);
    let messages = [match image {
        Some(png) => message.with_image(png),
        None => message,
    }];
    model.check_context(&system, &messages)?;
    let cancel = AtomicBool::new(false);
    let done = llm::stream_message(&state.llm_http, &model.request(&system, &messages, ASSIST_MAX_TOKENS, false), &cancel, |_| {})
        .await
        .map_err(err)?;
    // la risposta va nella nota di un meeting del vault in cui è partita la richiesta
    work.check()?;
    // il formato di un blocco può essere proprio un recinto di codice: lo legge l'editor
    let text = match kind {
        AssistKind::Block => done.text.trim().to_string(),
        // un titolo è una riga sola, senza virgolette né segni di Markdown attorno
        AssistKind::Title => prompts::strip_fence(&done.text)
            .lines()
            .map(|l| l.trim().trim_matches(|c: char| matches!(c, '"' | '«' | '»' | '“' | '”' | '#' | '*' | '`' | ' ')))
            .find(|l| !l.is_empty())
            .unwrap_or_default()
            .trim_end_matches('.')
            .chars()
            .take(120)
            .collect(),
        _ => prompts::strip_fence(&done.text),
    };
    if text.is_empty() {
        return Err(tr("L'AI non ha risposto. Riprova.", "The AI gave no answer. Try again.").into());
    }
    Ok(text)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteRequest {
    meeting_id: String,
    instruction: String,
    /// Le note come sono ora nell'editor: quelle salvate possono essere indietro di un istante.
    notes: String,
    /// Il testo selezionato nelle note, se la richiesta è su quello.
    selection: Option<String>,
    /// La trascrizione (e con lei le note AI) va al modello solo se l'utente la lascia attiva.
    transcript: bool,
}

#[derive(serde::Serialize)]
pub struct WriteResult {
    action: prompts::WriteAction,
    text: String,
}

/// I messaggi precedenti che il modello rivede: bastano gli ultimi, il resto è già nelle note.
const WRITE_HISTORY: usize = 12;
/// Una richiesta vecchia lunga (di solito testo incollato) si rivede solo in parte.
const WRITE_HISTORY_CHARS: usize = 600;
/// Una risposta vecchia in chat si rivede quasi tutta: le domande dopo spesso la riprendono.
const WRITE_REPLY_CHARS: usize = 4000;

/// L'assistente AI di una nota: trasforma testo incollato in appunti ordinati, crea tabelle e
/// liste, sistema le note o la selezione, risponde alle domande sul meeting. La conversazione si
/// salva come la chat della nota (scope = id del meeting); il testo per le note lo mette nelle
/// note l'interfaccia, dove si annulla con ⌘Z come ogni altra modifica.
#[tauri::command]
pub async fn write_notes(app: AppHandle, state: State<'_, AppState>, request: WriteRequest, stream_id: String) -> CmdResult<WriteResult> {
    let guard = StreamGuard::new(&state, &stream_id);
    let WriteRequest { meeting_id, instruction, notes, selection, transcript } = request;
    let instruction = instruction.trim().to_string();
    if instruction.is_empty() {
        return Err(tr("Scrivi cosa ti serve, o incolla il testo da sistemare", "Write what you need, or paste the text to tidy up").into());
    }
    let work = state.work();
    let (model, system, history, user_msg_id, private) = {
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        let meeting = db.get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?;
        // i gruppi per nome e dimensione, mai i loro membri
        let meeting = db.with_groups(meeting).map_err(err)?;
        // anche senza trascrizione le note sono contenuto del meeting: vale il vincolo del modello locale
        let model = resolve_model_for(&state, &settings, &settings.chat_model, local_only(&db, &meeting)?)?;
        let transcript =
            if transcript { Some(prompts::transcript_text(&db.segments(&meeting_id).map_err(err)?, &settings.user_name)) } else { None };
        let system = prompts::write_system(&meeting, &settings.vocabulary, transcript.as_deref());
        let history = db.chat_history(&meeting_id).map_err(err)?;
        // la conversazione resta sul Mac se ha letto (ora o prima) una nota blindata
        let private = db.chat_is_private(&meeting_id).map_err(err)?;
        let user_msg = db.add_chat_message_as(&meeting_id, "user", &instruction, private).map_err(err)?;
        (model, system, history, user_msg.id, private)
    };
    let skip = history.len().saturating_sub(WRITE_HISTORY);
    let mut messages: Vec<llm::Msg> = history
        .into_iter()
        .skip(skip)
        .map(|m| {
            if m.role == "user" {
                llm::Msg::user(truncate_chars(m.content.trim(), WRITE_HISTORY_CHARS))
            } else {
                let (action, text) = prompts::write_parse_stored(&m.content);
                llm::Msg::assistant(prompts::write_history_reply(action, &truncate_chars(text, WRITE_REPLY_CHARS)))
            }
        })
        .collect();
    // la conversazione deve iniziare con un messaggio "user"
    while messages.first().is_some_and(|m| m.role != "user") {
        messages.remove(0);
    }
    messages.push(llm::Msg::user(prompts::write_user(&notes, selection.as_deref(), &instruction)));
    let forget = |e: String| -> String {
        // la richiesta senza risposta non resta nella conversazione: l'interfaccia la rimette nel campo
        if let Ok(db) = work.db() {
            let _ = db.delete_chat_message(user_msg_id);
        }
        e
    };
    model.check_context(&system, &messages).map_err(forget)?;
    let done = llm::stream_message(
        &state.llm_http,
        // il sistema (con la trascrizione, se c'è) resta uguale tra una richiesta e l'altra
        &model.request(&system, &messages, ENHANCE_MAX_TOKENS, true),
        &guard.cancel,
        |d| {
            let _ = app.emit("llm-delta", DeltaEvent { stream_id: &stream_id, delta: d });
        },
    )
    .await
    .map_err(|e| forget(err(e)))?;
    drop(guard);
    if done.truncated {
        return Err(forget(
            tr(
                "La risposta dell'AI si è interrotta prima della fine e non è stata messa nelle note. Chiedi un pezzo alla volta.",
                "The AI's answer was cut off and was not added to the notes. Ask for one part at a time.",
            )
            .into(),
        ));
    }
    let (action, text) = prompts::parse_write(&done.text);
    if text.is_empty() {
        return Err(forget(tr("L'AI non ha risposto. Riprova.", "The AI gave no answer. Try again.").into()));
    }
    // il testo va nelle note (e nella conversazione) di un meeting del vault in cui è partita la richiesta
    work.check()?;
    work.db()?.add_chat_message_as(&meeting_id, "assistant", &prompts::write_stored(action, &text), private).map_err(err)?;
    Ok(WriteResult { action, text })
}

/// Il modello riceve solo la descrizione del tema e i colori di partenza.
#[tauri::command]
pub async fn draft_theme(state: State<'_, AppState>, request: String, colors: prompts::ThemeColors) -> CmdResult<prompts::ThemeDraft> {
    let request = request.trim();
    if request.is_empty() || request.chars().count() > 2000 || !prompts::valid_theme_colors(&colors) {
        return Err(tr(
            "Descrivi il tema in massimo 2000 caratteri e controlla i codici colore.",
            "Describe the theme in up to 2000 characters and check the color codes.",
        )
        .into());
    }
    let model = {
        let settings = state.main.lock().get_settings().map_err(err)?;
        resolve_model(&state, &settings, &settings.notes_model)?
    };
    let system = "Design a desktop UI theme from the supplied palette and request. Keep colors the user does not ask to change. Return only JSON with a short name in the user's language and a colors object containing all twelve original keys with six-digit #RRGGBB values. Make text and muted text legible on bg, card and panel. Use on-accent for labels on accent and on-rec for labels on rec. Aim for at least 4.5:1 contrast for both pairs. Use accent-soft for selected backgrounds, line for borders, ai for AI elements and rec for recording.";
    let messages = [llm::Msg::user(serde_json::json!({ "request": request, "colors": colors }).to_string())];
    model.check_context(system, &messages)?;
    let cancel = AtomicBool::new(false);
    let done = llm::stream_message(&state.llm_http, &model.request(system, &messages, ASSIST_MAX_TOKENS, false), &cancel, |_| {})
        .await
        .map_err(err)?;
    if !done.truncated {
        if let Some(draft) = prompts::parse_theme_draft(&done.text) {
            return Ok(draft);
        }
    }
    Err(tr(
        "L’AI ha restituito un tema incompleto o non valido. Riprova o modifica i colori a mano.",
        "The AI returned an incomplete or invalid theme. Try again or edit the colors manually.",
    )
    .into())
}

/// Fa proporre all'AI un template descritto a parole, partendo da quello che l'utente sta
/// scrivendo. Non salva nulla: i campi li riempie l'interfaccia e l'utente decide se salvare.
/// La richiesta non contiene meeting, quindi va al modello delle note anche se è online.
#[tauri::command]
pub async fn draft_template(state: State<'_, AppState>, request: String, template: Template) -> CmdResult<prompts::TemplateDraft> {
    if request.trim().is_empty() {
        return Err(tr(
            "Descrivi il template che vuoi, per esempio \"retro di sprint con cosa è andato bene, cosa migliorare e azioni\"",
            "Describe the template you want, for example \"sprint retro with what went well, what to improve and action items\"",
        )
        .into());
    }
    let model = {
        let settings = state.main.lock().get_settings().map_err(err)?;
        resolve_model(&state, &settings, &settings.notes_model)?
    };
    let system = prompts::template_draft_system();
    let messages = [llm::Msg::user(prompts::template_draft_user(&request, &template))];
    model.check_context(&system, &messages)?;
    let cancel = AtomicBool::new(false);
    let done = llm::stream_message(&state.llm_http, &model.request(&system, &messages, ASSIST_MAX_TOKENS, false), &cancel, |_| {})
        .await
        .map_err(err)?;
    if done.truncated {
        return Err(tr(
            "La risposta dell'AI si è interrotta prima della fine: chiedi un template più breve e riprova.",
            "The AI's answer was cut off: ask for a shorter template and try again.",
        )
        .into());
    }
    let draft = prompts::parse_template_draft(&done.text);
    if draft.instructions.is_empty() && draft.notes_md.is_empty() {
        return Err(tr(
            "L'AI non ha proposto un template. Riprova descrivendo le sezioni che ti servono.",
            "The AI did not suggest a template. Try again, describing the sections you need.",
        )
        .into());
    }
    Ok(draft)
}

/// Il limite comprende anche il ragionamento del modello, quindi va tenuto largo.
const ASSIST_MAX_TOKENS: u32 = 8_000;
const ENHANCE_MAX_TOKENS: u32 = 16_000;
const MOMENTS_MAX_TOKENS: u32 = 6_000;
const CHAT_MAX_TOKENS: u32 = 8_000;

fn strip_code_fence(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```markdown").or_else(|| t.strip_prefix("```md")).or_else(|| t.strip_prefix("```")) {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim().to_string();
        }
    }
    t.to_string()
}

#[tauri::command]
pub fn get_chat(state: State<AppState>, scope: String) -> CmdResult<Vec<ChatMessage>> {
    state.db.lock().chat_history(&scope).map_err(err)
}

#[tauri::command]
pub fn clear_chat(state: State<AppState>, scope: String) -> CmdResult<()> {
    state.db.lock().clear_chat(&scope).map_err(err)
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push_str(" […]");
    out
}

/// La chat su tutte le note (`scope` "global"). Sulla singola nota risponde l'assistente
/// (`write_notes`), che salva la conversazione con lo scope = id del meeting.
#[tauri::command]
pub async fn chat(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: String,
    question: String,
    stream_id: String,
) -> CmdResult<ChatMessage> {
    // registrata subito: «Interrompi» premuto mentre si prepara la richiesta vale anche lui
    let guard = StreamGuard::new(&state, &stream_id);
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err(tr("Scrivi una domanda", "Type a question").into());
    }
    let work = state.work();
    let (model, system, mut history, user_msg_id, private) = {
        let db = work.db()?;
        let settings = state.main.lock().get_settings().map_err(err)?;
        // la conversazione resta sul Mac se ha letto (ora o prima) una nota blindata
        let mut private = db.chat_is_private(&scope).map_err(err)?;
        if scope != "global" {
            return Err(tr(
                "Le domande su una nota si fanno all'assistente sotto le note",
                "Ask about a note with the assistant under its notes",
            )
            .into());
        }
        let (model, system) = {
            let model = resolve_model(&state, &settings, &settings.chat_model)?;
            let online = !provider_is_local(&model.provider);
            let meetings = db.relevant_meetings(&question, 8).map_err(err)?;
            let with_tr = meetings
                .into_iter()
                // a un modello online non arrivano i meeting blindati né quelli con parti da verificare
                .filter(|m| !online || !matches!(local_only(&db, m), Ok(Some(_)) | Err(_)))
                .inspect(|m| private |= m.privacy == Privacy::Hardened)
                .map(|m| {
                    let segs = db.segments(&m.id).unwrap_or_default();
                    let tr = prompts::transcript_text(&segs, &settings.user_name);
                    let m = db.with_groups(m.clone()).unwrap_or(m);
                    let max = if m.enhanced_md.is_some() { 2500 } else { 8000 };
                    (m, truncate_chars(&tr, max))
                })
                .collect::<Vec<_>>();
            if with_tr.is_empty() {
                return Err(tr("Non ci sono ancora note su cui fare domande", "There are no notes to ask about yet").into());
            }
            (model, prompts::chat_system_global(&with_tr))
        };
        let history = db.chat_history(&scope).map_err(err)?;
        let user_msg = db.add_chat_message_as(&scope, "user", &question, private).map_err(err)?;
        (model, system, history, user_msg.id, private)
    };
    // ultimi 20 messaggi come contesto conversazionale
    let skip = history.len().saturating_sub(20);
    let mut msgs: Vec<llm::Msg> =
        history.drain(skip..).map(|m| if m.role == "user" { llm::Msg::user(m.content) } else { llm::Msg::assistant(m.content) }).collect();
    // la conversazione deve iniziare con un messaggio "user"
    while msgs.first().map(|m| m.role != "user").unwrap_or(false) {
        msgs.remove(0);
    }
    msgs.push(llm::Msg::user(question));

    if let Err(e) = model.check_context(&system, &msgs) {
        let _ = work.db().map(|db| db.delete_chat_message(user_msg_id));
        return Err(e);
    }
    let answer = llm::stream_message(
        &state.llm_http,
        // i meeting pertinenti cambiano a ogni domanda: la cache non servirebbe
        &model.request(&system, &msgs, CHAT_MAX_TOKENS, false),
        &guard.cancel,
        |d| {
            let _ = app.emit("llm-delta", DeltaEvent { stream_id: &stream_id, delta: d });
        },
    )
    .await;
    drop(guard);
    let db = work.db()?;
    match answer {
        Ok(done) if !done.text.trim().is_empty() => {
            let mut text = done.text;
            if done.truncated {
                text.push_str(" […]");
            }
            db.add_chat_message_as(&scope, "assistant", &text, private).map_err(err)
        }
        Ok(_) => {
            let _ = db.delete_chat_message(user_msg_id);
            Err(tr("Claude non ha risposto. Riprova.", "The model did not answer. Try again.").into())
        }
        Err(e) => {
            // la domanda senza risposta non resta nello storico: l'interfaccia la rimette nel campo di testo
            let _ = db.delete_chat_message(user_msg_id);
            Err(err(e))
        }
    }
}

/// Una risposta di «Chiedi alle note» diventa una nota nuova nel vault aperto.
#[tauri::command]
pub fn save_chat_answer(state: State<AppState>, id: i64) -> CmdResult<Meeting> {
    let db = state.db.lock();
    save_answer(&db, id, state.vault.read().min_privacy)
}

/// Una risposta che non esce dal Mac (la conversazione ha letto note blindate) diventa una nota
/// blindata: quello che riporta non deve poi arrivare a un modello online. Le altre prendono la
/// privacy minima del vault.
fn save_answer(db: &Db, id: i64, min_privacy: Privacy) -> CmdResult<Meeting> {
    let Some((answer, private)) = db.chat_message(id).map_err(err)?.filter(|(m, _)| m.role == "assistant" && m.scope == "global") else {
        return Err(tr(
            "Questa risposta non c'è più: fai di nuovo la domanda e salva la nuova risposta.",
            "This answer no longer exists: ask again and save the new answer.",
        )
        .into());
    };
    let question = db.chat_question_before(&answer).map_err(err)?;
    let (title, notes) = note_from_answer(&answer.content, question.as_deref());
    let privacy = if private { Privacy::Hardened } else { min_privacy };
    db.create_meeting_with(&title, None, &[], None, &notes, privacy).map_err(err)
}

const ANSWER_TITLE_MAX: usize = 120;

/// Il titolo e il testo della nota che nasce da una risposta. Se la risposta comincia con un
/// titolo Markdown, quello è il titolo della nota e sparisce dal testo; altrimenti il titolo è
/// la domanda. Un blocco di codice attorno a tutto e un'intestazione YAML in cima si tolgono:
/// in una nota di Granello sarebbero testo da copiare altrove, non la nota.
fn note_from_answer(answer: &str, question: Option<&str>) -> (String, String) {
    let text = strip_code_fence(answer);
    let text = strip_front_matter(&text).trim();
    let first = text.lines().next().unwrap_or_default();
    let heading = first.trim_start_matches('#');
    if first.starts_with('#') && first.len() - heading.len() <= 6 && heading.starts_with(' ') {
        let title = heading.trim().trim_matches('*').trim();
        if !title.is_empty() {
            return (short_title(title), text[first.len()..].trim().to_string());
        }
    }
    let asked = question.and_then(|q| q.lines().map(str::trim).find(|l| !l.is_empty()));
    let title = asked.map(short_title).unwrap_or_else(|| tr("Risposta della chat", "Chat answer").to_string());
    (title, text.to_string())
}

fn short_title(s: &str) -> String {
    if s.chars().count() <= ANSWER_TITLE_MAX {
        return s.to_string();
    }
    let cut: String = s.chars().take(ANSWER_TITLE_MAX).collect();
    format!("{}…", cut.trim_end())
}

/// Toglie un'intestazione YAML (`---` … `---`) in cima al testo, come quella delle note di Obsidian.
fn strip_front_matter(text: &str) -> &str {
    let t = text.trim_start();
    let Some(rest) = t.strip_prefix("---\n") else {
        return text;
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return &rest[offset + line.len()..];
        }
        // un `---` seguito da testo senza «chiave:» è una linea orizzontale, non un'intestazione
        if !line.trim().is_empty() && !line.trim_start().starts_with('-') && !line.contains(':') {
            return text;
        }
        offset += line.len();
    }
    text
}

// ---------------- template ----------------

#[tauri::command]
pub fn list_templates(state: State<AppState>) -> CmdResult<Vec<Template>> {
    state.main.lock().list_templates().map_err(err)
}

#[tauri::command]
pub fn save_template(state: State<AppState>, template: Template) -> CmdResult<Template> {
    if template.name.trim().is_empty() || template.instructions.trim().is_empty() {
        return Err(tr("Nome e istruzioni sono obbligatori", "Name and instructions are required").into());
    }
    state.main.lock().save_template(&template).map_err(err)
}

#[tauri::command]
pub fn delete_template(state: State<AppState>, id: String) -> CmdResult<()> {
    state.main.lock().delete_template(&id).map_err(err)
}

// ---------------- impostazioni ----------------

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> CmdResult<Settings> {
    state.main.lock().get_settings().map_err(err)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> CmdResult<Settings> {
    let s = settings.validated()?;
    if !transcribe::is_known_model(&s.whisper_model) {
        return Err(tr("Modello Whisper sconosciuto", "Unknown Whisper model").into());
    }
    let old = state.main.lock().get_settings().map_err(err)?;
    state.main.lock().save_settings(&s).map_err(err)?;
    if old.ui_language != s.ui_language {
        // errori, notifiche e template di sistema seguono subito la nuova lingua
        crate::i18n::set(crate::i18n::resolve(&s.ui_language));
        state.main.lock().seed_templates().map_err(err)?;
    }
    allow_recordings_dir(&app, &state.vault_dir(), state.chosen_recordings(&s));
    // un provider eliminato non lascia la sua chiave nel Portachiavi
    for gone in old.providers.iter().filter(|o| !s.providers.iter().any(|p| p.id == o.id)) {
        let _ = secrets::set_api_key(&state.data_dir, &gone.id, "");
    }
    Ok(s)
}

/// Chiude (o riapre) la scheda dei dati di esempio nella Home. Tocca solo quella preferenza.
#[tauri::command]
pub fn set_demo_card_hidden(state: State<AppState>, hidden: bool) -> CmdResult<()> {
    let main = state.main.lock();
    let mut s = main.get_settings().map_err(err)?;
    s.hide_demo_card = hidden;
    main.save_settings(&s).map_err(err)
}

/// Come macOS mostra l'ora, per l'opzione "come il sistema".
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTime {
    /// L'utente ha forzato le 12 ore (true) o le 24 ore (false) nelle Impostazioni di Sistema.
    hour12: Option<bool>,
    /// Lingua e regione del sistema (es. "en-CH"): senza una scelta forzata decide la regione.
    locale: Option<String>,
}

/// "en_US@rg=chzzzz" → "en-CH": la regione scelta nelle Impostazioni di Sistema (`rg`) conta
/// più di quella nel nome della lingua, ed è lei a decidere tra 12 e 24 ore.
fn locale_tag(apple_locale: &str) -> Option<String> {
    let (base, extra) = apple_locale.trim().split_once('@').unwrap_or((apple_locale.trim(), ""));
    let mut parts = base.split(['_', '-']);
    let language = parts.next().filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphabetic()))?;
    let region = extra
        .split(';')
        .find_map(|kv| kv.strip_prefix("rg="))
        .and_then(|rg| rg.get(..2))
        .or_else(|| parts.find(|p| p.len() == 2))
        .filter(|r| r.chars().all(|c| c.is_ascii_alphabetic()));
    Some(match region {
        Some(r) => format!("{}-{}", language.to_lowercase(), r.to_uppercase()),
        None => language.to_lowercase(),
    })
}

#[tauri::command]
pub fn system_time_format() -> SystemTime {
    // le preferenze globali di macOS; su altri sistemi il comando non c'è e decide il browser
    let read = |key: &str| {
        std::process::Command::new("defaults")
            .args(["read", "-g", key])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let forced = |key: &str| read(key).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let hour12 = if forced("AppleICUForce24HourTime") {
        Some(false)
    } else if forced("AppleICUForce12HourTime") {
        Some(true)
    } else {
        None
    };
    SystemTime { hour12, locale: read("AppleLocale").and_then(|l| locale_tag(&l)) }
}

/// Le note AI sono utilizzabili? (provider esistente e, se serve, chiave presente)
#[tauri::command]
pub fn ai_ready(state: State<AppState>) -> bool {
    let Ok(settings) = state.main.lock().get_settings() else {
        return false;
    };
    resolve_model(&state, &settings, &settings.notes_model).is_ok()
}

/// Modelli offerti da un provider, per compilare i menu nelle Impostazioni.
/// Riceve il provider così com'è nel form, anche se non ancora salvato.
#[tauri::command]
pub async fn list_provider_models(state: State<'_, AppState>, provider: Provider) -> CmdResult<Vec<String>> {
    let key = secrets::get_api_key(&state.data_dir, &provider.id).map_err(err)?;
    let base = provider.base_url.trim().trim_end_matches('/');
    let req = match provider.kind {
        ProviderKind::Anthropic => {
            let base = if base.is_empty() { "https://api.anthropic.com" } else { base };
            state
                .http
                .get(format!("{base}/v1/models?limit=100"))
                .header("x-api-key", key.ok_or(tr("Salva prima la API key", "Save the API key first"))?)
                .header("anthropic-version", "2023-06-01")
        }
        ProviderKind::Openai => {
            if !(base.starts_with("http://") || base.starts_with("https://")) {
                return Err(
                    tr("L'indirizzo deve iniziare con http:// o https://", "The address must start with http:// or https://").into()
                );
            }
            let r = state.http.get(format!("{base}/models"));
            match key {
                Some(k) => r.bearer_auth(k),
                None => r,
            }
        }
    };
    let resp = req.timeout(Duration::from_secs(10)).send().await.map_err(|e| {
        if e.is_connect() {
            trf!("Impossibile raggiungere {}: il server è avviato?", "Can't reach {}: is the server running?", provider.name)
        } else {
            trf!("Errore di rete: {}", "Network error: {}", e.without_url())
        }
    })?;
    if !resp.status().is_success() {
        return Err(match resp.status().as_u16() {
            401 | 403 => tr("API key non valida o mancante", "Invalid or missing API key").into(),
            code => trf!("Il server ha risposto {code}", "The server answered {code}"),
        });
    }
    let body: serde_json::Value =
        resp.json().await.map_err(|_| tr("Risposta non valida dal server", "Invalid response from the server").to_string())?;
    let mut models: Vec<String> =
        body["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default();
    models.sort();
    models.dedup();
    Ok(models)
}

/// Errori dell'interfaccia nel log dell'app (troncati: non devono portarsi dietro le note).
#[tauri::command]
pub fn log_frontend_error(message: String) {
    log::error!("UI: {}", truncate_chars(&message, 2000));
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    data_dir: String,
    log_dir: String,
    /// Il programma di Granello: con `mcp` è il server che un assistente AI avvia (vedi `mcp`).
    exe: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<AppState>) -> AppInfo {
    use tauri::Manager;
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
        log_dir: app.path().app_log_dir().map(|p| p.display().to_string()).unwrap_or_default(),
        exe: std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
    }
}

#[tauri::command]
pub fn has_api_key(state: State<AppState>, provider_id: String) -> bool {
    secrets::get_api_key(&state.data_dir, &provider_id).ok().flatten().is_some()
}

#[tauri::command]
pub fn set_api_key(state: State<AppState>, provider_id: String, key: String) -> CmdResult<()> {
    let known =
        provider_id == gladia::KEY_ID || state.main.lock().get_settings().map_err(err)?.providers.iter().any(|p| p.id == provider_id);
    if !known {
        return Err(tr("Salva il provider prima di impostare la chiave", "Save the provider before setting its key").into());
    }
    secrets::set_api_key(&state.data_dir, &provider_id, key.trim()).map_err(err)
}

// ---------------- modelli whisper ----------------

#[tauri::command]
pub fn list_whisper_models(state: State<AppState>) -> Vec<WhisperModelInfo> {
    transcribe::model_catalog(&state.models_dir)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadEvent {
    name: String,
    downloaded: u64,
    total: Option<u64>,
    done: bool,
}

#[tauri::command]
pub async fn download_whisper_model(app: AppHandle, state: State<'_, AppState>, name: String) -> CmdResult<()> {
    if !transcribe::is_known_model(&name) {
        return Err(tr("Modello sconosciuto", "Unknown model").into());
    }
    if !state.downloading.lock().insert(name.clone()) {
        return Err(tr("Download già in corso", "Download already in progress").into());
    }
    let res = download(&app, &state, &name).await;
    state.downloading.lock().remove(&name);
    res
}

#[tauri::command]
pub fn delete_whisper_model(state: State<AppState>, name: String) -> CmdResult<()> {
    if !transcribe::is_known_model(&name) {
        return Err(tr("Modello sconosciuto", "Unknown model").into());
    }
    if state.session.lock().is_some() {
        return Err(tr("Ferma la registrazione prima di eliminare un modello", "Stop the recording before deleting a model").into());
    }
    state.transcribers.clear(); // rilascia il file e la memoria
    match std::fs::remove_file(transcribe::model_path(&state.models_dir, &name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(err(e)),
    }
}

async fn download(app: &AppHandle, state: &AppState, name: &str) -> CmdResult<()> {
    let target = transcribe::model_path(&state.models_dir, name);
    let part = target.with_extension("bin.part");
    let res = download_to(app, state, name, &part).await;
    match res {
        Ok(()) => {
            tokio::fs::rename(&part, &target).await.map_err(err)?;
            let _ = app.emit("model-download", DownloadEvent { name: name.into(), downloaded: 0, total: None, done: true });
            log::info!("modello whisper {name} scaricato");
            Ok(())
        }
        Err(e) => {
            // niente file parziali lasciati in giro
            let _ = tokio::fs::remove_file(&part).await;
            log::warn!("download modello {name} fallito: {e}");
            Err(e)
        }
    }
}

async fn download_to(app: &AppHandle, state: &AppState, name: &str, part: &std::path::Path) -> CmdResult<()> {
    use tokio::io::AsyncWriteExt;
    let resp =
        state.http.get(transcribe::model_url(name)).send().await.map_err(|e| trf!("Download fallito: {e}", "Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(trf!("Download fallito: {}", "Download failed: {}", resp.status()));
    }
    let total = resp.content_length();
    let mut file = tokio::fs::File::create(part).await.map_err(err)?;
    let mut checked_magic = false;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| trf!("Download interrotto: {e}", "Download interrupted: {e}"))?;
        if !checked_magic && !chunk.is_empty() {
            // un captive portal o una pagina di errore non sono un modello
            if !transcribe::looks_like_ggml(&chunk) {
                return Err(
                    tr("Il file scaricato non è un modello Whisper valido", "The downloaded file is not a valid Whisper model").into()
                );
            }
            checked_magic = true;
        }
        file.write_all(&chunk).await.map_err(err)?;
        downloaded += chunk.len() as u64;
        if last_emit.elapsed() > Duration::from_millis(250) {
            last_emit = Instant::now();
            let _ = app.emit("model-download", DownloadEvent { name: name.into(), downloaded, total, done: false });
        }
    }
    file.flush().await.map_err(err)?;
    file.sync_all().await.map_err(err)?;
    drop(file);
    if !checked_magic || total.map(|t| downloaded != t).unwrap_or(false) {
        return Err(tr("Download incompleto, riprova", "Incomplete download, try again").into());
    }
    Ok(())
}

// ---------------- calendario ----------------

const CAL_TTL: Duration = Duration::from_secs(10 * 60);

/// Scarica i calendari attivi la cui copia è scaduta (tutti, con `force`). Ritorna true se
/// ne ha scaricato almeno uno. Un calendario che non risponde non blocca gli altri: tiene i
/// dati vecchi, ricorda l'errore e viene ritentato dopo un minuto.
pub async fn refresh_calendar(state: &AppState, force: bool) -> CmdResult<bool> {
    let calendars = state.main.lock().get_settings().map_err(err)?.calendars;
    // quelli nascosti nel vault aperto non servono: si scaricano quando si apre un vault che li mostra
    let hidden = hidden_calendars(state);
    let mut cache = state.calendar.lock().await;
    cache.sync(&calendars);
    let stale: Vec<(usize, String)> = cache
        .feeds
        .iter()
        .enumerate()
        .filter(|(_, f)| f.enabled && !hidden.contains(&f.id) && (force || f.fetched_at.map(|t| t.elapsed() > CAL_TTL).unwrap_or(true)))
        .map(|(i, f)| (i, f.url.clone()))
        .collect();
    let results = futures_util::future::join_all(stale.iter().map(|(_, url)| calendar::fetch_ics(&state.http, url))).await;
    let mut downloaded = false;
    for ((i, _), result) in stale.into_iter().zip(results) {
        let feed = &mut cache.feeds[i];
        match result {
            Ok(ics) => {
                feed.ics = Some(ics);
                feed.fetched_at = Some(Instant::now());
                feed.last_error = None;
                downloaded = true;
            }
            Err(e) => {
                log::warn!("calendario \"{}\": {e}", feed.name);
                let retry_in = Duration::from_secs(60);
                feed.fetched_at = Some(Instant::now().checked_sub(CAL_TTL - retry_in).unwrap_or_else(Instant::now));
                feed.last_error = Some(e.to_string());
            }
        }
    }
    Ok(downloaded)
}

/// I calendari che il vault aperto non mostra.
fn hidden_calendars(state: &AppState) -> Vec<String> {
    let vault = state.vault.read().id.clone();
    crate::vaults::hidden_calendars(&state.main.lock(), &vault)
}

pub async fn current_events(state: &AppState) -> Vec<CalendarEvent> {
    let now = chrono::Utc::now();
    let hidden = hidden_calendars(state);
    let mut events =
        state.calendar.lock().await.events_between(now - chrono::Duration::hours(12), now + chrono::Duration::days(7), &hidden);
    let db = state.db.lock();
    for e in events.iter_mut() {
        e.meeting_id = db.meeting_for_event(&e.id).ok().flatten();
    }
    events
}

/// I calendari configurati con il loro stato e i prossimi eventi di quelli attivi e mostrati
/// nel vault aperto.
#[tauri::command]
pub async fn upcoming_events(state: State<'_, AppState>, force: Option<bool>) -> CmdResult<CalendarOverview> {
    refresh_calendar(&state, force.unwrap_or(false)).await?;
    let hidden = hidden_calendars(&state);
    let calendars = state
        .calendar
        .lock()
        .await
        .feeds
        .iter()
        .map(|f| CalendarInfo {
            id: f.id.clone(),
            name: f.name.clone(),
            enabled: f.enabled,
            shown: !hidden.contains(&f.id),
            error: f.last_error.clone().filter(|_| f.enabled && !hidden.contains(&f.id)),
        })
        .collect();
    // gli eventi passati servono a capire in quali serie si prendono note; una lettura sola del calendario
    let now = chrono::Utc::now();
    let all = state.calendar.lock().await.events_between(
        now - chrono::Duration::days(crate::home::HISTORY_DAYS),
        now + chrono::Duration::days(7),
        &hidden,
    );
    let db = state.db.lock();
    let notes = db.notes_for_events().map_err(err)?;
    let dismissed = db.list_dismissals(crate::home::DISMISSAL).map_err(err)?.into_iter().collect();
    Ok(CalendarOverview { calendars, events: crate::home::prepare(all, &notes, &dismissed, now.timestamp_millis()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn contacts_follow_the_settings_in_every_vault() {
        let temp = crate::certification::Temp::new("contatti");
        let state = crate::certification::app_state(&temp.0);
        let main = state.main.lock();
        let mut s = main.get_settings().unwrap();
        s.contacts_suggestions = true;
        main.save_settings(&s).unwrap();
        drop(main);
        // un altro vault aperto: il suo database non ha le impostazioni dell'app
        *state.db.lock() = Db::open_in_memory().unwrap();
        assert!(contacts_turned_on(&state));
    }

    #[test]
    fn a_chat_answer_becomes_a_note_with_the_privacy_of_what_it_read() {
        let db = Db::open_in_memory().unwrap();
        db.add_chat_message("global", "user", "Quali temi tornano negli standup?").unwrap();
        let plain = db.add_chat_message("global", "assistant", "# Temi ricorrenti\n\n- Rilascio\n- Budget").unwrap();
        let saved = save_answer(&db, plain.id, Privacy::Open).unwrap();
        assert_eq!(
            (saved.title.as_str(), saved.notes_md.as_str(), saved.privacy),
            ("Temi ricorrenti", "- Rilascio\n- Budget", Privacy::Open)
        );
        // la privacy minima del vault vale anche qui
        assert_eq!(save_answer(&db, plain.id, Privacy::Audio).unwrap().privacy, Privacy::Audio);

        // una conversazione che ha letto note blindate dà una nota blindata
        db.add_chat_message_as("global", "user", "E nel progetto riservato?", true).unwrap();
        let private = db.add_chat_message_as("global", "assistant", "Si parla del cliente Nord.", true).unwrap();
        let hardened = save_answer(&db, private.id, Privacy::Open).unwrap();
        assert_eq!((hardened.title.as_str(), hardened.privacy), ("E nel progetto riservato?", Privacy::Hardened));

        // solo le risposte della chat globale, e solo quelle che ci sono ancora
        let question = db.chat_history("global").unwrap()[0].id;
        assert!(save_answer(&db, question, Privacy::Open).is_err());
        let note_chat = db.add_chat_message("nota-1", "assistant", "Risposta su una nota").unwrap();
        assert!(save_answer(&db, note_chat.id, Privacy::Open).is_err());
        db.clear_chat("global").unwrap();
        assert!(save_answer(&db, plain.id, Privacy::Open).is_err());
    }

    #[test]
    fn a_chat_answer_loses_the_wrapping_meant_for_other_notes_apps() {
        let wrapped =
            "```markdown\n---\ntags: [tipo/note, progetto/eoc]\ncreated: 2026-12-16\n---\n\n## **Temi ricorrenti**\n\nTesto.\n```";
        assert_eq!(note_from_answer(wrapped, Some("Salva come nota")), ("Temi ricorrenti".into(), "Testo.".into()));
        // senza titolo in cima il titolo è la domanda, accorciata; una linea orizzontale resta
        let long = format!("{}\nseconda riga", "parola ".repeat(30));
        let (title, notes) = note_from_answer("---\nPrima parte\n\n---\nSeconda", Some(&long));
        assert_eq!(
            (title.chars().count(), title.ends_with('…'), notes.as_str()),
            (ANSWER_TITLE_MAX + 1, true, "---\nPrima parte\n\n---\nSeconda")
        );
        assert_eq!(note_from_answer("#hashtag e testo", None).1, "#hashtag e testo");
        assert!(!note_from_answer("Testo", None).0.is_empty());
    }

    fn ics(events: &[(&str, &str, &str)]) -> String {
        let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
        for (uid, title, start) in events {
            s.push_str(&format!("BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{title}\r\nDTSTART:{start}\r\nDURATION:PT30M\r\nEND:VEVENT\r\n"));
        }
        s.push_str("END:VCALENDAR\r\n");
        s
    }

    fn cal(id: &str, url: &str, enabled: bool) -> Calendar {
        Calendar { id: id.into(), name: id.to_uppercase(), url: url.into(), enabled }
    }

    #[test]
    fn merges_enabled_calendars() {
        let mut cache = CalendarCache::default();
        cache.sync(&[cal("lavoro", "https://e.com/l", true), cal("casa", "https://e.com/c", true)]);
        cache.feeds[0].ics = Some(ics(&[("a", "Standup", "20261118T100000Z"), ("comune", "Pranzo", "20261118T120000Z")]));
        cache.feeds[1].ics = Some(ics(&[("b", "Dentista", "20261118T080000Z"), ("comune", "Pranzo", "20261118T120000Z")]));
        let from = chrono::Utc.with_ymd_and_hms(2026, 11, 18, 0, 0, 0).unwrap();
        let to = from + chrono::Duration::days(1);

        let events = cache.events_between(from, to, &[]);
        let got: Vec<(&str, &str)> = events.iter().map(|e| (e.title.as_str(), e.calendar_id.as_str())).collect();
        // in ordine di inizio; l'evento presente in entrambi compare una volta, dal primo calendario
        assert_eq!(got, [("Dentista", "casa"), ("Standup", "lavoro"), ("Pranzo", "lavoro")]);

        // disattivare un calendario toglie i suoi eventi ma non butta quanto scaricato
        cache.sync(&[cal("lavoro", "https://e.com/l", false), cal("casa", "https://e.com/c", true)]);
        let events = cache.events_between(from, to, &[]);
        assert!(events.iter().all(|e| e.calendar_id == "casa"));
        assert_eq!(events.len(), 2);
        assert!(cache.feeds[0].ics.is_some());

        // un calendario nascosto nel vault aperto non mostra i suoi eventi
        cache.sync(&[cal("lavoro", "https://e.com/l", true), cal("casa", "https://e.com/c", true)]);
        cache.feeds[0].ics = Some(ics(&[("a", "Standup", "20261118T100000Z")]));
        let events = cache.events_between(from, to, &["casa".to_string()]);
        assert_eq!(events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Standup"]);

        // un indirizzo cambiato riparte da zero; un calendario tolto sparisce
        cache.sync(&[cal("casa", "https://e.com/altro", true)]);
        assert_eq!(cache.feeds.len(), 1);
        assert!(cache.feeds[0].ics.is_none());
        assert!(cache.events_between(from, to, &[]).is_empty());
    }
}
