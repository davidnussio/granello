use crate::i18n::tr;
use crate::secrets::ANTHROPIC_ID;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub calendar_event_id: Option<String>,
    pub attendees: Vec<String>,
    /// I gruppi presenti (id), oltre alle persone una per una.
    #[serde(default)]
    pub group_ids: Vec<String>,
    /// I gruppi come li legge un modello («Tutta l'azienda (pubblico, 124 persone)»): li riempie
    /// `Db::with_groups` solo prima di un prompt. Non viaggiano e non vanno all'interfaccia.
    #[serde(skip)]
    pub groups_brief: Vec<String>,
    pub tags: Vec<String>,
    pub template_id: Option<String>,
    pub notes_md: String,
    pub enhanced_md: Option<String>,
    #[serde(default)]
    pub privacy: Privacy,
    /// Il progetto in cui sta, se ne ha uno.
    #[serde(default)]
    pub project_id: Option<String>,
    /// Quando è stato fissato in cima alla barra laterale; assente se non è fissato.
    #[serde(default)]
    pub pinned_at: Option<i64>,
    /// Ultima modifica di titolo, note, note AI, partecipanti o tag.
    #[serde(default)]
    pub updated_at: i64,
}

/// Quanto di un meeting può uscire da questo Mac.
/// In ordine dal più aperto al più chiuso: un vault può imporre un livello minimo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    /// Valgono le impostazioni generali.
    #[default]
    Open,
    /// L'audio si elabora solo qui (trascrizione locale); il testo può andare al provider AI.
    Audio,
    /// Non esce niente: ogni funzione AI usa un modello locale, oppure non è disponibile.
    Hardened,
}

impl Privacy {
    pub fn as_str(self) -> &'static str {
        match self {
            Privacy::Open => "open",
            Privacy::Audio => "audio",
            Privacy::Hardened => "hardened",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "audio" => Privacy::Audio,
            "hardened" => Privacy::Hardened,
            _ => Privacy::Open,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub has_enhanced: bool,
    pub attendees: Vec<String>,
    /// I gruppi presenti (id).
    pub group_ids: Vec<String>,
    pub tags: Vec<String>,
    pub project_id: Option<String>,
    /// Quando è stato fissato; assente se non è fissato.
    pub pinned_at: Option<i64>,
    /// Ultima modifica di titolo, note, note AI, partecipanti o tag.
    pub updated_at: i64,
    pub snippet: Option<String>,
}

/// Una persona della rubrica: chi ha partecipato (o può partecipare) ai meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
    /// Il ruolo («Product owner», «Avvocato di Nord»); vuoto se non si sa.
    #[serde(default)]
    pub role: String,
    /// Altri modi in cui compare: soprannomi, come la scrive il calendario, i nomi uniti a lei.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// In quanti meeting compare.
    pub meetings: i64,
    /// Quando è stato creato l'ultimo meeting a cui ha partecipato.
    pub last_meeting_at: Option<i64>,
}

/// Una persona letta da un file vCard, con un segno se è già in rubrica.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedPerson {
    pub name: String,
    pub email: Option<String>,
    pub known: bool,
    /// Da un file CSV: il ruolo, se c'è la colonna.
    #[serde(default)]
    pub role: String,
    /// Da un file CSV: i gruppi in cui entra, anche uno dentro l'altro (`Azienda/Sviluppo`).
    #[serde(default)]
    pub groups: Vec<String>,
}

/// Proposta per il completamento automatico dei partecipanti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonSuggestion {
    pub name: String,
    pub email: Option<String>,
    /// Il nome scritto che ha portato a questa persona, se è uno dei suoi altri nomi.
    #[serde(default)]
    pub alias: Option<String>,
    /// "people" = già in rubrica, "calendar" = letta dagli eventi del calendario,
    /// "contacts" = dalla rubrica del Mac
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagCount {
    pub name: String,
    pub count: i64,
}

/// Un progetto: raccoglie i meeting che gli appartengono. Un meeting sta in uno al massimo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Uno dei colori di `PROJECT_COLORS`; vuoto = il colore predefinito.
    pub color: String,
    pub description: String,
    pub archived: bool,
    /// Il progetto che lo contiene; `None` = di primo livello.
    pub parent_id: Option<String>,
}

/// I colori tra cui scegliere per un progetto (i nomi che il frontend sa disegnare).
pub const PROJECT_COLORS: &[&str] = &["red", "orange", "yellow", "teal", "blue", "purple", "pink", "gray"];

/// Come entra un gruppo in una nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupKind {
    /// Un gruppo piccolo (un team, uno standup): aggiungendolo a una nota ne entrano anche i
    /// membri, uno per uno, come partecipanti.
    #[default]
    Team,
    /// Un gruppo grande (tutta l'azienda, un reparto): nella nota resta un solo chip e dei
    /// membri si aggiunge solo chi serve.
    Audience,
}

impl GroupKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GroupKind::Team => "team",
            GroupKind::Audience => "audience",
        }
    }

    pub fn parse(s: &str) -> GroupKind {
        if s == "audience" {
            GroupKind::Audience
        } else {
            GroupKind::Team
        }
    }
}

/// Un gruppo di persone: un team, un reparto, un cliente, tutta l'azienda. I gruppi stanno
/// uno dentro l'altro come i progetti (`Dambox › Sviluppo › Mobile`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Uno dei colori di `PROJECT_COLORS`; vuoto = il colore predefinito.
    pub color: String,
    pub description: String,
    /// Il gruppo che lo contiene; `None` = di primo livello.
    pub parent_id: Option<String>,
    pub kind: GroupKind,
    /// I nomi dei membri messi in questo gruppo, come in rubrica.
    pub members: Vec<String>,
    /// Tutti i membri: questi e quelli dei gruppi dentro, a ogni livello (chi è in «Leit» è anche
    /// in «AETD»). Calcolato, non si salva.
    #[serde(default)]
    pub all_members: Vec<String>,
    /// Gli indirizzi email del gruppo (la mailing list): un invito del calendario a uno di questi
    /// è un invito al gruppo.
    #[serde(default)]
    pub emails: Vec<String>,
    /// In quante note compare, lui o un gruppo dentro.
    pub meetings: i64,
    /// Quando è stata creata l'ultima di quelle note.
    pub last_meeting_at: Option<i64>,
}

/// Due persone che sembrano la stessa, da unire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Duplicate {
    /// Quella da tenere (con più note).
    pub keep: i64,
    pub drop: i64,
    /// "email", "name" (lo stesso nome scritto diversamente) o "initial" («E. Rossi»).
    pub reason: String,
}

/// Un gruppo da proporre: persone che si ritrovano spesso, o gli invitati di un evento ricorrente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedGroup {
    /// Il nome proposto («Standup», il titolo dell'evento).
    pub name: String,
    pub members: Vec<String>,
    /// In quante note si sono ritrovate (0 per un evento del calendario).
    pub meetings: i64,
    /// Arriva da un evento ricorrente del calendario.
    pub recurring: bool,
    /// Le note in cui si sono ritrovate: creato il gruppo, ci entra anche lui.
    #[serde(default)]
    pub meeting_ids: Vec<String>,
}

/// Fino a quanti membri un gruppo nuovo è un team (oltre, un pubblico). Lo stesso numero sta
/// nell'interfaccia.
pub const TEAM_SIZE: usize = 15;

pub const MAX_TAGS: usize = 12;
/// Due nomi di persona uguali senza badare alle maiuscole, anche quelle accentate
/// («ÉLODIE» ed «Élodie»): `eq_ignore_ascii_case` conosce solo l'alfabeto inglese.
pub fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

pub const MAX_ATTENDEES: usize = 100;
/// I membri di un gruppo: anche tutta un'azienda di qualche centinaio di persone.
pub const MAX_GROUP_MEMBERS: usize = 2000;
/// I gruppi di una nota.
pub const MAX_MEETING_GROUPS: usize = 12;

/// Pulisce un elenco di nomi: spazi, doppioni (senza distinguere maiuscole), lunghezza.
pub fn normalize_names(items: Vec<String>, max_len: usize, max_items: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in items {
        let name: String = raw.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max_len).collect();
        if name.is_empty() || out.iter().any(|o| o.to_lowercase() == name.to_lowercase()) {
            continue;
        }
        out.push(name);
        if out.len() == max_items {
            break;
        }
    }
    out
}

/// Il titolo di una nota come lo scrive un link `[[…]]`: niente parentesi quadre né barre,
/// che chiuderebbero il link.
pub fn link_title(title: &str) -> String {
    let t: String = title.replace('[', "(").replace(']', ")").replace('|', "-").split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().take(200).collect()
}

/// Tag: minuscoli, senza `#` iniziale, senza spazi né virgole (diventano trattini).
pub fn normalize_tags(items: Vec<String>) -> Vec<String> {
    let cleaned = items
        .into_iter()
        .map(|t| {
            t.trim()
                .trim_start_matches('#')
                .to_lowercase()
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    normalize_names(cleaned, 32, MAX_TAGS)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    pub id: i64,
    pub meeting_id: String,
    /// "me" = microfono, "them" = audio di sistema / altri partecipanti,
    /// "file" = file audio caricato (tutte le voci insieme)
    pub source: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    /// Segnato "da verificare": finché lo è, il meeting non va a modelli non locali.
    #[serde(default)]
    pub review: bool,
}

/// Con cosa si sostituisce il testo oscurato. Lunghezza fissa: non dice quanto era lungo.
pub const REDACTED: &str = "█████";

/// `text` con i caratteri da `start` a `end` (esclusa) oscurati; tutto il testo senza intervallo.
pub fn redact_text(text: &str, range: Option<(usize, usize)>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = match range {
        Some((s, e)) => (s.min(chars.len()), e.min(chars.len())),
        None => (0, chars.len()),
    };
    if start >= end {
        return text.to_string();
    }
    let before: String = chars[..start].iter().collect();
    let after: String = chars[end..].iter().collect();
    // due oscuramenti che si toccano diventano uno solo
    let before = before.trim_end_matches(REDACTED);
    let after = after.trim_start_matches(REDACTED);
    format!("{before}{REDACTED}{after}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetail {
    pub meeting: Meeting,
    pub segments: Vec<TranscriptSegment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub builtin: bool,
    /// Le note da cui parte un meeting con questo template (Markdown); vuote se non ne ha.
    #[serde(default)]
    pub notes_md: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub scope: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
}

/// Protocollo parlato da un provider AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    /// Messages API di Anthropic.
    #[default]
    Anthropic,
    /// Chat Completions compatibile con OpenAI: LM Studio, Ollama, OpenAI, OpenRouter...
    Openai,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Provider {
    /// Identificatore stabile: lega il provider alla sua API key e ai modelli scelti.
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    /// Per i provider compatibili OpenAI comprende `/v1` (es. `http://localhost:1234/v1`).
    /// Vuoto per Anthropic = endpoint ufficiale.
    pub base_url: String,
    /// Finestra di contesto del modello, se nota: serve a bloccare richieste che il server
    /// locale troncherebbe in silenzio.
    pub context_tokens: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelRef {
    pub provider_id: String,
    pub model: String,
}

pub const DEFAULT_CLAUDE_MODEL: &str = "claude-sonnet-5-5";

pub const MAX_CALENDARS: usize = 12;

/// Un calendario da cui leggere i prossimi meeting, tramite il suo indirizzo iCal.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    pub id: String,
    pub name: String,
    /// Indirizzo iCal: è un segreto, chi lo conosce legge il calendario.
    pub url: String,
    /// Un calendario disattivato resta configurato ma non mostra eventi né notifiche.
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub user_name: String,
    /// Lingua dell'interfaccia: "system" (default), "it" o "en".
    pub ui_language: String,
    /// Solo per leggere le impostazioni salvate prima dei provider multipli.
    pub claude_model: String,
    pub providers: Vec<Provider>,
    /// Modello che scrive le note AI.
    pub notes_model: ModelRef,
    /// Modello della chat.
    pub chat_model: ModelRef,
    pub language: String,
    pub whisper_model: String,
    pub mic_device: Option<String>,
    pub system_device: Option<String>,
    /// Solo per leggere le impostazioni salvate prima dei calendari multipli.
    #[serde(skip_serializing)]
    pub ics_url: Option<String>,
    pub calendars: Vec<Calendar>,
    pub notify_before_min: i64,
    /// Affinamento online: a fine riunione l'audio viene caricato su Gladia per una
    /// trascrizione con i parlanti. Spento di default: è l'unico caso in cui l'audio esce dal Mac.
    pub online_transcription: bool,
    /// Formato dell'ora nell'interfaccia: "system" (o vuoto) segue macOS, "24" oppure "12".
    pub time_format: String,
    /// Salva l'audio di ogni registrazione, per riascoltarlo. Spento di default.
    pub save_recordings: bool,
    /// Cartella delle registrazioni; assente = quella predefinita, nella cartella dati.
    pub recordings_dir: Option<String>,
    /// Alla fine toglie dalla registrazione le pause senza audio (serve ffmpeg).
    pub trim_silence: bool,
    /// La scheda dei dati di esempio nella Home è stata chiusa: restano in Impostazioni.
    pub hide_demo_card: bool,
    /// Propone i nomi della rubrica del Mac tra i partecipanti e ne prende le email che
    /// mancano. Spento di default: si accende in Impostazioni → Persone, con il permesso di macOS.
    pub contacts_suggestions: bool,
    /// Mostra anche nelle build pubblicate le funzioni ancora in anteprima (per ora il sync).
    /// Spento di default; nelle build di sviluppo le anteprime ci sono comunque.
    pub developer_previews: bool,
    /// Lascia leggere le note agli assistenti AI che l'utente collega con `granello mcp`
    /// (vedi `mcp`). Spento di default: finché lo è, il server non restituisce niente.
    pub mcp_enabled: bool,
    /// Con l'accesso acceso, lascia anche scrivere: creare note, aggiungere testo, spuntare e
    /// riassegnare azioni. Spento di default.
    pub mcp_write_enabled: bool,
    /// Parole che la trascrizione deve scrivere così: nomi di prodotti, sigle (vedi `vocabulary`).
    pub vocabulary: Vec<String>,
}

/// Una registrazione salvata: l'audio di una sessione di registrazione di un meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub id: i64,
    pub meeting_id: String,
    pub meeting_title: String,
    pub path: String,
    pub started_at: i64,
    pub duration_ms: i64,
    pub bytes: i64,
    /// Le pause senza audio sono state tolte: i minuti non corrispondono più alla trascrizione.
    pub trimmed: bool,
}

/// Un file senza nota della Libreria (arrivato da un import).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LooseFile {
    pub id: String,
    /// `attachments/<nome>`, come per gli allegati delle note.
    pub path: String,
    pub name: String,
    pub bytes: i64,
    /// La cartella da cui veniva, per riconoscerlo.
    pub folder: String,
    pub created_at: i64,
}

/// Una nota pronta da scrivere nel database durante un import.
#[derive(Debug, Clone)]
pub struct NewNote {
    pub title: String,
    pub notes_md: String,
    pub tags: Vec<String>,
    pub attendees: Vec<String>,
    /// Il progetto con quelli che lo contengono, dal primo livello (`dambox`, `bizcard`): ognuno
    /// creato se non c'è. Vuoto = senza progetto.
    pub project: Vec<String>,
    /// Il progetto, se va creato, nasce archiviato (la nota stava nell'archivio).
    pub archived_project: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// Percorso nella cartella importata e impronta del contenuto, per riconoscerla la volta dopo.
    pub source_path: String,
    pub source_hash: String,
}

/// Un file senza nota pronto da scrivere nel database durante un import.
#[derive(Debug, Clone)]
pub struct NewFile {
    pub path: String,
    pub name: String,
    pub bytes: i64,
    pub folder: String,
    pub created_at: i64,
    pub source_path: String,
}

/// Un import fatto: da dove, quando, quanto ne resta e il rapporto di quello che è stato saltato.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRecord {
    pub id: String,
    pub source: String,
    pub root: String,
    pub created_at: i64,
    pub notes: i64,
    pub files: i64,
    pub report: serde_json::Value,
}

impl Settings {
    pub fn with_defaults(mut self) -> Self {
        // Claude c'è sempre: è il provider di partenza e non si può eliminare
        if !self.providers.iter().any(|p| p.id == ANTHROPIC_ID) {
            self.providers.insert(
                0,
                Provider { id: ANTHROPIC_ID.into(), name: "Claude".into(), kind: ProviderKind::Anthropic, ..Default::default() },
            );
        }
        if self.notes_model.provider_id.is_empty() {
            // migrazione dal vecchio campo unico
            let model = if self.claude_model.is_empty() { DEFAULT_CLAUDE_MODEL } else { &self.claude_model };
            self.notes_model = ModelRef { provider_id: ANTHROPIC_ID.into(), model: model.to_string() };
        }
        if self.chat_model.provider_id.is_empty() {
            self.chat_model = self.notes_model.clone();
        }
        if !matches!(self.ui_language.as_str(), "it" | "en") {
            self.ui_language = "system".into();
        }
        if self.language.is_empty() {
            self.language = "it".into();
        }
        if self.whisper_model.is_empty() {
            self.whisper_model = crate::transcribe::DEFAULT_MODEL.into();
        }
        if self.notify_before_min <= 0 {
            self.notify_before_min = 1;
        }
        // migrazione dal vecchio URL unico
        if let Some(url) = self.ics_url.take().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) {
            if self.calendars.is_empty() {
                self.calendars.push(Calendar { id: "default".into(), name: tr("Calendario", "Calendar").into(), url, enabled: true });
            }
        }
        self.vocabulary = crate::vocabulary::clean(&self.vocabulary);
        self
    }
}

impl Settings {
    /// Normalizza e valida le impostazioni in arrivo dall'interfaccia.
    pub fn validated(mut self) -> Result<Self, String> {
        self.user_name = self.user_name.trim().chars().take(80).collect();
        self = self.with_defaults();
        let mut seen = std::collections::HashSet::new();
        for p in self.providers.iter_mut() {
            p.id = p.id.trim().to_string();
            let id_ok =
                !p.id.is_empty() && p.id.len() <= 40 && p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !id_ok || !seen.insert(p.id.clone()) {
                return Err(tr("Identificatore del provider non valido o duplicato", "Invalid or duplicate provider identifier").into());
            }
            p.name = p.name.trim().chars().take(40).collect();
            if p.name.is_empty() {
                return Err(tr("Ogni provider deve avere un nome", "Every provider needs a name").into());
            }
            p.base_url = p.base_url.trim().trim_end_matches('/').to_string();
            let url_ok =
                (p.base_url.starts_with("http://") || p.base_url.starts_with("https://")) && !p.base_url.chars().any(char::is_whitespace);
            match p.kind {
                ProviderKind::Anthropic if p.base_url.is_empty() => {}
                _ if url_ok => {}
                _ => {
                    return Err(trf!(
                        "{}: l'indirizzo deve iniziare con http:// o https://",
                        "{}: the address must start with http:// or https://",
                        p.name
                    ))
                }
            }
            p.context_tokens = p.context_tokens.filter(|n| *n > 0);
        }
        for (label, m) in [(tr("le note AI", "AI notes"), &mut self.notes_model), (tr("la chat", "chat"), &mut self.chat_model)] {
            m.model = m.model.trim().to_string();
            if !seen.contains(&m.provider_id) {
                return Err(trf!("Il provider scelto per {label} non esiste più", "The provider selected for {label} no longer exists"));
            }
            // i nomi dei modelli locali contengono "/" e ":" (es. qwen/qwen3-8b, llama3.2:3b)
            let model_ok =
                !m.model.is_empty() && m.model.len() <= 200 && m.model.chars().all(|c| c.is_ascii_alphanumeric() || "-._:@/+".contains(c));
            if !model_ok {
                return Err(trf!("Scegli un modello valido per {label}", "Choose a valid model for {label}"));
            }
        }
        self.language = self.language.trim().to_ascii_lowercase();
        if !(self.language.is_empty() || self.language == "auto" || is_lang_code(&self.language)) {
            return Err(tr("Lingua non valida", "Invalid language").into());
        }
        if self.calendars.len() > MAX_CALENDARS {
            return Err(trf!("Al massimo {MAX_CALENDARS} calendari", "At most {MAX_CALENDARS} calendars"));
        }
        let mut calendar_ids = std::collections::HashSet::new();
        for (i, c) in self.calendars.iter_mut().enumerate() {
            c.id = c.id.trim().to_string();
            let id_ok = !c.id.is_empty() && c.id.len() <= 40 && c.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
            if !id_ok || !calendar_ids.insert(c.id.clone()) {
                return Err(tr("Identificatore del calendario non valido o duplicato", "Invalid or duplicate calendar identifier").into());
            }
            c.name = c.name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
            if c.name.is_empty() {
                c.name = trf!("Calendario {}", "Calendar {}", i + 1);
            }
            c.url = c.url.trim().to_string();
            let ok = ["https://", "http://", "webcal://"].iter().any(|p| c.url.starts_with(p));
            if !ok || c.url.chars().any(char::is_whitespace) {
                return Err(trf!(
                    "{}: l'URL del calendario deve iniziare con https:// o webcal://",
                    "{}: the calendar URL must start with https:// or webcal://",
                    c.name
                ));
            }
        }
        self.mic_device = self.mic_device.filter(|d| !d.is_empty());
        self.system_device = self.system_device.filter(|d| !d.is_empty());
        if self.system_device.is_some() && self.system_device == self.mic_device {
            return Err(tr(
                "Microfono e audio degli altri partecipanti devono essere dispositivi diversi",
                "The microphone and the other participants' audio must be different devices",
            )
            .into());
        }
        self.notify_before_min = self.notify_before_min.clamp(1, 60);
        Ok(self.with_defaults())
    }
}

fn is_lang_code(s: &str) -> bool {
    (2..=3).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_tags_and_names() {
        assert_eq!(
            normalize_tags(vec!["#Cliente".into(), " cliente ".into(), "Sprint Review".into(), "#".into()]),
            vec!["cliente", "sprint-review"]
        );
        assert_eq!(normalize_tags((0..40).map(|i| format!("t{i}")).collect()).len(), MAX_TAGS);
        assert_eq!(
            normalize_names(vec!["  Anna   Rossi ".into(), "anna rossi".into(), "".into(), "Luca".into()], 80, 10),
            vec!["Anna Rossi", "Luca"]
        );
    }

    #[test]
    fn validates_settings() {
        let s = Settings {
            claude_model: "claude-opus-5-5".into(),
            ics_url: Some("  ".into()),
            notify_before_min: 999,
            language: "IT".into(),
            mic_device: Some(String::new()),
            ..Default::default()
        }
        .validated()
        .unwrap();
        // migrazione dal vecchio campo: Claude come provider, stesso modello per note e chat
        assert_eq!(s.providers.len(), 1);
        assert_eq!(s.providers[0].id, "anthropic");
        assert_eq!(s.notes_model, ModelRef { provider_id: "anthropic".into(), model: "claude-opus-5-5".into() });
        assert_eq!(s.chat_model, s.notes_model);
        assert_eq!(s.ics_url, None);
        assert_eq!(s.notify_before_min, 60);
        assert_eq!(s.language, "it");
        assert_eq!(s.mic_device, None);
        assert_eq!(s.whisper_model, crate::transcribe::DEFAULT_MODEL);

        let bad = |f: fn(&mut Settings)| {
            let mut s = Settings::default();
            f(&mut s);
            s.validated().is_err()
        };
        assert!(bad(|s| s.notes_model = ModelRef { provider_id: "anthropic".into(), model: "claude sonnet\n".into() }));
        assert!(bad(|s| s.chat_model = ModelRef { provider_id: "sparito".into(), model: "x".into() }));
        let local = |url: &str| Provider {
            id: "lmstudio".into(),
            name: "LM Studio".into(),
            kind: ProviderKind::Openai,
            base_url: url.into(),
            context_tokens: Some(0),
        };
        assert!(bad(|s| s.providers.push(Provider { id: "LM Studio".into(), ..Default::default() })));
        let mut s = Settings { providers: vec![local("localhost:1234/v1")], ..Default::default() };
        assert!(s.clone().validated().is_err(), "serve lo schema http(s)");
        s.providers = vec![local(" http://localhost:1234/v1/ ")];
        s.chat_model = ModelRef { provider_id: "lmstudio".into(), model: "qwen/qwen3-8b:q4".into() };
        let s = s.validated().unwrap();
        assert_eq!(s.providers[0].id, "anthropic", "Claude resta sempre disponibile");
        assert_eq!(s.providers[1].base_url, "http://localhost:1234/v1");
        assert_eq!(s.providers[1].context_tokens, None);
        assert_eq!(s.chat_model.provider_id, "lmstudio");
        assert_eq!(s.notes_model.provider_id, "anthropic");
        assert!(bad(|s| s.ics_url = Some("file:///etc/passwd".into())));
        assert!(bad(|s| s.language = "italiano!".into()));
        assert!(bad(|s| {
            s.mic_device = Some("BlackHole 2ch".into());
            s.system_device = Some("BlackHole 2ch".into());
        }));
        assert!(!bad(|s| s.ics_url = Some("webcal://example.com/cal.ics".into())));
    }

    #[test]
    fn calendars_migrate_and_validate() {
        // il vecchio URL unico diventa il primo calendario, attivo
        let s = Settings { ics_url: Some(" https://example.com/a.ics ".into()), ..Default::default() }.validated().unwrap();
        assert_eq!(s.ics_url, None);
        assert_eq!(s.calendars.len(), 1);
        assert_eq!((s.calendars[0].id.as_str(), s.calendars[0].enabled), ("default", true));
        assert_eq!(s.calendars[0].url, "https://example.com/a.ics");
        // una volta salvato, il vecchio campo non torna più
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("icsUrl"));
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.with_defaults().calendars.len(), 1);

        let cal = |id: &str, name: &str, url: &str| Calendar { id: id.into(), name: name.into(), url: url.into(), enabled: false };
        let with = |calendars: Vec<Calendar>| Settings { calendars, ..Default::default() }.validated();
        let s = with(vec![cal("a", "  Lavoro  ", " webcal://example.com/w.ics "), cal("b", "", "https://example.com/p.ics")]).unwrap();
        assert_eq!(s.calendars[0].name, "Lavoro");
        assert_eq!(s.calendars[0].url, "webcal://example.com/w.ics");
        assert!(!s.calendars[0].enabled, "resta disattivato");
        assert!(!s.calendars[1].name.is_empty(), "nome predefinito");
        assert!(with(vec![cal("a", "x", "https://e.com/1"), cal("a", "y", "https://e.com/2")]).is_err(), "id duplicato");
        assert!(with(vec![cal("a", "x", "file:///etc/passwd")]).is_err());
        assert!(with(vec![cal("a", "x", "")]).is_err());
        assert!(with(vec![cal("a b", "x", "https://e.com/1")]).is_err());
        assert!(with((0..=MAX_CALENDARS).map(|i| cal(&format!("c{i}"), "x", "https://e.com/1")).collect()).is_err());
        // senza il campo `enabled` (JSON scritto a mano) un calendario è attivo
        let c: Calendar = serde_json::from_str(r#"{"id":"a","name":"x","url":"https://e.com/1"}"#).unwrap();
        assert!(c.enabled);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub attendees: Vec<String>,
    /// Gli indirizzi di tutti gli invitati, minuscoli, comprese le mailing list: un gruppo con
    /// uno di questi indirizzi è invitato.
    #[serde(default)]
    pub emails: Vec<String>,
    /// Le persone invitate con la loro email, per riconoscerle in rubrica. Non va all'interfaccia.
    #[serde(skip)]
    pub people: Vec<(String, Option<String>)>,
    pub location: Option<String>,
    pub meeting_id: Option<String>,
    /// Il calendario da cui arriva l'evento.
    pub calendar_id: String,
    /// Di una serie dove di solito non si prendono note: la home lo mostra in piccolo.
    #[serde(default)]
    pub quiet: bool,
    /// La nota da rileggere prima di questo evento. Solo per quelli in corso o vicini.
    #[serde(default)]
    pub related: Option<RelatedNote>,
}

/// Una nota che c'entra con un evento, e perché.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedNote {
    pub meeting_id: String,
    pub title: String,
    pub created_at: i64,
    pub reason: RelatedReason,
    /// La parola in comune tra i due titoli, com'è scritta nell'evento. Solo per `Word`.
    pub word: Option<String>,
    /// La chiave con cui si scarta il collegamento («Non c'entra», tipo `event`).
    pub dismiss_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RelatedReason {
    Series,
    Title,
    Word,
}

/// Stato di un calendario per la home: senza l'indirizzo, che è un segreto.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Il vault aperto lo mostra (la scelta è per vault, la configurazione è una sola).
    pub shown: bool,
    /// Perché l'ultimo aggiornamento non è riuscito, se non è riuscito.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarOverview {
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelInfo {
    pub name: String,
    pub size_mb: u32,
    pub downloaded: bool,
    pub description: String,
}

/// Una registrazione che parte da sola all'inizio della riunione.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledRecording {
    pub meeting_id: String,
    pub event_id: String,
    pub start_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub meeting_id: Option<String>,
    pub recording: bool,
    /// true se la sessione in corso trascrive un file caricato invece dell'audio live.
    pub importing: bool,
    pub pending_chunks: usize,
}
