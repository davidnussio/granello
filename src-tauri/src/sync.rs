//! Sync tra dispositivi, fase 0: un vault si sincronizza attraverso una cartella (per esempio
//! in iCloud Drive) senza server. È un'anteprima per sviluppatori: c'è nelle build di sviluppo
//! e, in quelle pubblicate, solo con l'impostazione accesa. La cartella contiene note e
//! trascrizioni in chiaro, finché non c'è la cifratura (vedi TODO.md).
//!
//! Il database di un SQLite non si sincronizza come file, quindi viaggiano le modifiche:
//!
//! - dei trigger annotano in `sync_outbox` quale campo di quale riga è cambiato (meeting,
//!   segmenti della trascrizione, progetti, persone, gruppi);
//! - ogni tanto le annotazioni diventano operazioni con un orologio logico ibrido, scritte in
//!   un file nuovo e immutabile in `log/<dispositivo>/` (mai allungato: il servizio di sync
//!   potrebbe caricarlo a metà);
//! - i file degli altri dispositivi si leggono in ordine, si uniscono per orologio e si
//!   applicano: per ogni campo vince la modifica più recente. Per note e note AI una modifica
//!   concorrente non si perde: la versione rimasta indietro va in `sync_conflicts`.
//!
//! I meeting blindati non escono mai dal Mac, e un vault blindato non si sincronizza.

use crate::commands::{err, AppState, CmdResult};
use crate::db::Db;
use crate::i18n::tr;
use crate::models::Privacy;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// Una tabella che si sincronizza.
struct Entity {
    name: &'static str,
    table: &'static str,
    /// La colonna che identifica una riga su ogni dispositivo.
    key: &'static str,
    /// Le colonne che viaggiano.
    fields: &'static [&'static str],
    /// Le colonne la cui modifica diventa un'operazione (le altre viaggiano solo con la riga nuova).
    tracked: &'static [&'static str],
}

const MEETING_FIELDS: &[&str] = &[
    "title",
    "created_at",
    "started_at",
    "ended_at",
    "calendar_event_id",
    "attendees",
    "group_ids",
    "template_id",
    "notes_md",
    "enhanced_md",
    "tags",
    "privacy",
    "project_id",
    "pinned_at",
    "updated_at",
];

const ENTITIES: &[Entity] = &[
    Entity {
        name: "project",
        table: "projects",
        key: "id",
        fields: &["name", "color", "description", "archived", "created_at", "parent_id"],
        tracked: &["name", "color", "description", "archived", "parent_id"],
    },
    Entity {
        name: "person",
        table: "people",
        key: "name",
        fields: &["email", "created_at", "last_used_at", "role", "aliases"],
        tracked: &["email", "role", "aliases"],
    },
    Entity {
        name: "group",
        table: "people_groups",
        key: "id",
        fields: &["name", "color", "description", "parent_id", "kind", "members", "created_at", "emails"],
        tracked: &["name", "color", "description", "parent_id", "kind", "members", "emails"],
    },
    Entity { name: "meeting", table: "meetings", key: "id", fields: MEETING_FIELDS, tracked: MEETING_FIELDS },
    Entity { name: "chat", table: "chat_messages", key: "uid", fields: &["scope", "role", "content", "created_at"], tracked: &["content"] },
    Entity { name: "dismissal", table: "dismissals", key: "id", fields: &["created_at"], tracked: &["created_at"] },
    Entity {
        name: "segment",
        table: "transcript_segments",
        key: "uid",
        fields: &["meeting_id", "source", "start_ms", "end_ms", "text", "review"],
        tracked: &["source", "start_ms", "end_ms", "text", "review"],
    },
];

/// Testi lunghi scritti a mano: una modifica concorrente si tiene da parte invece di perderla.
const KEPT: &[&str] = &["notes_md", "enhanced_md"];

/// Il file che dice quale vault si sincronizza in una cartella.
const MARKER: &str = "granello-sync.json";
/// Gli allegati delle note nella cartella di sync, con lo stesso nome che hanno nel vault. Un
/// allegato non cambia mai dopo essere stato salvato (il nome è nuovo a ogni file), quindi
/// basta copiarlo una volta.
const FILES: &str = "files";
/// Ogni quanto il sync gira da solo: legge i file degli altri, e scrive se è il momento.
const EVERY: Duration = Duration::from_secs(10);
/// Quanto si aspetta dopo l'ultima modifica prima di scriverla nella cartella. Un file ogni
/// pochi secondi mentre si scrive vuol dire migliaia di file piccoli, e iCloud Drive li carica
/// uno alla volta, in ritardo: meglio un file solo quando ci si ferma.
const QUIET: Duration = Duration::from_secs(30);
/// Quanto può aspettare al massimo una modifica, anche se si continua a scrivere (o a registrare).
const MAX_WAIT: Duration = Duration::from_secs(120);

fn entity(name: &str) -> Option<&'static Entity> {
    ENTITIES.iter().find(|e| e.name == name)
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Crea (o ricrea, se le colonne sono cambiate) i trigger che annotano le modifiche. Scrivono
/// solo con il sync attivo e mai mentre si applicano le modifiche di un altro dispositivo.
pub fn install(conn: &Connection) -> Result<()> {
    let on = "(SELECT value FROM sync_state WHERE key = 'record') = '1'";
    let mut sql = String::new();
    for e in ENTITIES {
        let (n, t, k) = (e.name, e.table, e.key);
        let changed: String = e
            .tracked
            .iter()
            .map(|f| {
                format!("INSERT OR IGNORE INTO sync_outbox (entity, key, field) SELECT '{n}', NEW.{k}, '{f}' WHERE OLD.{f} IS NOT NEW.{f};")
            })
            .collect::<Vec<_>>()
            .join(" ");
        sql += &format!(
            "DROP TRIGGER IF EXISTS sync_{n}_ins; DROP TRIGGER IF EXISTS sync_{n}_upd; DROP TRIGGER IF EXISTS sync_{n}_del;
             CREATE TRIGGER sync_{n}_ins AFTER INSERT ON {t} WHEN {on} BEGIN
               INSERT OR IGNORE INTO sync_outbox (entity, key, field) VALUES ('{n}', NEW.{k}, '*');
             END;
             CREATE TRIGGER sync_{n}_upd AFTER UPDATE ON {t} WHEN {on} BEGIN {changed} END;
             CREATE TRIGGER sync_{n}_del AFTER DELETE ON {t} WHEN {on} BEGIN
               DELETE FROM sync_outbox WHERE entity = '{n}' AND key = OLD.{k};
               INSERT INTO sync_outbox (entity, key, field) VALUES ('{n}', OLD.{k}, '-');
             END;
            "
        );
    }
    conn.execute_batch(&sql)?;
    // una versione che sa sincronizzare tipi o campi nuovi rilegge i log degli altri: quello che
    // la versione di prima ha saltato perché non lo conosceva ora si applica
    let known = fingerprint();
    let before = state_get(conn, "known")?;
    if before.as_deref() != Some(known.as_str()) {
        reread(conn)?;
        // e manda quello che c'era già dei tipi e dei campi che prima non viaggiavano
        if state_get(conn, "record")?.as_deref() == Some("1") {
            // senza impronta (le versioni fino alla 0.2.16 non la scrivevano) di nuovo c'è solo la chat
            let legacy: String = fingerprint().split(';').filter(|p| !p.starts_with("chat:")).collect::<Vec<_>>().join(";");
            queue_new(conn, before.as_deref().unwrap_or(&legacy))?;
        }
        state_set(conn, "known", &known)?;
    }
    // la prima volta con questa versione si cercano le righe orfane (vedi `sweep`)
    if state_get(conn, "sweep")?.is_none() {
        state_set(conn, "sweep", "1")?;
    }
    Ok(())
}

/// Mette in coda tutte le righe dei tipi che `before` (l'impronta di prima) non sincronizzava, e
/// i campi nuovi di quelli che c'erano: partono al primo giro.
fn queue_new(conn: &Connection, before: &str) -> Result<()> {
    let old: HashMap<&str, Vec<&str>> =
        before.split(';').filter_map(|part| part.split_once(':')).map(|(name, fields)| (name, fields.split(',').collect())).collect();
    for e in ENTITIES {
        let (n, k, t) = (e.name, e.key, e.table);
        match old.get(n) {
            None => {
                conn.execute(&format!("INSERT OR IGNORE INTO sync_outbox (entity, key, field) SELECT '{n}', {k}, '*' FROM {t}"), [])?;
            }
            Some(fields) => {
                for f in e.tracked.iter().filter(|f| !fields.contains(f)) {
                    conn.execute(&format!("INSERT OR IGNORE INTO sync_outbox (entity, key, field) SELECT '{n}', {k}, '{f}' FROM {t}"), [])?;
                }
            }
        }
    }
    Ok(())
}

/// I tipi e i campi che questa versione sincronizza, in una riga: se cambiano, i log si rileggono.
fn fingerprint() -> String {
    ENTITIES.iter().map(|e| format!("{}:{}", e.name, e.fields.join(","))).collect::<Vec<_>>().join(";")
}

/// Fa rileggere da capo i log degli altri dispositivi. Rileggere è sicuro: ogni campo ha il suo
/// orologio, e una modifica più vecchia di quella che c'è non passa. Ricorda fin dove si era già
/// letto, perché le note rilette non diventino «versioni in conflitto».
pub(crate) fn reread(conn: &Connection) -> Result<()> {
    for (device, seq) in cursors(conn)? {
        let before: u64 = state_get(conn, &format!("replay:{device}"))?.and_then(|v| v.parse().ok()).unwrap_or(0);
        state_set(conn, &format!("replay:{device}"), &before.max(seq).to_string())?;
    }
    conn.execute("DELETE FROM sync_state WHERE key LIKE 'cursor:%'", [])?;
    // rileggendo si cercano anche le righe rimaste orfane
    state_set(conn, "sweep", "1")?;
    Ok(())
}

// ---------- righe orfane ----------

/// I dispositivi che hanno file nella cartella e le righe (tipo, chiave) che quei file nominano.
struct Named {
    devices: HashSet<String>,
    keys: HashSet<(String, String)>,
}

/// Se tocca cercare le righe orfane in questo giro. Servono tutti i file degli altri dispositivi,
/// letti da capo: se si era già letto qualcosa, si rilegge (è sicuro, vedi `reread`).
fn sweep_due(conn: &Connection) -> Result<bool> {
    if state_get(conn, "sweep")?.as_deref() != Some("1") {
        return Ok(false);
    }
    if cursors(conn)?.values().any(|seq| *seq > 0) {
        reread(conn)?;
    }
    Ok(true)
}

/// Le righe che nominano i file degli altri dispositivi letti in questo giro, da capo. `None` se
/// di un dispositivo non si sono letti tutti (iCloud non ha ancora scaricato un file, un buco
/// nella numerazione, un file che non si legge): senza tutti i file non si può dire che una riga
/// non è nominata. I file di questo Mac non servono: una riga con tutti gli orologi di altri
/// dispositivi è nominata nei loro.
fn named(dir: &Path, mine: &HashSet<String>, batches: &[Batch]) -> Result<Option<Named>> {
    let root = dir.join("log");
    let mut devices = HashSet::new();
    if root.is_dir() {
        for entry in std::fs::read_dir(&root)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if mine.contains(&name) || name.starts_with('.') || !entry.path().is_dir() {
                continue;
            }
            let top = std::fs::read_dir(entry.path())?.filter_map(|f| log_seq(f.ok()?.file_name().to_str()?)).max();
            // una cartella senza file (svuotata, o iCloud non li ha ancora elencati) non dice
            // niente: le righe di quel dispositivo restano
            let Some(top) = top else { continue };
            let read = batches.iter().filter(|b| b.device == name).map(|b| b.seq).max();
            if read < Some(top) {
                return Ok(None);
            }
            devices.insert(name);
        }
    }
    let keys = batches.iter().flat_map(|b| b.ops.iter().map(|op| (op.e.clone(), op.k.clone()))).collect();
    Ok(Some(Named { devices, keys }))
}

/// Toglie da questo Mac le righe arrivate da un file del log che non esiste più. Fino alla
/// 0.2.17 un Mac poteva riscrivere un file del log con lo stesso numero: chi aveva già letto la
/// prima versione teneva le righe che c'erano solo lì, e non riceveva la versione nuova né le
/// cancellazioni che seguivano. Una riga così ha tutti gli orologi di un altro dispositivo, che
/// ha i suoi file nella cartella, e nessun file la nomina. Si toglie solo qui, senza scriverlo
/// nel log: se l'altro Mac l'avesse ancora, la sua copia resta. Ritorna i meeting tolti.
fn sweep(db: &Db, mine: &HashSet<String>, named: &Named) -> Result<Vec<String>> {
    let Named { devices, keys } = named;
    let conn = db.conn();
    let rows: Vec<(String, String, String)> = {
        let mut stmt = conn.prepare(
            "SELECT entity, key, group_concat(DISTINCT substr(hlc, 21)) FROM sync_clock c
             WHERE NOT EXISTS (SELECT 1 FROM sync_outbox o WHERE o.entity = c.entity AND o.key = c.key)
             GROUP BY entity, key HAVING SUM(field = '-') = 0",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut orphans: Vec<(&Entity, String)> = Vec::new();
    for (name, key, writers) in rows {
        let Some(e) = entity(&name) else { continue };
        // scritta qui, o da un dispositivo di cui non ci sono i file: non si può giudicare
        if writers.split(',').any(|w| mine.contains(w) || !devices.contains(w)) || keys.contains(&(name.clone(), key.clone())) {
            continue;
        }
        // una nota blindata qui, o con segmenti o chat che non vengono da altri dispositivi
        // (scritti qui, o mai partiti), è di questo Mac
        if e.name == "meeting" {
            // `?2`: i dispositivi di questo database, tra virgole
            let ours = format!(",{},", mine.iter().map(String::as_str).collect::<Vec<_>>().join(","));
            let own: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM meetings WHERE id = ?1 AND privacy = 'hardened')
                     OR EXISTS(SELECT 1 FROM transcript_segments s WHERE s.meeting_id = ?1 AND NOT EXISTS
                          (SELECT 1 FROM sync_clock c WHERE c.entity = 'segment' AND c.key = s.uid
                             AND instr(?2, ',' || substr(c.hlc, 21) || ',') = 0))
                     OR EXISTS(SELECT 1 FROM chat_messages m WHERE m.scope = ?1 AND NOT EXISTS
                          (SELECT 1 FROM sync_clock c WHERE c.entity = 'chat' AND c.key = m.uid
                             AND instr(?2, ',' || substr(c.hlc, 21) || ',') = 0))",
                params![key, ours],
                |r| r.get(0),
            )?;
            if own {
                continue;
            }
        }
        if read_row(conn, e, &key)?.is_some() {
            orphans.push((e, key));
        }
    }
    if orphans.is_empty() {
        return Ok(Vec::new());
    }
    // prima le note (con i loro segmenti e le loro chat), poi il resto; i progetti e i gruppi alla fine
    orphans.sort_by_key(|(e, _)| match e.name {
        "meeting" => 0,
        "project" | "group" => 2,
        _ => 1,
    });
    let tx = conn.unchecked_transaction()?;
    let record = state_get(conn, "record")?.unwrap_or_else(|| "0".into());
    state_set(conn, "record", "0")?;
    let mut removed = Vec::new();
    let mut events = Vec::new();
    for (e, key) in &orphans {
        if read_row(conn, e, key)?.is_none() {
            clock_forget(conn, e.name, key, None)?;
            continue;
        }
        // un progetto o un gruppo che qualcosa usa ancora resta
        let used: bool = match e.name {
            "project" => conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM meetings WHERE project_id = ?1) OR EXISTS(SELECT 1 FROM projects WHERE parent_id = ?1)",
                [key],
                |r| r.get(0),
            )?,
            "group" => conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM meetings WHERE instr(group_ids, ?1) > 0) OR EXISTS(SELECT 1 FROM people_groups WHERE parent_id = ?1)",
                [key],
                |r| r.get(0),
            )?,
            _ => false,
        };
        if used {
            continue;
        }
        events.push(Event {
            at: now_ms(),
            kind: "orphan".into(),
            device: None,
            entity: e.name.into(),
            label: label(conn, e.name, key),
            fields: Vec::new(),
            outcome: "removed".into(),
        });
        if e.name == "meeting" {
            db.delete_meeting_rows(key)?;
            removed.push(key.clone());
        } else {
            conn.execute(&format!("DELETE FROM {} WHERE {} = ?1", e.table, e.key), [key])?;
        }
        clock_forget(conn, e.name, key, None)?;
    }
    state_set(conn, "record", &record)?;
    let n = events.len();
    let skip = n.saturating_sub(JOURNAL);
    journal(conn, events.into_iter().skip(skip).collect())?;
    tx.commit()?;
    log::info!("sync: tolte {n} righe orfane");
    Ok(removed)
}

// ---------- registro ----------

/// Quante voci tiene il registro del sync.
const JOURNAL: usize = 30;

/// Una voce del registro del sync: cosa è partito, cosa è arrivato e com'è andata. Sta nel
/// database del vault, come il resto dello stato del sync: non nel log su file e non nella
/// cartella di sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub at: i64,
    /// "sent", "received", "file-sent", "file-received", "error"
    pub kind: String,
    /// Il dispositivo da cui arriva una modifica ricevuta.
    #[serde(default)]
    pub device: Option<String>,
    /// "meeting", "segment", "person", "group", "project", "chat", "file"
    #[serde(default)]
    pub entity: String,
    /// Come la si riconosce: il titolo della nota, il nome della persona o del gruppo.
    #[serde(default)]
    pub label: String,
    /// I campi cambiati.
    #[serde(default)]
    pub fields: Vec<String>,
    /// Per le ricevute: "new", "applied", "conflict", "deleted", "already", "older", "missing",
    /// "unknown". Per gli invii: "new", "changed", "deleted". Per i file: "ok" o il motivo.
    #[serde(default)]
    pub outcome: String,
}

/// Le voci del registro, dalla più recente.
fn read_journal(conn: &Connection) -> Vec<Event> {
    state_get(conn, "journal").ok().flatten().and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

/// Aggiunge voci al registro (`events` in ordine di tempo), tenendo solo le ultime.
fn journal(conn: &Connection, events: Vec<Event>) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    let mut all = read_journal(conn);
    for e in events {
        all.insert(0, e);
    }
    all.truncate(JOURNAL);
    state_set(conn, "journal", &serde_json::to_string(&all)?)
}

/// Come si riconosce una riga nel registro: il titolo della nota (anche per i segmenti della
/// sua trascrizione), il nome di persona, gruppo o progetto.
fn label(conn: &Connection, entity: &str, key: &str) -> String {
    let one = |sql: &str| conn.query_row(sql, [key], |r| r.get::<_, String>(0)).optional().ok().flatten();
    let found = match entity {
        "meeting" => one("SELECT title FROM meetings WHERE id = ?1"),
        "segment" => one("SELECT m.title FROM transcript_segments s JOIN meetings m ON m.id = s.meeting_id WHERE s.uid = ?1"),
        "project" => one("SELECT name FROM projects WHERE id = ?1"),
        "group" => one("SELECT name FROM people_groups WHERE id = ?1"),
        "person" => Some(key.to_string()),
        // la chat di una nota ha il titolo della nota; quella di tutte le note si chiama «global»
        "chat" => one("SELECT CASE c.scope WHEN 'global' THEN 'global' ELSE COALESCE(m.title, c.scope) END
             FROM chat_messages c LEFT JOIN meetings m ON m.id = c.scope WHERE c.uid = ?1"),
        _ => None,
    };
    found.unwrap_or_else(|| key.chars().take(12).collect())
}

/// I campi di una modifica da mostrare: senza quelli che cambiano sempre insieme agli altri.
fn shown_fields(fields: impl Iterator<Item = String>) -> Vec<String> {
    fields.filter(|f| f != "updated_at" && f != "last_used_at").collect()
}

// ---------- stato e orologi ----------

fn state_get(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.query_row("SELECT value FROM sync_state WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn state_set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_state (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn clock_get(conn: &Connection, e: &str, key: &str, field: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT hlc FROM sync_clock WHERE entity = ?1 AND key = ?2 AND field = ?3", params![e, key, field], |r| r.get(0))
        .optional()?)
}

fn clock_set(conn: &Connection, e: &str, key: &str, field: &str, hlc: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_clock (entity, key, field, hlc) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(entity, key, field) DO UPDATE SET hlc = excluded.hlc",
        params![e, key, field, hlc],
    )?;
    Ok(())
}

fn clock_forget(conn: &Connection, e: &str, key: &str, field: Option<&str>) -> Result<()> {
    match field {
        Some(f) => conn.execute("DELETE FROM sync_clock WHERE entity = ?1 AND key = ?2 AND field = ?3", params![e, key, f])?,
        None => conn.execute("DELETE FROM sync_clock WHERE entity = ?1 AND key = ?2", params![e, key])?,
    };
    Ok(())
}

/// Orologio logico ibrido: il tempo del Mac, più un contatore per le modifiche nello stesso
/// millisecondo, più il dispositivo. Come testo si ordina come l'orologio.
struct Clock {
    ms: i64,
    n: u32,
    device: String,
}

fn parse_hlc(s: &str) -> Option<(i64, u32)> {
    let mut parts = s.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

impl Clock {
    fn load(conn: &Connection, device: &str) -> Result<Clock> {
        let (ms, n) = state_get(conn, "clock")?.as_deref().and_then(parse_hlc).unwrap_or((0, 0));
        Ok(Clock { ms, n, device: device.into() })
    }

    fn save(&self, conn: &Connection) -> Result<()> {
        state_set(conn, "clock", &format!("{}.{}", self.ms, self.n))
    }

    fn tick(&mut self) -> String {
        let now = now_ms();
        if now > self.ms {
            self.ms = now;
            self.n = 0;
        } else {
            self.n += 1;
        }
        format!("{:013}.{:05}.{}", self.ms, self.n, self.device)
    }

    /// Un orologio visto in una modifica di un altro dispositivo: il prossimo sarà dopo.
    fn observe(&mut self, hlc: &str) {
        if let Some(seen) = parse_hlc(hlc) {
            if seen > (self.ms, self.n) {
                (self.ms, self.n) = seen;
            }
        }
    }
}

// ---------- operazioni ----------

/// Una modifica come viaggia nel log.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Op {
    hlc: String,
    e: String,
    k: String,
    /// La riga è nuova (o rinata): ci sono tutte le colonne.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    new: bool,
    /// La riga è stata cancellata.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    del: bool,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    f: Map<String, Value>,
    /// Per note e note AI: l'orologio della versione da cui partiva la modifica.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    base: Map<String, Value>,
}

/// I file letti da un dispositivo: numero dell'ultimo, operazioni in ordine.
struct Batch {
    device: String,
    seq: u64,
    ops: Vec<Op>,
}

fn read_row(conn: &Connection, e: &Entity, key: &str) -> Result<Option<Map<String, Value>>> {
    let cols = e.fields.iter().map(|f| format!("'{f}', {f}")).collect::<Vec<_>>().join(", ");
    let sql = format!("SELECT json_object({cols}) FROM {} WHERE {} = ?1", e.table, e.key);
    let raw: Option<String> = conn.query_row(&sql, [key], |r| r.get(0)).optional()?;
    Ok(match raw {
        Some(raw) => Some(serde_json::from_str(&raw)?),
        None => None,
    })
}

fn sql_value(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(V::Integer).unwrap_or_else(|| V::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => V::Text(s.clone()),
        other => V::Text(other.to_string()),
    }
}

/// I meeting blindati, e i loro segmenti, non escono dal Mac.
fn shareable(conn: &Connection, e: &Entity, key: &str, row: &Map<String, Value>) -> Result<bool> {
    let hardened = Value::String(Privacy::Hardened.as_str().into());
    Ok(match e.name {
        "meeting" => row.get("privacy") != Some(&hardened),
        "segment" => {
            let meeting = row.get("meeting_id").and_then(Value::as_str).unwrap_or_default();
            let privacy: Option<String> =
                conn.query_row("SELECT privacy FROM meetings WHERE id = ?1", [meeting], |r| r.get(0)).optional()?;
            privacy.is_some_and(|p| p != Privacy::Hardened.as_str())
        }
        // la chat di una nota segue la nota; una conversazione che ha letto note blindate no
        "chat" => {
            // `private` non viaggia: si legge dalla riga
            let private: bool =
                conn.query_row("SELECT private FROM chat_messages WHERE uid = ?1", [key], |r| r.get(0)).optional()?.unwrap_or(true);
            let scope = row.get("scope").and_then(Value::as_str).unwrap_or_default();
            let meeting_ok = scope == "global" || {
                let privacy: Option<String> =
                    conn.query_row("SELECT privacy FROM meetings WHERE id = ?1", [scope], |r| r.get(0)).optional()?;
                privacy.is_some_and(|p| p != Privacy::Hardened.as_str())
            };
            !private && meeting_ok
        }
        // chi è già tenuto qui resta finché non compare fuori dalle note blindate: anche se
        // quelle note non ci sono più, il suo nome viene da lì
        "person" => match state_get(conn, &format!("held_person:{key}"))? {
            Some(_) => appears_outside_hardened(conn, key)?,
            None => !only_in_hardened(conn, key)?,
        },
        _ => true,
    })
}

/// In una nota non blindata o in un gruppo.
fn appears_outside_hardened(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM meetings m, json_each(m.attendees) j
                       WHERE lower(j.value) = lower(?1) AND m.privacy != 'hardened')
            OR EXISTS(SELECT 1 FROM people_groups g, json_each(g.members) j WHERE lower(j.value) = lower(?1))",
        [name],
        |r| r.get(0),
    )?)
}

/// Una persona che compare solo in note blindate, e in nessun gruppo: il suo nome (con email e
/// ruolo) direbbe già qualcosa di quelle note, quindi resta su questo Mac. Chi non è in nessuna
/// nota (aggiunto a mano, importato) viaggia.
fn only_in_hardened(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM meetings m, json_each(m.attendees) j WHERE lower(j.value) = lower(?1))
            AND NOT EXISTS(SELECT 1 FROM meetings m, json_each(m.attendees) j
                           WHERE lower(j.value) = lower(?1) AND m.privacy != 'hardened')
            AND NOT EXISTS(SELECT 1 FROM people_groups g, json_each(g.members) j WHERE lower(j.value) = lower(?1))",
        [name],
        |r| r.get(0),
    )?)
}

/// Le modifiche annotate diventano un file nuovo nel log di questo dispositivo. Ritorna
/// quante operazioni ha scritto. Se il file non si scrive, le annotazioni restano.
fn flush(conn: &Connection, device: &str, dir: &Path) -> Result<usize> {
    // le persone tenute qui perché erano solo in note blindate: se ora compaiono in una nota
    // normale o in un gruppo, partono. Chi non c'è più resta segnato: la sua cancellazione
    // non deve uscire (vedi sotto)
    let held: Vec<String> = {
        let mut stmt = conn.prepare("SELECT substr(key, 13) FROM sync_state WHERE key LIKE 'held_person:%'")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for name in held {
        let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM people WHERE name = ?1)", [&name], |r| r.get(0))?;
        if exists && appears_outside_hardened(conn, &name)? {
            conn.execute("DELETE FROM sync_state WHERE key = ?1", [format!("held_person:{name}")])?;
            conn.execute("INSERT OR IGNORE INTO sync_outbox (entity, key, field) VALUES ('person', ?1, '*')", [&name])?;
        }
    }
    let pending: Vec<(String, String, String)> = {
        let mut stmt =
            conn.prepare("SELECT entity, key, group_concat(field, ',') FROM sync_outbox GROUP BY entity, key ORDER BY entity, key")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    if pending.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    let mut clock = Clock::load(conn, device)?;
    let mut ops = Vec::new();
    // prima i progetti, poi le persone, i meeting e i segmenti: chi li legge li trova in ordine
    let order = |name: &str| ENTITIES.iter().position(|e| e.name == name).unwrap_or(usize::MAX);
    let mut pending = pending;
    pending.sort_by_key(|(e, _, _)| order(e));
    for (name, key, fields) in pending {
        let Some(e) = entity(&name) else { continue };
        let fields: HashSet<&str> = fields.split(',').collect();
        match read_row(conn, e, &key)? {
            None => {
                // una persona tenuta qui, cancellata, rinominata o unita a un'altra: gli altri Mac
                // non la conoscono, e la cancellazione direbbe il suo nome
                let held_person = format!("held_person:{key}");
                if e.name == "person" && state_get(conn, &held_person)?.is_some() {
                    conn.execute("DELETE FROM sync_state WHERE key = ?1", [&held_person])?;
                    let known: bool =
                        conn.query_row("SELECT EXISTS(SELECT 1 FROM sync_clock WHERE entity = 'person' AND key = ?1)", [&key], |r| {
                            r.get(0)
                        })?;
                    if !known {
                        continue;
                    }
                }
                let hlc = clock.tick();
                clock_forget(conn, e.name, &key, None)?;
                clock_set(conn, e.name, &key, "-", &hlc)?;
                ops.push(Op { hlc, e: name, k: key, del: true, ..Default::default() });
            }
            Some(row) => {
                let held = format!("held:{key}");
                if !shareable(conn, e, &key, &row)? {
                    // una nota blindata: quando torna condivisibile riparte tutta, con i suoi
                    // segmenti e le sue chat
                    if e.name == "meeting" {
                        state_set(conn, &held, "1")?;
                    }
                    if e.name == "person" {
                        state_set(conn, &format!("held_person:{key}"), "1")?;
                    }
                    continue;
                }
                let released = e.name == "meeting" && state_get(conn, &held)?.is_some();
                let new = released || fields.contains("*") || fields.contains("-");
                if let Some(op) = row_op(conn, e, &key, &row, &fields, new, &mut clock)? {
                    ops.push(op);
                }
                if released {
                    conn.execute("DELETE FROM sync_state WHERE key = ?1", [&held])?;
                    for (child, sql) in [
                        ("segment", "SELECT uid FROM transcript_segments WHERE meeting_id = ?1 ORDER BY start_ms"),
                        ("chat", "SELECT uid FROM chat_messages WHERE scope = ?1 ORDER BY created_at, id"),
                    ] {
                        let Some(ce) = entity(child) else { continue };
                        let keys: Vec<String> = {
                            let mut stmt = conn.prepare(sql)?;
                            let rows = stmt.query_map([&key], |r| r.get(0))?;
                            rows.collect::<rusqlite::Result<_>>()?
                        };
                        for k in keys {
                            let Some(row) = read_row(conn, ce, &k)? else { continue };
                            if shareable(conn, ce, &k, &row)? {
                                if let Some(op) = row_op(conn, ce, &k, &row, &HashSet::new(), true, &mut clock)? {
                                    ops.push(op);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    conn.execute("DELETE FROM sync_outbox", [])?;
    clock.save(conn)?;
    if !ops.is_empty() {
        let last = state_get(conn, "seq")?.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let seq = write_log(dir, device, last, &ops)?;
        state_set(conn, "seq", &seq.to_string())?;
        state_set(conn, &format!("wrote:{device}"), &seq.to_string())?;
        let at = now_ms();
        let events = ops
            .iter()
            .skip(ops.len().saturating_sub(JOURNAL))
            .map(|op| Event {
                at,
                kind: "sent".into(),
                device: None,
                entity: op.e.clone(),
                label: label(conn, &op.e, &op.k),
                fields: if op.new { Vec::new() } else { shown_fields(op.f.keys().cloned()) },
                outcome: (if op.del {
                    "deleted"
                } else if op.new {
                    "new"
                } else {
                    "changed"
                })
                .into(),
            })
            .collect();
        journal(conn, events)?;
    }
    tx.commit()?;
    Ok(ops.len())
}

/// Il numero di un file del log dal suo nome, anche quando iCloud ha lasciato solo il segnaposto
/// (`.0000000012.jsonl.icloud`) di un file non ancora scaricato.
/// I membri di un gruppo dopo una modifica arrivata da un altro Mac: quelli di qui (`ours`), senza
/// chi l'altro ha tolto e con chi ha aggiunto rispetto a `base`, la lista che conosceva. Liste
/// JSON di nomi, confrontati senza badare alle maiuscole.
fn merge_members(base: &str, theirs: &str, ours: &str) -> String {
    let parse = |s: &str| serde_json::from_str::<Vec<String>>(s).unwrap_or_default();
    let (base, theirs, ours) = (parse(base), parse(theirs), parse(ours));
    let has = |list: &[String], n: &str| list.iter().any(|m| crate::models::same_name(m, n));
    let mut out: Vec<String> = ours.into_iter().filter(|m| !(has(&base, m) && !has(&theirs, m))).collect();
    for m in theirs.iter().filter(|m| !has(&base, m)) {
        if !has(&out, m) {
            out.push(m.clone());
        }
    }
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
}

/// Se due liste di membri non hanno le stesse persone.
fn merge_differs(a: &str, b: &str) -> bool {
    let parse = |s: &str| {
        let mut v: Vec<String> = serde_json::from_str::<Vec<String>>(s).unwrap_or_default().iter().map(|m| m.to_lowercase()).collect();
        v.sort();
        v
    };
    parse(a) != parse(b)
}

/// L'operazione che porta una riga agli altri dispositivi: tutti i campi se è nuova (`new`), se
/// no quelli cambiati. Segna l'orologio di ogni campo.
fn row_op(
    conn: &Connection,
    e: &Entity,
    key: &str,
    row: &Map<String, Value>,
    fields: &HashSet<&str>,
    new: bool,
    clock: &mut Clock,
) -> Result<Option<Op>> {
    let hlc = clock.tick();
    let mut op = Op { hlc: hlc.clone(), e: e.name.into(), k: key.into(), new, ..Default::default() };
    for f in e.fields.iter().filter(|f| new || fields.contains(**f)) {
        if KEPT.contains(f) {
            let base = clock_get(conn, e.name, key, f)?;
            op.base.insert((*f).into(), base.map(Value::String).unwrap_or(Value::Null));
        }
        // i membri di un gruppo viaggiano con la lista che si conosceva prima: chi riceve unisce
        if e.name == "group" && *f == "members" {
            let shadow = format!("members:{key}");
            if let Some(before) = state_get(conn, &shadow)? {
                op.base.insert("members".into(), Value::String(before));
            }
            if let Some(Value::String(now)) = row.get("members") {
                state_set(conn, &shadow, now)?;
            }
        }
        op.f.insert((*f).into(), row.get(*f).cloned().unwrap_or(Value::Null));
        clock_set(conn, e.name, key, f, &hlc)?;
    }
    if new {
        clock_forget(conn, e.name, key, Some("-"))?;
    }
    Ok((!op.f.is_empty()).then_some(op))
}

fn log_seq(name: &str) -> Option<u64> {
    let name = name.strip_suffix(".icloud").and_then(|n| n.strip_prefix('.')).unwrap_or(name);
    name.strip_suffix(".jsonl")?.parse().ok()
}

/// Scrive le operazioni in un file nuovo del log e ritorna il suo numero: dopo `last` e dopo
/// tutti quelli che la cartella ha già. Un file del log non si riscrive mai: chi l'ha già letto
/// non lo rilegge, e quello che c'era nella versione nuova non gli arriverebbe più. Una cartella
/// ancora vuota (il sync acceso in una cartella nuova, un vault passato a un altro Mac) parte da
/// 1: chi legge comincia da lì.
fn write_log(dir: &Path, device: &str, last: u64, ops: &[Op]) -> Result<u64> {
    let folder = dir.join("log").join(device);
    std::fs::create_dir_all(&folder)?;
    let top = std::fs::read_dir(&folder)?.filter_map(|f| log_seq(f.ok()?.file_name().to_str()?)).max();
    let mut seq = top.map_or(0, |top| top.max(last)) + 1;
    let mut text = String::new();
    for op in ops {
        text += &serde_json::to_string(op)?;
        text.push('\n');
    }
    // nome temporaneo e poi il nome vero: chi legge non vede mai un file a metà
    let tmp = folder.join(format!(".{seq:010}.tmp"));
    std::fs::write(&tmp, text)?;
    let taken = |seq: u64| {
        let name = format!("{seq:010}.jsonl");
        folder.join(&name).exists() || folder.join(format!(".{name}.icloud")).exists()
    };
    while taken(seq) {
        seq += 1;
    }
    std::fs::rename(&tmp, folder.join(format!("{seq:010}.jsonl")))?;
    Ok(seq)
}

fn cursors(conn: &Connection) -> Result<HashMap<String, u64>> {
    let mut stmt = conn.prepare("SELECT key, value FROM sync_state WHERE key LIKE 'cursor:%'")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = HashMap::new();
    for row in rows {
        let (key, value) = row?;
        out.insert(key.trim_start_matches("cursor:").to_string(), value.parse().unwrap_or(0));
    }
    Ok(out)
}

/// I file degli altri dispositivi non ancora letti, senza buchi: se ne manca uno (non ancora
/// arrivato dal servizio di sync) ci si ferma lì e si riprova al giro dopo. La cartella di
/// `device` non si legge; per un dispositivo con cui questo database ha scritto prima (un vault
/// passato da un altro Mac, un Mac copiato) `cursors` parte già dopo quei file.
fn read_logs(dir: &Path, device: &str, cursors: &HashMap<String, u64>) -> Result<Vec<Batch>> {
    let root = dir.join("log");
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == device || name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        let mut seqs: Vec<u64> =
            std::fs::read_dir(entry.path())?.filter_map(|f| f.ok()?.file_name().to_str()?.strip_suffix(".jsonl")?.parse().ok()).collect();
        seqs.sort_unstable();
        let read = cursors.get(&name).copied().unwrap_or(0);
        // il più alto che la cartella elenca, anche se iCloud ne ha lasciato solo il segnaposto
        let top = std::fs::read_dir(entry.path())?.filter_map(|f| log_seq(f.ok()?.file_name().to_str()?)).max().unwrap_or(0);
        // un log che ricomincia (la cartella svuotata e il sync acceso di nuovo): si rilegge
        // da capo, è sicuro
        let first = if seqs.last().is_some_and(|top| *top < read) { 1 } else { read + 1 };
        // tutti i file ancora da scaricare si chiedono subito, non uno per giro: iCloud li
        // porta insieme e la lettura qui sotto non aspetta un file alla volta
        for path in to_fetch(&entry.path(), first) {
            request_download(&path);
        }
        let mut next = first;
        // perché ci si ferma prima dell'ultimo file, se ci si ferma
        let mut why: Option<String> = None;
        for seq in seqs.into_iter().filter(|s| *s >= first) {
            if seq != next {
                break;
            }
            // un file che non si legge (iCloud non riesce a scaricarlo) ferma solo il suo dispositivo
            let path = entry.path().join(format!("{seq:010}.jsonl"));
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) => {
                    // il tipo di errore, non il messaggio: non cita percorsi né testo
                    why = Some(match e.raw_os_error() {
                        Some(code) => format!("{:?}, errno {code}", e.kind()),
                        None => format!("{:?}", e.kind()),
                    });
                    request_download(&path);
                    break;
                }
            };
            let ops: Result<Vec<Op>, _> = text.lines().filter(|l| !l.trim().is_empty()).map(serde_json::from_str).collect();
            match ops {
                Ok(ops) => out.push(Batch { device: name.clone(), seq, ops }),
                Err(e) => {
                    // solo la posizione: il messaggio di serde può citare il testo di una nota
                    why = Some(format!("riga {}", e.line()));
                    break;
                }
            }
            next = seq + 1;
        }
        if next <= top && why.is_none() {
            // il prossimo non è ancora nella cartella, ma ce ne sono di successivi: iCloud non
            // consegna in ordine. Se c'è il segnaposto, gli si chiede di scaricarlo
            let path = entry.path().join(format!("{next:010}.jsonl"));
            request_download(&path);
            why = Some("manca".into());
        }
        waiting_set(&name, why.map(|why| (next, why)));
    }
    Ok(out)
}

/// I file del log da `first` in poi che iCloud non ha ancora scaricato: quelli di cui c'è solo
/// il segnaposto (`.0000000012.jsonl.icloud`) e quelli con il nome vero ma senza contenuto sul
/// disco. Ritorna il percorso con il nome vero, che è quello che iCloud vuole.
fn to_fetch(folder: &Path, first: u64) -> Vec<PathBuf> {
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<(u64, PathBuf)> = files
        .filter_map(|f| {
            let f = f.ok()?;
            let name = f.file_name().to_str()?.to_string();
            let seq = log_seq(&name).filter(|seq| *seq >= first)?;
            (name.ends_with(".icloud") || dataless(&f)).then(|| (seq, folder.join(format!("{seq:010}.jsonl"))))
        })
        .collect();
    out.sort_unstable();
    out.into_iter().map(|(_, path)| path).collect()
}

/// Un file che iCloud elenca con il suo nome ma di cui non tiene il contenuto sul disco.
#[cfg(target_os = "macos")]
fn dataless(file: &std::fs::DirEntry) -> bool {
    use std::os::macos::fs::MetadataExt;
    // SF_DATALESS, da <sys/stat.h>
    const DATALESS: u32 = 0x4000_0000;
    file.metadata().is_ok_and(|m| m.st_flags() & DATALESS != 0)
}

#[cfg(not(target_os = "macos"))]
fn dataless(_file: &std::fs::DirEntry) -> bool {
    false
}

/// Un file del log di un altro dispositivo che non si riesce a leggere, e da quando.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    /// Il numero del file che si aspetta.
    seq: u64,
    /// "manca" (nella cartella ci sono già i successivi), "riga N" (il file non è intero) o il
    /// tipo di errore di lettura.
    why: String,
    since: i64,
}

/// Cosa si sta aspettando, per dispositivo: lo mostra lo stato del sync.
static WAITING: std::sync::LazyLock<parking_lot::Mutex<HashMap<String, Waiting>>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

/// Segna (o toglie) l'attesa di un dispositivo. Nel log su file ci va una riga sola quando
/// cambia, non una a ogni giro.
fn waiting_set(device: &str, now: Option<(u64, String)>) {
    let mut waiting = WAITING.lock();
    match now {
        None => {
            if waiting.remove(device).is_some() {
                log::info!("sync: il file del log che mancava è arrivato");
            }
        }
        Some((seq, why)) => {
            if waiting.get(device).is_some_and(|w| w.seq == seq && w.why == why) {
                return;
            }
            log::warn!("sync: il file {seq} del log di un altro dispositivo non si legge ancora ({why}), riprovo a ogni giro");
            let since = waiting.get(device).filter(|w| w.seq == seq).map_or_else(now_ms, |w| w.since);
            waiting.insert(device.to_string(), Waiting { seq, why, since });
        }
    }
}

/// Chiede a iCloud di scaricare un file che ha lasciato solo come segnaposto. Per un file che
/// non sta in iCloud non fa niente.
#[cfg(target_os = "macos")]
fn request_download(path: &Path) {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    let Some(path) = path.to_str() else { return };
    objc2::rc::autoreleasepool(|_| {
        let path = objc2_foundation::NSString::from_str(path);
        // SAFETY: selettori di Foundation con gli argomenti che dichiarano; `error` può essere nullo
        unsafe {
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*path];
            let files: *mut AnyObject = msg_send![class!(NSFileManager), defaultManager];
            if url.is_null() || files.is_null() {
                return;
            }
            let _: bool = msg_send![files, startDownloadingUbiquitousItemAtURL: url, error: std::ptr::null_mut::<*mut AnyObject>()];
        }
    });
}

#[cfg(not(target_os = "macos"))]
fn request_download(_path: &Path) {}

/// I dispositivi con cui ha scritto questo database: questo, e quelli di prima se il vault è
/// passato da un altro Mac.
fn mine(conn: &Connection, device: &str) -> Result<HashSet<String>> {
    let mut out: HashSet<String> =
        state_get(conn, "devices")?.unwrap_or_default().split(',').filter(|d| !d.is_empty()).map(String::from).collect();
    if out.insert(device.to_string()) {
        let mut list: Vec<&String> = out.iter().collect();
        list.sort();
        state_set(conn, "devices", &list.iter().map(|d| d.as_str()).collect::<Vec<_>>().join(","))?;
    }
    Ok(out)
}

/// Applica le modifiche degli altri dispositivi, unite in ordine di orologio. Ritorna i
/// meeting toccati, da ricaricare nell'interfaccia.
fn apply(db: &Db, device: &str, batches: Vec<Batch>) -> Result<Vec<String>> {
    if batches.is_empty() {
        return Ok(Vec::new());
    }
    let conn = db.conn();
    let tx = conn.unchecked_transaction()?;
    let record = state_get(conn, "record")?.unwrap_or_else(|| "0".into());
    // le modifiche ricevute non tornano nel log
    state_set(conn, "record", "0")?;
    let mut clock = Clock::load(conn, device)?;
    // i file già letti prima di una rilettura: le loro note non diventano versioni in conflitto
    let mut ops: Vec<(&Op, bool)> = Vec::new();
    for b in &batches {
        let replayed: u64 = state_get(conn, &format!("replay:{}", b.device))?.and_then(|v| v.parse().ok()).unwrap_or(0);
        ops.extend(b.ops.iter().map(|op| (op, b.seq <= replayed)));
    }
    ops.sort_by(|a, b| a.0.hlc.cmp(&b.0.hlc));
    let device_of: HashMap<*const Op, &str> =
        batches.iter().flat_map(|b| b.ops.iter().map(move |op| (op as *const Op, b.device.as_str()))).collect();
    let mut touched = HashSet::new();
    let mut events: Vec<Event> = Vec::new();
    let recorded = ops.len().saturating_sub(JOURNAL);
    let at = now_ms();
    for (i, (op, replay)) in ops.into_iter().enumerate() {
        // un orologio che non si legge, o più di un giorno nel futuro (un Mac con la data
        // sbagliata): vincerebbe su tutto, e trascinerebbe avanti gli orologi di tutti
        let sane = op.hlc.len() > 20 && parse_hlc(&op.hlc).is_some_and(|(ms, _)| ms <= at + 86_400_000);
        // l'etichetta di una cancellazione si prende prima: dopo la nota non ha più un titolo
        let before = (i >= recorded && op.del).then(|| label(conn, &op.e, &op.k));
        let outcome = if !sane {
            "clock".to_string()
        } else {
            clock.observe(&op.hlc);
            match apply_op(db, op, replay, &mut touched) {
                Ok(o) => o.code().to_string(),
                Err(e) => {
                    log::warn!("sync: una modifica di tipo {} non si applica: {e}", op.e);
                    "error".to_string()
                }
            }
        };
        if i >= recorded {
            events.push(Event {
                at,
                kind: "received".into(),
                device: device_of.get(&(op as *const Op)).map(|d| d.to_string()),
                entity: op.e.clone(),
                label: before.unwrap_or_else(|| label(conn, &op.e, &op.k)),
                fields: if op.new || op.del { Vec::new() } else { shown_fields(op.f.keys().cloned()) },
                outcome,
            });
        }
    }
    journal(conn, events)?;
    for b in &batches {
        state_set(conn, &format!("cursor:{}", b.device), &b.seq.to_string())?;
    }
    clock.save(conn)?;
    state_set(conn, "record", &record)?;
    for id in &touched {
        db.reindex(id)?;
    }
    tx.commit()?;
    let mut touched: Vec<String> = touched.into_iter().collect();
    touched.sort();
    Ok(touched)
}

/// I meeting di un progetto, o quello di un segmento: cambiano anche loro nella ricerca.
fn meetings_of(conn: &Connection, e: &Entity, key: &str) -> Result<Vec<String>> {
    let sql = match e.name {
        "meeting" => return Ok(vec![key.to_string()]),
        "segment" => "SELECT meeting_id FROM transcript_segments WHERE uid = ?1",
        "project" => "SELECT id FROM meetings WHERE project_id = ?1",
        // la chat globale non è di una nota: l'interfaccia la riconosce da «chat:global»
        "chat" => "SELECT CASE scope WHEN 'global' THEN 'chat:global' ELSE scope END FROM chat_messages WHERE uid = ?1",
        _ => return Ok(Vec::new()),
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([key], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Come è andata una modifica ricevuta, per il registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Una riga nuova.
    New,
    /// Almeno un campo è cambiato.
    Applied,
    /// Una nota cambiata anche qui: la versione rimasta indietro è tenuta da parte.
    Conflict,
    Deleted,
    /// Tutti i campi erano già così (la stessa modifica letta di nuovo).
    Already,
    /// Qui c'è già una modifica più recente.
    Older,
    /// La riga qui non c'è (cancellata, o ne manca l'inizio).
    Missing,
    /// Un tipo che questa versione non conosce: viene da una versione più nuova.
    Unknown,
    /// Una nota blindata qui (o un suo segmento, una sua chat): non cambia da fuori.
    Private,
}

impl Outcome {
    fn code(self) -> &'static str {
        match self {
            Outcome::New => "new",
            Outcome::Applied => "applied",
            Outcome::Conflict => "conflict",
            Outcome::Deleted => "deleted",
            Outcome::Already => "already",
            Outcome::Older => "older",
            Outcome::Missing => "missing",
            Outcome::Unknown => "unknown",
            Outcome::Private => "private",
        }
    }
}

fn apply_op(db: &Db, op: &Op, replay: bool, touched: &mut HashSet<String>) -> Result<Outcome> {
    let conn = db.conn();
    // un tipo che questa versione non conosce: viene da una versione più nuova
    let Some(e) = entity(&op.e) else {
        return Ok(Outcome::Unknown);
    };
    // una nota blindata qui resta com'è: né le modifiche né la privacy di un altro Mac la toccano
    let meeting: Option<String> = match e.name {
        "meeting" => Some(op.k.clone()),
        "segment" => conn
            .query_row("SELECT meeting_id FROM transcript_segments WHERE uid = ?1", [&op.k], |r| r.get(0))
            .optional()?
            .or_else(|| op.f.get("meeting_id").and_then(Value::as_str).map(String::from)),
        "chat" => conn
            .query_row("SELECT scope FROM chat_messages WHERE uid = ?1", [&op.k], |r| r.get(0))
            .optional()?
            .or_else(|| op.f.get("scope").and_then(Value::as_str).map(String::from)),
        _ => None,
    };
    if let Some(meeting) = meeting {
        let hardened: bool =
            conn.query_row("SELECT EXISTS(SELECT 1 FROM meetings WHERE id = ?1 AND privacy = 'hardened')", [&meeting], |r| r.get(0))?;
        if hardened {
            return Ok(Outcome::Private);
        }
    }
    let tomb = clock_get(conn, e.name, &op.k, "-")?;
    if tomb.as_deref().is_some_and(|t| t >= op.hlc.as_str()) {
        return Ok(Outcome::Older);
    }
    if op.del && e.name == "person" {
        // «anna» rinominata «Anna»: la cancellazione del nome vecchio troverebbe (senza badare
        // alle maiuscole) la riga nuova
        let found: Option<String> = conn.query_row("SELECT name FROM people WHERE name = ?1", [&op.k], |r| r.get(0)).optional()?;
        if found.is_some_and(|n| n != op.k) {
            return Ok(Outcome::Older);
        }
    }
    if op.del {
        // scritta dopo la cancellazione (una persona tolta e poi aggiunta di nuovo con lo stesso
        // nome): la riga resta
        let newer: Option<String> = conn
            .query_row("SELECT MAX(hlc) FROM sync_clock WHERE entity = ?1 AND key = ?2 AND field != '-'", params![e.name, op.k], |r| {
                r.get(0)
            })
            .optional()?
            .flatten();
        if newer.as_deref().is_some_and(|n| n > op.hlc.as_str()) {
            return Ok(Outcome::Older);
        }
        touched.extend(meetings_of(conn, e, &op.k)?);
        if e.name == "meeting" {
            db.delete_meeting_rows(&op.k)?;
        } else {
            conn.execute(&format!("DELETE FROM {} WHERE {} = ?1", e.table, e.key), [&op.k])?;
        }
        clock_forget(conn, e.name, &op.k, None)?;
        clock_set(conn, e.name, &op.k, "-", &op.hlc)?;
        return Ok(Outcome::Deleted);
    }

    let mut outcome = Outcome::Already;
    // un numero o un orario che non è un numero (un file del log rovinato) diventa vuoto
    let numeric = |f: &str| f.ends_with("_at") || f.ends_with("_ms");
    let mut fields: Map<String, Value> =
        op.f.iter()
            .filter(|(f, _)| e.fields.contains(&f.as_str()))
            .map(|(f, v)| {
                let v = if numeric(f) && !(v.is_number() || v.is_null()) { Value::Null } else { v.clone() };
                (f.clone(), v)
            })
            .collect();
    match read_row(conn, e, &op.k)? {
        None => {
            // una modifica di una riga che qui non c'è (cancellata, o di cui manca l'inizio)
            if !op.new {
                return Ok(Outcome::Missing);
            }
            if e.name == "chat" {
                let scope = fields.get("scope").and_then(Value::as_str).unwrap_or_default();
                let exists: bool =
                    scope == "global" || conn.query_row("SELECT EXISTS(SELECT 1 FROM meetings WHERE id = ?1)", [scope], |r| r.get(0))?;
                if !exists {
                    return Ok(Outcome::Missing);
                }
            }
            if e.name == "segment" {
                let meeting = fields.get("meeting_id").and_then(Value::as_str).unwrap_or_default();
                let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM meetings WHERE id = ?1)", [meeting], |r| r.get(0))?;
                if !exists {
                    return Ok(Outcome::Missing);
                }
            }
            outcome = Outcome::New;
            for (f, v) in fields.iter_mut() {
                *v = fit(db, e, &op.k, f, v.clone(), touched)?;
            }
            let cols: Vec<&str> = std::iter::once(e.key).chain(fields.keys().map(String::as_str)).collect();
            let marks = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
            let mut values = vec![rusqlite::types::Value::Text(op.k.clone())];
            values.extend(fields.values().map(sql_value));
            conn.execute(&format!("INSERT INTO {} ({}) VALUES ({marks})", e.table, cols.join(", ")), rusqlite::params_from_iter(values))?;
            for f in fields.keys() {
                clock_set(conn, e.name, &op.k, f, &op.hlc)?;
            }
            if let (true, Some(Value::String(members))) = (e.name == "group", fields.get("members")) {
                state_set(conn, &format!("members:{}", op.k), members)?;
            }
            clock_forget(conn, e.name, &op.k, Some("-"))?;
        }
        Some(current) => {
            for (f, value) in fields {
                let local = clock_get(conn, e.name, &op.k, &f)?;
                if local.as_deref() == Some(op.hlc.as_str()) {
                    continue; // già applicata
                }
                if outcome == Outcome::Already {
                    outcome = Outcome::Older;
                }
                let remote_wins = local.as_deref().is_none_or(|l| op.hlc.as_str() > l);
                // i membri di un gruppo si uniscono: chi l'altro Mac ha aggiunto o tolto rispetto
                // a quello che sapeva (`base`) cambia anche qui, insieme a quello cambiato qui
                if e.name == "group" && f == "members" {
                    if let (Some(Value::String(base)), Value::String(theirs), Some(Value::String(ours))) =
                        (op.base.get("members"), &value, current.get("members"))
                    {
                        let merged = merge_members(base, theirs, ours);
                        if &merged != ours {
                            conn.execute("UPDATE people_groups SET members = ?1 WHERE id = ?2", params![merged, op.k])?;
                            outcome = Outcome::Applied;
                        }
                        if remote_wins {
                            clock_set(conn, e.name, &op.k, &f, &op.hlc)?;
                        }
                        // quello che l'altro Mac sa ora: la base della prossima modifica che parte da qui
                        state_set(conn, &format!("members:{}", op.k), theirs)?;
                        // il risultato è diverso da quello che ha mandato: riparte, e tutti finiscono uguali
                        if merge_differs(&merged, theirs) {
                            conn.execute(
                                "INSERT OR IGNORE INTO sync_outbox (entity, key, field) VALUES ('group', ?1, 'members')",
                                [&op.k],
                            )?;
                        }
                        continue;
                    }
                }
                if e.name == "meeting" && KEPT.contains(&f.as_str()) {
                    let base = op.base.get(&f).and_then(Value::as_str);
                    // rileggendo, una modifica vecchia non è concorrente: è solo già superata
                    let concurrent = !replay && local.is_some() && local.as_deref() != base;
                    if concurrent && current.get(&f) != Some(&value) {
                        // la versione che resta indietro si tiene da parte
                        let (lost, hlc) =
                            if remote_wins { (current.get(&f), local.clone().unwrap_or_default()) } else { (Some(&value), op.hlc.clone()) };
                        if let Some(Value::String(text)) = lost {
                            if !text.trim().is_empty() {
                                conn.execute(
                                    "INSERT INTO sync_conflicts (meeting_id, field, value, hlc, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                                    params![op.k, f, text, hlc, now_ms()],
                                )?;
                                outcome = Outcome::Conflict;
                            }
                        }
                    }
                }
                if !remote_wins {
                    continue;
                }
                let value = fit(db, e, &op.k, &f, value, touched)?;
                conn.execute(&format!("UPDATE {} SET {f} = ?1 WHERE {} = ?2", e.table, e.key), params![sql_value(&value), op.k])?;
                clock_set(conn, e.name, &op.k, &f, &op.hlc)?;
                if outcome != Outcome::Conflict {
                    outcome = Outcome::Applied;
                }
            }
        }
    }
    touched.extend(meetings_of(conn, e, &op.k)?);
    Ok(outcome)
}

/// Adatta un valore ricevuto ai vincoli del database: un progetto che qui non c'è più, un
/// nome di progetto già preso, un progetto che finirebbe dentro sé stesso.
fn fit(db: &Db, e: &Entity, key: &str, field: &str, value: Value, touched: &mut HashSet<String>) -> Result<Value> {
    let conn = db.conn();
    match (e.name, field, &value) {
        ("meeting", "project_id", Value::String(project)) => {
            let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)", [project], |r| r.get(0))?;
            Ok(if exists { value } else { Value::Null })
        }
        ("project", "parent_id", Value::String(parent)) => {
            // dentro sé stesso o dentro un suo sotto-progetto (spostati insieme su due Mac): resta
            // di primo livello. Un genitore che qui non c'è ancora va bene: arriverà.
            let cycle = db.project_branch(key)?.iter().any(|p| p == parent);
            Ok(if cycle { Value::Null } else { value })
        }
        ("project", "name", Value::String(name)) => {
            let other: Option<String> =
                conn.query_row("SELECT id FROM projects WHERE name = ?1 AND id != ?2", params![name, key], |r| r.get(0)).optional()?;
            let Some(other) = other else { return Ok(value) };
            // due progetti con lo stesso nome creati su due Mac: il nome resta a quello con
            // l'id minore, l'altro prende un numero. Uguale su ogni dispositivo.
            if key < other.as_str() {
                let free = free_name(conn, name)?;
                conn.execute("UPDATE projects SET name = ?1 WHERE id = ?2", params![free, other])?;
                touched.extend(meetings_of(conn, e, &other)?);
                Ok(value)
            } else {
                Ok(Value::String(free_name(conn, name)?))
            }
        }
        ("group", "parent_id", Value::String(parent)) => {
            // come i progetti: un gruppo dentro sé stesso (spostati insieme su due Mac) resta in cima
            let cycle = db.group_branch(key)?.iter().any(|g| g == parent);
            Ok(if cycle { Value::Null } else { value })
        }
        ("group", "name", Value::String(name)) => {
            let other: Option<String> =
                conn.query_row("SELECT id FROM people_groups WHERE name = ?1 AND id != ?2", params![name, key], |r| r.get(0)).optional()?;
            let Some(other) = other else { return Ok(value) };
            // due gruppi con lo stesso nome creati su due Mac: come i progetti
            if key < other.as_str() {
                let free = free_group_name(conn, name)?;
                conn.execute("UPDATE people_groups SET name = ?1 WHERE id = ?2", params![free, other])?;
                Ok(value)
            } else {
                Ok(Value::String(free_group_name(conn, name)?))
            }
        }
        _ => Ok(value),
    }
}

fn free_group_name(conn: &Connection, name: &str) -> Result<String> {
    for n in 2.. {
        let candidate = format!("{name} ({n})");
        let taken: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM people_groups WHERE name = ?1)", [&candidate], |r| r.get(0))?;
        if !taken {
            return Ok(candidate);
        }
    }
    unreachable!()
}

fn free_name(conn: &Connection, name: &str) -> Result<String> {
    for n in 2.. {
        let candidate = format!("{name} ({n})");
        let taken: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM projects WHERE name = ?1)", [&candidate], |r| r.get(0))?;
        if !taken {
            return Ok(candidate);
        }
    }
    unreachable!()
}

// ---------- attivare, spegnere, girare ----------

#[derive(Serialize, Deserialize)]
struct Marker {
    format: u32,
    vault: String,
}

/// Attiva il sync di un vault in una cartella: vuota, oppure quella in cui un altro Mac
/// sincronizza già lo stesso vault. Tutto quello che il vault contiene parte nel primo giro.
pub(crate) fn enable(db: &Db, dir: &Path) -> Result<()> {
    let conn = db.conn();
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(crate::tra!("Quella cartella non c'è più. Scegline un'altra.", "That folder no longer exists. Choose another one."));
    }
    let uid = state_get(conn, "vault_uid")?;
    let marker = dir.join(MARKER);
    if marker.is_file() {
        let found: Marker = serde_json::from_str(&std::fs::read_to_string(&marker)?)?;
        match uid {
            Some(uid) if uid != found.vault => {
                return Err(crate::tra!(
                    "In quella cartella si sincronizza un altro vault. Scegline una vuota.",
                    "Another vault syncs in that folder. Choose an empty one."
                ))
            }
            Some(_) => {}
            None => state_set(conn, "vault_uid", &found.vault)?,
        }
    } else {
        let busy = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).any(|e| !e.file_name().to_string_lossy().starts_with('.'));
        if busy {
            return Err(crate::tra!(
                "Scegli una cartella vuota, oppure quella in cui un altro Mac sincronizza già questo vault.",
                "Choose an empty folder, or the one where another Mac already syncs this vault."
            ));
        }
        let uid = uid.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        std::fs::write(&marker, serde_json::to_string_pretty(&Marker { format: 1, vault: uid.clone() })?)?;
        state_set(conn, "vault_uid", &uid)?;
    }
    let tx = conn.unchecked_transaction()?;
    state_set(conn, "record", "1")?;
    // il primo giro legge prima cosa hanno gli altri: se il sync era già stato acceso, quello
    // che è cambiato altrove nel frattempo non viene coperto da questa copia
    state_set(conn, "pull_first", "1")?;
    for e in ENTITIES {
        conn.execute(
            &format!("INSERT OR IGNORE INTO sync_outbox (entity, key, field) SELECT '{}', {}, '*' FROM {}", e.name, e.key, e.table),
            [],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn disable(db: &Db) -> Result<()> {
    let conn = db.conn();
    state_set(conn, "record", "0")?;
    conn.execute("DELETE FROM sync_outbox", [])?;
    Ok(())
}

// ---------- allegati ----------

/// Gli allegati citati dalle note, nome del file → meeting che lo citano: quelli che possono
/// uscire dal Mac (gli allegati di una nota blindata restano qui) e tutti. Si leggono solo le
/// note che citano un allegato.
type Refs = HashMap<String, Vec<String>>;
fn attachment_refs(conn: &Connection) -> Result<(Refs, Refs)> {
    let (mut shared, mut all) = (Refs::new(), Refs::new());
    let mut stmt = conn.prepare(
        "SELECT id, notes_md, enhanced_md, privacy FROM meetings
         WHERE instr(notes_md, 'attachments/') > 0 OR instr(COALESCE(enhanced_md, ''), 'attachments/') > 0",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?;
    for row in rows {
        let (id, notes, enhanced, privacy) = row?;
        let hardened = privacy == Privacy::Hardened.as_str();
        let text = format!("{notes}\n{}", enhanced.unwrap_or_default());
        for path in crate::attachments::referenced(&text) {
            let name = path.trim_start_matches("attachments/").to_string();
            // come `attachments::resolve`: niente nomi nascosti né percorsi
            if name.starts_with('.') || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
                continue;
            }
            for (refs, take) in [(&mut all, true), (&mut shared, !hardened)] {
                if take {
                    let ids = refs.entry(name.clone()).or_default();
                    if !ids.contains(&id) {
                        ids.push(id.clone());
                    }
                }
            }
        }
    }
    Ok((shared, all))
}

/// Copia un file passando da un nome temporaneo nella stessa cartella: chi legge (o il servizio
/// di sync) non trova mai un file a metà.
fn copy_whole(from: &Path, to: &Path, device: &str) -> Result<()> {
    let parent = to.parent().ok_or_else(|| anyhow::anyhow!("percorso senza cartella"))?;
    std::fs::create_dir_all(parent)?;
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = parent.join(format!(".{name}.{device}.tmp"));
    std::fs::copy(from, &tmp)?;
    std::fs::rename(&tmp, to)?;
    Ok(())
}

/// Gli allegati di questo Mac che la cartella non ha ancora partono; quelli citati da una nota
/// che qui mancano arrivano. Si fa senza tenere il database: con iCloud leggere un file può
/// voler dire aspettare che si scarichi. Un file che non si copia non ferma gli altri. Ritorna
/// i meeting che hanno ricevuto un allegato, da ridisegnare.
/// Gli allegati che ci sono già sia nel vault sia nella cartella di sync.
static SETTLED: std::sync::LazyLock<parking_lot::Mutex<HashSet<PathBuf>>> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(HashSet::new()));

fn sync_files(
    dir: &Path,
    vault_dir: &Path,
    device: &str,
    outgoing: &HashMap<String, Vec<String>>,
    wanted: &HashMap<String, Vec<String>>,
) -> (Vec<String>, Vec<Event>) {
    let mut events: Vec<Event> = Vec::new();
    let file_event = |kind: &str, name: &str, outcome: String| Event {
        at: now_ms(),
        kind: kind.into(),
        device: None,
        entity: "file".into(),
        label: name.into(),
        fields: Vec::new(),
        outcome,
    };
    let local = vault_dir.join("attachments");
    let remote = dir.join(FILES);
    // un allegato non cambia mai: quando c'è da tutte e due le parti non si guarda più
    let mut settled = SETTLED.lock();
    for name in outgoing.keys() {
        let (from, to) = (local.join(name), remote.join(name));
        if settled.contains(&to) {
            continue;
        }
        if to.exists() {
            if from.is_file() {
                settled.insert(to);
            }
            continue;
        }
        let fits = std::fs::metadata(&from).is_ok_and(|m| m.is_file() && m.len() <= crate::attachments::MAX_BYTES);
        if fits {
            match copy_whole(&from, &to, device) {
                Ok(()) => events.push(file_event("file-sent", name, "ok".into())),
                Err(e) => {
                    log::warn!("sync: allegato non inviato: {e}");
                    events.push(file_event("file-sent", name, e.to_string()));
                }
            }
        }
    }
    let mut touched: Vec<String> = Vec::new();
    for (name, ids) in wanted {
        let (from, to) = (remote.join(name), local.join(name));
        if settled.contains(&from) || to.exists() || !from.is_file() {
            continue;
        }
        // come quelli che partono: un file troppo grande nella cartella non entra
        if std::fs::metadata(&from).is_ok_and(|m| m.len() > crate::attachments::MAX_BYTES) {
            continue;
        }
        match copy_whole(&from, &to, device) {
            Ok(()) => {
                for id in ids {
                    if !touched.contains(id) {
                        touched.push(id.clone());
                    }
                }
                events.push(file_event("file-received", name, "ok".into()));
            }
            Err(e) => {
                log::warn!("sync: allegato non ricevuto: {e}");
                events.push(file_event("file-received", name, e.to_string()));
            }
        }
    }
    (touched, events)
}

/// Toglie dalla cartella di sync un allegato che nessuna nota cita più. Gli altri Mac che lo
/// hanno già ricevuto tengono la loro copia.
pub fn remove_file(dir: &Path, rel: &str) {
    let name = rel.trim_start_matches("attachments/");
    if name.is_empty() || name.starts_with('.') || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return;
    }
    let file = dir.join(FILES).join(name);
    SETTLED.lock().remove(&file);
    match std::fs::remove_file(&file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::warn!("sync: allegato non tolto dalla cartella: {e}"),
        _ => {}
    }
}

/// Un giro completo, con il database in mano: per i test.
#[cfg(test)]
fn sync_once(db: &Db, device: &str, dir: &Path) -> Result<Vec<String>> {
    let plan = begin(db.conn(), device, dir, true)?;
    let batches = read_logs(dir, device, &plan.seen)?;
    let named = if plan.sweep { named(dir, &plan.mine, &batches)? } else { None };
    finish(db, device, dir, &plan, batches, named)
}

/// Quello che un giro sa prima di leggere i file degli altri.
struct Plan {
    /// Fin dove si era letto, per dispositivo.
    seen: HashMap<String, u64>,
    /// I dispositivi con cui ha scritto questo database.
    mine: HashSet<String>,
    /// Se cercare le righe orfane (vedi `sweep`).
    sweep: bool,
    /// Il sync appena acceso: prima si legge cosa hanno gli altri, poi si scrive.
    pull_first: bool,
    /// Se le modifiche di questo Mac si scrivono in questo giro, o aspettano una pausa (vedi `due`).
    write: bool,
}

/// La prima parte di un giro, con il database: annota quello che parte e dice da dove leggere.
/// Appena acceso il sync non scrive niente: le righe di questo Mac, magari vecchie, avrebbero
/// orologi nuovi e vincerebbero su quelle più recenti degli altri.
fn begin(conn: &Connection, device: &str, dir: &Path, write: bool) -> Result<Plan> {
    let pull_first = state_get(conn, "pull_first")?.as_deref() == Some("1");
    if !pull_first && write {
        flush(conn, device, dir)?;
    }
    let sweep = sweep_due(conn)?;
    let mut seen = cursors(conn)?;
    // i file scritti da questo database con un altro id ci sono già qui: si legge da dopo
    let wrote: Vec<(String, String)> = {
        let mut stmt = conn.prepare("SELECT substr(key, 7), value FROM sync_state WHERE key LIKE 'wrote:%'")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (other, seq) in wrote {
        let seq: u64 = seq.parse().unwrap_or(0);
        if other != device && seen.get(&other).is_none_or(|s| *s < seq) {
            seen.insert(other, seq);
        }
    }
    Ok(Plan { seen, mine: mine(conn, device)?, sweep, pull_first, write })
}

/// La seconda parte, di nuovo con il database: applica quello che è arrivato, toglie le righe
/// orfane, scrive quello che è cambiato qui intanto. Ritorna i meeting toccati.
fn finish(db: &Db, device: &str, dir: &Path, plan: &Plan, batches: Vec<Batch>, named: Option<Named>) -> Result<Vec<String>> {
    // quello che si è scritto qui mentre si leggevano i file parte prima: è più recente. Anche
    // quello che aspettava una pausa, se arriva qualcosa: una modifica di qui senza orologio
    // verrebbe coperta da quella ricevuta, senza neanche finire tra le versioni tenute da parte
    if !plan.pull_first && (plan.write || !batches.is_empty()) {
        flush(db.conn(), device, dir)?;
    }
    let mut touched = apply(db, device, batches)?;
    if plan.sweep {
        // senza tutti i file si rinuncia: rileggere da capo a ogni giro costa troppo, e
        // «Rileggi i log» ci riprova
        if let Some(named) = named {
            touched.extend(sweep(db, &plan.mine, &named)?);
        }
        state_set(db.conn(), "sweep", "0")?;
    }
    if plan.pull_first {
        flush(db.conn(), device, dir)?;
        state_set(db.conn(), "pull_first", "0")?;
    }
    Ok(touched)
}

/// L'id di questo Mac nel log. Sta nel database dell'app, non nel vault: un vault su un disco
/// esterno può passare da un Mac all'altro.
pub(crate) fn device_id(main: &Db) -> Result<String> {
    if let Some(id) = main.setting("device_id")? {
        // il database copiato su un altro Mac (Migrazione Assistita, un backup ripristinato) porta
        // con sé l'id: due Mac con lo stesso id scriverebbero nella stessa cartella del log e non
        // si leggerebbero mai. Legato al Mac, l'id cambia quando cambia il Mac.
        match (hardware_uuid(), main.setting("device_hw")?) {
            (Some(hw), Some(saved)) if hw != saved => {}
            (Some(hw), None) => {
                main.set_setting("device_hw", hw)?;
                return Ok(id);
            }
            _ => return Ok(id),
        }
    }
    if let Some(hw) = hardware_uuid() {
        main.set_setting("device_hw", hw)?;
    }
    let id: String = uuid::Uuid::new_v4().simple().to_string().chars().take(12).collect();
    main.set_setting("device_id", &id)?;
    Ok(id)
}

/// L'identificativo hardware di questo Mac (`IOPlatformUUID`), letto una volta. Resta nel
/// database dell'app: serve solo a capire se il database è passato su un altro Mac.
fn hardware_uuid() -> Option<&'static str> {
    static HW: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HW.get_or_init(|| {
        if cfg!(test) {
            return None;
        }
        let out = std::process::Command::new("/usr/sbin/ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().find(|l| l.contains("IOPlatformUUID"))?;
        line.split('"').nth(3).map(str::to_string)
    })
    .as_deref()
}

/// Un giro alla volta, anche se "Sincronizza ora" arriva mentre gira quello automatico.
static TURN: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Da quando le modifiche di questo Mac aspettano di essere scritte.
struct Hold {
    vault: String,
    /// `total_changes` del database alla fine dell'ultimo giro: se è cambiato, qualcuno ha scritto.
    changes: u64,
    last_change: std::time::Instant,
    pending_since: Option<std::time::Instant>,
}

static HOLD: parking_lot::Mutex<Option<Hold>> = parking_lot::Mutex::new(None);

/// Se è il momento di scrivere le modifiche di questo Mac: quando non si scrive più da `QUIET`,
/// o quando la più vecchia aspetta da `MAX_WAIT`. Il primo giro dopo l'avvio, o dopo aver
/// cambiato vault, scrive subito quello che era rimasto.
fn due(conn: &Connection, vault: &str) -> Result<bool> {
    let pending: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM sync_outbox)", [], |r| r.get(0))?;
    let changes = conn.total_changes();
    let now = std::time::Instant::now();
    let mut hold = HOLD.lock();
    let Some(h) = hold.as_mut().filter(|h| h.vault == vault) else {
        *hold = Some(Hold { vault: vault.into(), changes, last_change: now, pending_since: None });
        return Ok(true);
    };
    if h.changes != changes {
        h.changes = changes;
        h.last_change = now;
    }
    if !pending {
        h.pending_since = None;
        return Ok(true);
    }
    let since = *h.pending_since.get_or_insert(now);
    Ok(wait_over(now - h.last_change, now - since))
}

/// La regola di `due`: da quanto non si scrive, da quanto aspetta la modifica più vecchia.
fn wait_over(quiet: Duration, waited: Duration) -> bool {
    quiet >= QUIET || waited >= MAX_WAIT
}

/// Alla fine di un giro: quello che il sync stesso ha scritto nel database non conta come
/// una modifica dell'utente.
fn settle(conn: &Connection, vault: &str) {
    if let Some(h) = HOLD.lock().as_mut().filter(|h| h.vault == vault) {
        h.changes = conn.total_changes();
    }
}

/// Scrive le modifiche di questo Mac e applica quelle degli altri. I file si leggono senza
/// tenere il database: con iCloud la lettura può aspettare lo scaricamento. Con `force` le
/// modifiche di qui partono subito, senza aspettare una pausa. `None` se il vault aperto non
/// si sincronizza.
pub(crate) fn turn(state: &AppState, force: bool) -> Result<Option<Vec<String>>> {
    let _turn = TURN.lock();
    let (vault_id, min, vault_dir) = {
        let v = state.vault.read();
        (v.id.clone(), v.min_privacy, v.dir.clone())
    };
    // un vault diventato blindato dopo aver acceso il sync non manda più niente
    if min == Privacy::Hardened {
        return Ok(None);
    }
    let (dir, device) = {
        let main = state.main.lock();
        let Some(dir) = crate::vaults::sync_dir(&main, &vault_id) else {
            return Ok(None);
        };
        (dir, device_id(&main)?)
    };
    let same_vault = || state.vault.read().id == vault_id;
    let result = (|| {
        let plan = {
            let db = state.db.lock();
            if !same_vault() {
                return Ok(None);
            }
            let write = due(db.conn(), &vault_id)? || force;
            begin(db.conn(), &device, &dir, write)?
        };
        // i file si leggono senza il database: con iCloud può voler dire aspettare
        let batches = read_logs(&dir, &device, &plan.seen)?;
        let named = if plan.sweep { named(&dir, &plan.mine, &batches)? } else { None };
        let db = state.db.lock();
        if !same_vault() {
            return Ok(None);
        }
        let mut touched = finish(&db, &device, &dir, &plan, batches, named)?;
        if !touched.is_empty() {
            // un meeting arrivato sotto la privacy minima del vault si alza subito
            crate::vaults::enforce(&db, &vault_dir, min).map_err(anyhow::Error::msg)?;
        }
        let (outgoing, wanted) = attachment_refs(db.conn())?;
        drop(db);
        // gli allegati si copiano senza il database in mano
        let (arrived, events) = sync_files(&dir, &vault_dir, &device, &outgoing, &wanted);
        for id in arrived {
            if !touched.contains(&id) {
                touched.push(id);
            }
        }
        let db = state.db.lock();
        if !same_vault() {
            return Ok(None);
        }
        journal(db.conn(), events)?;
        state_set(db.conn(), "last_sync", &now_ms().to_string())?;
        settle(db.conn(), &vault_id);
        Ok(Some(touched))
    })();
    if same_vault() {
        let message = result.as_ref().err().map(|e: &anyhow::Error| e.to_string()).unwrap_or_default();
        let db = state.db.lock();
        // un errore nuovo entra anche nel registro; lo stesso a ogni giro una volta sola
        let before = state_get(db.conn(), "last_error").ok().flatten().unwrap_or_default();
        if !message.is_empty() && message != before {
            let _ = journal(
                db.conn(),
                vec![Event {
                    at: now_ms(),
                    kind: "error".into(),
                    device: None,
                    entity: String::new(),
                    label: message.clone(),
                    fields: Vec::new(),
                    outcome: "error".into(),
                }],
            );
        }
        let _ = state_set(db.conn(), "last_error", &message);
    }
    result
}

/// Gira ogni pochi secondi, finché il sync è disponibile: nelle build di sviluppo, oppure
/// quando l'utente ha acceso le anteprime per sviluppatori (si possono accendere e spegnere
/// senza riavviare, quindi il controllo si fa a ogni giro).
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(EVERY);
        if available(&app.state::<AppState>()) {
            run(&app, false);
        }
    });
}

fn run(app: &AppHandle, force: bool) {
    let state = app.state::<AppState>();
    match turn(&state, force) {
        Ok(Some(touched)) if !touched.is_empty() => {
            let _ = app.emit("vault-synced", touched);
        }
        Ok(_) => {}
        Err(e) => log::warn!("sync non riuscito: {e}"),
    }
}

/// Alla chiusura dell'app: le modifiche che aspettavano una pausa si scrivono nella cartella,
/// senza leggere quelle degli altri (con iCloud potrebbe voler dire aspettare). Se un giro è
/// in corso si rinuncia: partiranno al prossimo avvio.
pub fn write_pending(state: &AppState) {
    if !available(state) {
        return;
    }
    let Some(_turn) = TURN.try_lock() else { return };
    let (vault_id, min) = {
        let v = state.vault.read();
        (v.id.clone(), v.min_privacy)
    };
    if min == Privacy::Hardened {
        return;
    }
    let found = {
        let main = state.main.lock();
        crate::vaults::sync_dir(&main, &vault_id).map(|dir| (dir, device_id(&main)))
    };
    let Some((dir, Ok(device))) = found else { return };
    let db = state.db.lock();
    let conn = db.conn();
    // appena acceso, prima si legge cosa hanno gli altri (vedi `begin`)
    if state_get(conn, "pull_first").ok().flatten().as_deref() == Some("1") {
        return;
    }
    if let Err(e) = flush(conn, &device, &dir) {
        log::warn!("sync: le ultime modifiche non sono state scritte alla chiusura: {e}");
    }
}

/// Il sync è ancora un'anteprima: c'è nelle build di sviluppo e, in quelle pubblicate, solo
/// con le anteprime per sviluppatori accese in Impostazioni → Dati e privacy.
fn available(state: &AppState) -> bool {
    cfg!(debug_assertions) || state.main.lock().get_settings().map(|s| s.developer_previews).unwrap_or(false)
}

// ---------- comandi ----------

/// Il sync del vault aperto, come lo mostra Impostazioni → Vault.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Il sync c'è: build di sviluppo, oppure anteprime per sviluppatori accese.
    available: bool,
    /// Perché il vault aperto non si può sincronizzare, se non si può.
    blocked: Option<String>,
    dir: Option<String>,
    last_sync: Option<i64>,
    /// I dispositivi che hanno scritto nella cartella, questo compreso.
    devices: usize,
    /// Modifiche di questo Mac non ancora scritte nella cartella.
    pending: usize,
    /// Versioni di note tenute da parte dopo una modifica concorrente.
    conflicts: usize,
    error: Option<String>,
    /// Ogni dispositivo che ha scritto nella cartella: questo per primo.
    peers: Vec<Peer>,
    /// Le ultime operazioni, dalla più recente.
    journal: Vec<Event>,
}

/// Un dispositivo nella cartella di sync: quando ha scritto l'ultima volta e fin dove lo si è letto.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    device: String,
    /// Questo Mac.
    me: bool,
    /// Quando ha scritto il suo ultimo file (l'ora del suo orologio).
    last_write: Option<i64>,
    /// Il numero del suo ultimo file nella cartella.
    files: u64,
    /// Fin dove questo Mac lo ha letto (per questo Mac: uguale a `files`).
    read: u64,
    /// Un suo file che non si riesce a leggere.
    waiting: Option<Waiting>,
}

/// I dispositivi nella cartella. Legge solo i nomi e le date dei file: con iCloud non scarica niente.
fn peers(dir: &Path, mine: &HashSet<String>, device: &str, seen: &HashMap<String, u64>) -> Vec<Peer> {
    let waiting = WAITING.lock().clone();
    let mut out: Vec<Peer> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir.join("log")) else { return out };
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        let top = std::fs::read_dir(entry.path()).ok().and_then(|files| {
            files.filter_map(|f| f.ok()).filter_map(|f| Some((log_seq(f.file_name().to_str()?)?, f))).max_by_key(|(seq, _)| *seq)
        });
        let files = top.as_ref().map_or(0, |(seq, _)| *seq);
        let last_write = top
            .and_then(|(_, f)| f.metadata().ok()?.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64);
        let me = mine.contains(&name);
        out.push(Peer {
            me,
            last_write,
            files,
            read: if me { files } else { seen.get(&name).copied().unwrap_or(0).min(files) },
            waiting: if me { None } else { waiting.get(&name).cloned() },
            device: name,
        });
    }
    // questo Mac per primo, poi chi ha scritto più di recente
    out.sort_by_key(|p| (p.device != device, !p.me, std::cmp::Reverse(p.last_write)));
    out
}

fn status(state: &AppState) -> CmdResult<Status> {
    let (vault_id, min) = {
        let v = state.vault.read();
        (v.id.clone(), v.min_privacy)
    };
    let (dir, device) = {
        let main = state.main.lock();
        (crate::vaults::sync_dir(&main, &vault_id), device_id(&main).unwrap_or_default())
    };
    let available = available(state);
    let db = state.db.lock();
    let conn = db.conn();
    let peers = match &dir {
        Some(dir) => {
            let mut mine: HashSet<String> = state_get(conn, "devices")
                .map_err(err)?
                .unwrap_or_default()
                .split(',')
                .filter(|d| !d.is_empty())
                .map(String::from)
                .collect();
            mine.insert(device.clone());
            peers(dir, &mine, &device, &cursors(conn).map_err(err)?)
        }
        None => Vec::new(),
    };
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n as usize).map_err(err);
    let devices = dir
        .as_ref()
        .and_then(|d| std::fs::read_dir(d.join("log")).ok())
        .map(|entries| entries.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).count())
        .unwrap_or(0);
    Ok(Status {
        available,
        blocked: (min == Privacy::Hardened).then(|| {
            tr(
                "Un vault blindato non si sincronizza: niente delle sue note deve uscire dal Mac.",
                "A hardened vault does not sync: none of its notes may leave the Mac.",
            )
            .to_string()
        }),
        dir: dir.map(|d| d.display().to_string()),
        last_sync: state_get(conn, "last_sync").map_err(err)?.and_then(|v| v.parse().ok()),
        devices,
        pending: count("SELECT COUNT(DISTINCT entity || key) FROM sync_outbox")?,
        conflicts: count("SELECT COUNT(*) FROM sync_conflicts")?,
        error: state_get(conn, "last_error").map_err(err)?.filter(|e| !e.is_empty()),
        peers,
        journal: read_journal(conn),
    })
}

#[tauri::command]
pub fn sync_status(state: State<AppState>) -> CmdResult<Status> {
    status(&state)
}

/// Fa scegliere la cartella di sync. `None` se la scelta viene annullata.
#[tauri::command]
pub async fn pick_sync_dir(app: AppHandle) -> CmdResult<Option<String>> {
    crate::commands::pick_folder(&app, tr("Cartella di sync", "Sync folder")).await
}

/// Attiva il sync del vault aperto in una cartella e fa subito il primo giro.
#[tauri::command]
pub async fn enable_sync(app: AppHandle, dir: String) -> CmdResult<Status> {
    let state = app.state::<AppState>();
    if !available(&state) {
        return Err(tr(
            "Il sync è un'anteprima per sviluppatori: accendila in Impostazioni → Dati e privacy.",
            "Sync is a developer preview: turn it on in Settings → Data and privacy.",
        )
        .into());
    }
    let (vault_id, min) = {
        let v = state.vault.read();
        (v.id.clone(), v.min_privacy)
    };
    if min == Privacy::Hardened {
        return Err(tr(
            "Un vault blindato non si sincronizza: abbassa la sua privacy minima per farlo.",
            "A hardened vault does not sync: lower its minimum privacy to do so.",
        )
        .into());
    }
    let dir = PathBuf::from(dir.trim());
    enable(&state.db.lock(), &dir).map_err(err)?;
    crate::vaults::set_sync_dir(&state.main.lock(), &vault_id, Some(dir.display().to_string()))?;
    log::info!("sync attivato per il vault aperto");
    sync_now(app).await
}

/// Spegne il sync del vault aperto. La cartella e quello che contiene restano.
#[tauri::command]
pub fn disable_sync(state: State<AppState>) -> CmdResult<Status> {
    let _turn = TURN.lock();
    let vault_id = state.vault.read().id.clone();
    disable(&state.db.lock()).map_err(err)?;
    crate::vaults::set_sync_dir(&state.main.lock(), &vault_id, None)?;
    log::info!("sync spento per il vault aperto");
    status(&state)
}

/// Un giro subito, senza aspettare quello automatico.
#[tauri::command]
pub async fn sync_now(app: AppHandle) -> CmdResult<Status> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || run(&handle, true)).await.map_err(err)?;
    status(&app.state::<AppState>())
}

/// Rilegge da capo i log degli altri Mac e sincronizza: quello che era stato saltato arriva.
#[tauri::command]
pub async fn sync_reread(app: AppHandle) -> CmdResult<Status> {
    reread(app.state::<AppState>().db.lock().conn()).map_err(err)?;
    sync_now(app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn developer_previews_stay_off_until_the_user_turns_them_on() {
        assert!(!crate::models::Settings::default().developer_previews);
        let saved: crate::models::Settings = serde_json::from_str("{}").unwrap();
        assert!(!saved.developer_previews, "impostazioni salvate prima delle anteprime");
    }

    struct Mac {
        db: Db,
        id: &'static str,
    }

    impl Mac {
        fn new(id: &'static str, dir: &Path) -> Mac {
            let db = Db::open_in_memory().unwrap();
            enable(&db, dir).unwrap();
            Mac { db, id }
        }
        fn sync(&self, dir: &Path) -> Vec<String> {
            sync_once(&self.db, self.id, dir).unwrap()
        }
        fn meeting(&self, id: &str) -> Option<crate::models::Meeting> {
            self.db.get_meeting(id).unwrap()
        }
    }

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("granello-sync-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn meetings_notes_and_transcripts_reach_the_other_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        // un meeting creato prima di attivare il sync parte con il primo giro
        let before = a.db.create_meeting("Già qui", None, &["Anna Rossi".into()], None).unwrap();
        let project = a.db.save_project("", "Cliente Nord", "blue", "", None).unwrap();
        let m = a.db.create_meeting("Kickoff", None, &[], None).unwrap();
        a.db.set_meetings_project(std::slice::from_ref(&m.id), Some(&project.id)).unwrap();
        a.db.update_meeting(&m.id, None, Some("- decidere il prezzo"), None, None).unwrap();
        a.db.add_segment(&m.id, "them", 0, 1000, "parliamo del connettore").unwrap();
        a.sync(&dir);

        let b = Mac::new("bbb", &dir);
        let touched = b.sync(&dir);
        assert!(touched.contains(&m.id) && touched.contains(&before.id));
        let got = b.meeting(&m.id).unwrap();
        assert_eq!((got.title.as_str(), got.notes_md.as_str()), ("Kickoff", "- decidere il prezzo"));
        assert_eq!(got.project_id, Some(project.id.clone()));
        assert_eq!(b.db.segments(&m.id).unwrap()[0].text, "parliamo del connettore");
        assert_eq!(b.db.list_people().unwrap()[0].name, "Anna Rossi");
        // e si trova con la ricerca, anche per il nome del progetto
        assert_eq!(b.db.list_meetings(Some("connettore")).unwrap()[0].id, m.id);
        assert_eq!(b.db.list_meetings(Some("nord")).unwrap()[0].id, m.id);

        // le modifiche ricevute non tornano indietro
        b.sync(&dir);
        assert!(!dir.join("log/bbb").exists(), "b non ha scritto niente di suo");

        // modifiche e cancellazioni da b ad a
        b.db.set_tags(&m.id, &["prezzi".into()]).unwrap();
        b.db.delete_meeting(&before.id).unwrap();
        b.sync(&dir);
        a.sync(&dir);
        assert_eq!(a.meeting(&m.id).unwrap().tags, vec!["prezzi"]);
        assert!(a.meeting(&before.id).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn attachments_travel_except_those_of_hardened_notes() {
        let dir = folder();
        let (vault_a, vault_b) = (folder(), folder());
        let a = Mac::new("aaa", &dir);
        let open = a.db.create_meeting("Lavagna", None, &[], None).unwrap();
        a.db.update_meeting(&open.id, None, Some("![schema](attachments/abc123.png)"), None, None).unwrap();
        let secret = a.db.create_meeting("Riservato", None, &[], None).unwrap();
        a.db.update_meeting(&secret.id, None, Some("![x](attachments/segreto.png)"), None, None).unwrap();
        a.db.set_privacy(&secret.id, Privacy::Hardened).unwrap();
        std::fs::create_dir_all(vault_a.join("attachments")).unwrap();
        std::fs::write(vault_a.join("attachments/abc123.png"), b"png").unwrap();
        std::fs::write(vault_a.join("attachments/segreto.png"), b"no").unwrap();

        let files = |mac: &Mac, vault: &Path| {
            let conn = mac.db.conn();
            let (shared, all) = attachment_refs(conn).unwrap();
            sync_files(&dir, vault, mac.id, &shared, &all).0
        };
        a.sync(&dir);
        assert!(files(&a, &vault_a).is_empty());
        assert!(dir.join("files/abc123.png").is_file());
        assert!(!dir.join("files/segreto.png").exists(), "l'allegato di una nota blindata è uscito dal Mac");

        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // l'allegato arriva, e il meeting che lo cita va ridisegnato
        assert_eq!(files(&b, &vault_b), vec![open.id.clone()]);
        assert_eq!(std::fs::read(vault_b.join("attachments/abc123.png")).unwrap(), b"png");
        // al giro dopo non c'è più niente da copiare, e nessun file temporaneo resta in giro
        assert!(files(&b, &vault_b).is_empty());
        let leftovers = std::fs::read_dir(dir.join("files")).unwrap().filter_map(|e| e.ok()).count();
        assert_eq!(leftovers, 1);
        // sostituito da un'immagine ritagliata: sparisce dalla cartella, e solo lui
        std::fs::write(dir.join("files/altro.png"), b"x").unwrap();
        for rel in ["attachments/abc123.png", "attachments/../log", "attachments/mai-esistito.png"] {
            remove_file(&dir, rel);
        }
        assert!(!dir.join("files/abc123.png").exists());
        assert!(dir.join("files/altro.png").exists() && dir.join("log").exists());
        for d in [dir, vault_a, vault_b] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_log_file_is_never_written_twice() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Prima", None, &[], None).unwrap();
        a.sync(&dir);
        let first = std::fs::read_to_string(dir.join("log/aaa/0000000001.jsonl")).unwrap();
        // il contatore torna indietro (un database ripristinato, un altro processo): il file
        // nuovo prende il numero dopo l'ultimo che c'è
        state_set(a.db.conn(), "seq", "0").unwrap();
        a.db.update_meeting(&m.id, Some("Dopo"), None, None, None).unwrap();
        a.sync(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("log/aaa/0000000001.jsonl")).unwrap(), first);
        assert!(dir.join("log/aaa/0000000002.jsonl").is_file());
        assert_eq!(state_get(a.db.conn(), "seq").unwrap().as_deref(), Some("2"));
        // e neanche il nome di un file che iCloud non ha ancora scaricato
        std::fs::write(dir.join("log/aaa/.0000000003.jsonl.icloud"), "").unwrap();
        a.db.update_meeting(&m.id, Some("Ancora"), None, None, None).unwrap();
        a.sync(&dir);
        assert!(dir.join("log/aaa/0000000004.jsonl").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rows_of_a_log_file_written_again_leave_the_other_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let kept = a.db.create_meeting("Resta", None, &[], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        let mine = b.db.create_meeting("Scritta da B", None, &[], None).unwrap();
        b.sync(&dir);
        a.sync(&dir);

        // A scrive un file che B legge, poi lo riscrive con lo stesso numero (come faceva la
        // 0.2.17 con il contatore indietro): le righe della prima versione restano solo a B
        let ghost = a.db.create_meeting("Fantasma", None, &[], None).unwrap();
        a.db.add_segment(&ghost.id, "them", 0, 1000, "testo").unwrap();
        a.sync(&dir);
        b.sync(&dir);
        assert!(b.meeting(&ghost.id).is_some());
        let files: Vec<u64> =
            std::fs::read_dir(dir.join("log/aaa")).unwrap().filter_map(|f| log_seq(f.ok()?.file_name().to_str()?)).collect();
        let last = files.into_iter().max().unwrap();
        let other = Op {
            hlc: "9999999999999.00000.aaa".into(),
            e: "meeting".into(),
            k: kept.id.clone(),
            f: Map::from_iter([("title".into(), Value::from("Resta"))]),
            ..Default::default()
        };
        std::fs::write(dir.join(format!("log/aaa/{last:010}.jsonl")), serde_json::to_string(&other).unwrap() + "\n").unwrap();

        // un file non ancora scaricato: non si può dire che la nota non è nominata, si rinuncia
        std::fs::write(dir.join(format!("log/aaa/.{:010}.jsonl.icloud", last + 1)), "").unwrap();
        reread(b.db.conn()).unwrap();
        b.sync(&dir);
        assert!(b.meeting(&ghost.id).is_some());
        assert_eq!(state_get(b.db.conn(), "sweep").unwrap().as_deref(), Some("0"));

        // arrivati tutti i file, rileggendo la nota fantasma se ne va, solo da B e senza
        // scriverlo nel log; e la rilettura parte da sola, anche senza averla chiesta
        std::fs::remove_file(dir.join(format!("log/aaa/.{:010}.jsonl.icloud", last + 1))).unwrap();
        state_set(b.db.conn(), "sweep", "1").unwrap();
        let touched = b.sync(&dir);
        assert!(touched.contains(&ghost.id));
        assert!(b.meeting(&ghost.id).is_none());
        assert!(b.db.segments(&ghost.id).unwrap().is_empty());
        assert!(b.meeting(&kept.id).is_some() && b.meeting(&mine.id).is_some());
        assert!(read_journal(b.db.conn()).iter().any(|e| e.kind == "orphan" && e.label == "Fantasma"));
        assert_eq!(state_get(b.db.conn(), "sweep").unwrap().as_deref(), Some("0"));
        let pending: i64 = b.db.conn().query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
        assert_eq!(pending, 0);
        a.sync(&dir);
        assert!(a.meeting(&ghost.id).is_some(), "la copia di A resta");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rereading_the_logs_brings_what_an_older_version_skipped() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let g = a.db.save_group("", "Mobile", "", "", None, crate::models::GroupKind::Team, &["Anna".into()], &[]).unwrap();
        let m = a.db.create_meeting("Standup", None, &["Anna".into()], None).unwrap();
        // una nota cambiata più volte: rileggendo, le versioni vecchie non sono conflitti
        for text in ["prima", "seconda", "terza"] {
            a.db.update_meeting(&m.id, None, Some(text), None, None).unwrap();
            a.sync(&dir);
        }
        a.db.set_meeting_groups(&m.id, std::slice::from_ref(&g.id)).unwrap();
        // una persona tolta e poi aggiunta di nuovo, con lo stesso nome
        a.db.upsert_people(&[("Marco".into(), None)]).unwrap();
        a.sync(&dir);
        let marco = a.db.list_people().unwrap().into_iter().find(|p| p.name == "Marco").unwrap();
        a.db.delete_person(marco.id).unwrap();
        a.sync(&dir);
        a.db.upsert_people(&[("Marco".into(), Some("marco@example.ch".into()))]).unwrap();
        a.sync(&dir);

        // B fa come una versione vecchia: legge tutto ma non applica niente
        let b = Mac::new("bbb", &dir);
        let last = std::fs::read_dir(dir.join("log/aaa")).unwrap().count();
        state_set(b.db.conn(), "cursor:aaa", &last.to_string()).unwrap();
        // (la versione vecchia non cercava le righe orfane, che fanno rileggere tutto)
        state_set(b.db.conn(), "sweep", "0").unwrap();
        b.sync(&dir);
        assert!(b.db.list_groups().unwrap().is_empty());

        // aggiornata, rilegge: arriva tutto
        reread(b.db.conn()).unwrap();
        b.sync(&dir);
        assert_eq!(b.db.list_groups().unwrap()[0].name, "Mobile");
        let got = b.meeting(&m.id).unwrap();
        assert_eq!((got.notes_md.as_str(), got.group_ids.clone()), ("terza", vec![g.id.clone()]));
        let conflicts: i64 = b.db.conn().query_row("SELECT COUNT(*) FROM sync_conflicts", [], |r| r.get(0)).unwrap();
        assert_eq!(conflicts, 0);
        assert_eq!(b.db.person_email("Marco").unwrap().as_deref(), Some("marco@example.ch"));

        // rileggere un'altra volta non cambia niente e non crea conflitti
        reread(b.db.conn()).unwrap();
        b.sync(&dir);
        let conflicts: i64 = b.db.conn().query_row("SELECT COUNT(*) FROM sync_conflicts", [], |r| r.get(0)).unwrap();
        assert_eq!(conflicts, 0);
        assert_eq!(b.db.list_people().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_journal_keeps_the_last_operations_and_how_they_went() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Standup", None, &[], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        let sent = read_journal(a.db.conn());
        assert_eq!((sent[0].kind.as_str(), sent[0].label.as_str(), sent[0].outcome.as_str()), ("sent", "Standup", "new"));
        let got = read_journal(b.db.conn());
        let first = got.iter().find(|e| e.entity == "meeting").unwrap();
        assert_eq!((first.kind.as_str(), first.label.as_str(), first.outcome.as_str()), ("received", "Standup", "new"));
        assert_eq!(first.device.as_deref(), Some("aaa"));

        // la stessa modifica letta di nuovo è «già presente»; una cambiata ha i suoi campi
        a.db.update_meeting(&m.id, Some("Standup lunedì"), None, None, None).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        let last = &read_journal(b.db.conn())[0];
        assert_eq!(
            (last.label.as_str(), last.fields.clone(), last.outcome.as_str()),
            ("Standup lunedì", vec!["title".to_string()], "applied")
        );
        reread(b.db.conn()).unwrap();
        b.sync(&dir);
        let replayed = read_journal(b.db.conn());
        assert_eq!(replayed[0].outcome, "already");
        // rileggendo non cambia niente: niente è nuovo, applicato o in conflitto
        assert!(replayed.iter().take(2).all(|e| e.outcome == "already" || e.outcome == "older"));

        // ne tiene solo le ultime
        for i in 0..40 {
            a.db.create_meeting(&format!("Nota {i}"), None, &[], None).unwrap();
        }
        a.sync(&dir);
        assert_eq!(read_journal(a.db.conn()).len(), JOURNAL);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn chats_travel_except_those_that_read_hardened_notes() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let open = a.db.create_meeting("Lavagna", None, &[], None).unwrap();
        let secret = a.db.create_meeting("Riservato", None, &[], None).unwrap();
        a.db.set_privacy(&secret.id, Privacy::Hardened).unwrap();
        a.db.add_chat_message_as("global", "user", "cosa abbiamo deciso?", false).unwrap();
        a.db.add_chat_message_as("global", "assistant", "l'8% su due anni", false).unwrap();
        a.db.add_chat_message_as(&open.id, "user", "riassumi", false).unwrap();
        a.db.add_chat_message_as(&secret.id, "user", "e qui?", false).unwrap();
        a.db.add_chat_message_as("global", "assistant", "nella nota blindata…", true).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        let texts = |scope: &str| b.db.chat_history(scope).unwrap().into_iter().map(|m| m.content).collect::<Vec<_>>();
        assert_eq!(texts("global"), vec!["cosa abbiamo deciso?", "l'8% su due anni"]);
        assert_eq!(texts(&open.id), vec!["riassumi"]);
        assert!(texts(&secret.id).is_empty());
        let folder_text: String =
            std::fs::read_dir(dir.join("log/aaa")).unwrap().filter_map(|f| std::fs::read_to_string(f.ok()?.path()).ok()).collect();
        assert!(!folder_text.contains("blindata") && !folder_text.contains("e qui?"), "una chat privata è uscita dal Mac");

        // svuotare una chat la svuota anche sull'altro Mac
        a.db.clear_chat("global").unwrap();
        a.sync(&dir);
        b.sync(&dir);
        assert!(texts("global").is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn what_was_there_before_a_type_synced_leaves_at_the_next_turn() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        a.sync(&dir);
        // una chat scritta quando la chat non viaggiava ancora
        let conn = a.db.conn();
        state_set(conn, "record", "0").unwrap();
        a.db.add_chat_message_as("global", "user", "di prima", false).unwrap();
        state_set(conn, "record", "1").unwrap();
        // come al primo avvio dopo la 0.2.16: nessuna impronta salvata
        conn.execute("DELETE FROM sync_state WHERE key = 'known'", []).unwrap();
        install(conn).unwrap();
        // parte solo la chat, non tutto il vault di nuovo
        let queued: Vec<String> = {
            let mut stmt = conn.prepare("SELECT DISTINCT entity FROM sync_outbox").unwrap();
            stmt.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(queued, vec!["chat"]);
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        assert_eq!(b.db.chat_history("global").unwrap()[0].content, "di prima");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_version_rereads_on_its_own() {
        let db = Db::open_in_memory().unwrap();
        state_set(db.conn(), "cursor:altro", "42").unwrap();
        // la versione di prima sincronizzava meno campi
        state_set(db.conn(), "known", "meeting:title").unwrap();
        install(db.conn()).unwrap();
        assert!(cursors(db.conn()).unwrap().is_empty());
        assert_eq!(state_get(db.conn(), "replay:altro").unwrap().as_deref(), Some("42"));
        // la stessa versione al giro dopo non rilegge di nuovo
        state_set(db.conn(), "cursor:altro", "50").unwrap();
        install(db.conn()).unwrap();
        assert_eq!(cursors(db.conn()).unwrap().get("altro"), Some(&50));
    }

    #[test]
    fn groups_and_their_notes_reach_the_other_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let g =
            a.db.save_group("", "Mobile", "teal", "", None, crate::models::GroupKind::Team, &["Anna".into(), "Luca".into()], &[]).unwrap();
        let m = a.db.create_meeting("Standup", None, &["Anna".into()], None).unwrap();
        a.db.set_meeting_groups(&m.id, std::slice::from_ref(&g.id)).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        let got = b.db.list_groups().unwrap();
        assert_eq!((got[0].name.as_str(), got[0].members.clone()), ("Mobile", vec!["Anna".to_string(), "Luca".to_string()]));
        assert_eq!(b.meeting(&m.id).unwrap().group_ids, vec![g.id.clone()]);

        b.db.change_group_members(&g.id, &["Sara".into()], &[]).unwrap();
        b.sync(&dir);
        a.sync(&dir);
        assert_eq!(a.db.list_groups().unwrap()[0].members, vec!["Anna", "Luca", "Sara"]);
        a.db.delete_group(&g.id).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        assert!(b.db.list_groups().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn renamed_and_merged_people_reach_the_other_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Kickoff", None, &["Marco".into(), "Elena".into(), "E. Rossi".into()], None).unwrap();
        a.db.update_meeting(&m.id, None, Some("@[Marco] chiama"), None, None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);

        let people = a.db.list_people().unwrap();
        let id = |n: &str| people.iter().find(|p| p.name == n).unwrap().id;
        a.db.update_person(id("Marco"), "Marco Bianchi", Some("marco@example.ch")).unwrap();
        a.db.merge_people(id("E. Rossi"), id("Elena")).unwrap();
        a.sync(&dir);
        b.sync(&dir);

        let names: Vec<String> = b.db.list_people().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["Elena", "Marco Bianchi"]);
        assert_eq!(b.db.person_email("Marco Bianchi").unwrap().as_deref(), Some("marco@example.ch"));
        let got = b.meeting(&m.id).unwrap();
        assert_eq!(got.attendees, vec!["Marco Bianchi", "Elena"]);
        assert_eq!(got.notes_md, "@[Marco Bianchi] chiama");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_last_edit_wins_per_field_and_lost_notes_are_kept() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let b = Mac::new("bbb", &dir);
        let m = a.db.create_meeting("Roadmap", None, &[], None).unwrap();
        a.db.update_meeting(&m.id, None, Some("prima versione"), None, None).unwrap();
        a.sync(&dir);
        b.sync(&dir);

        // a cambia il titolo, b le note: tutte e due le modifiche restano
        a.db.update_meeting(&m.id, Some("Roadmap 2027"), None, None, None).unwrap();
        b.db.update_meeting(&m.id, None, Some("note di b"), None, None).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        a.sync(&dir);
        for mac in [&a, &b] {
            let got = mac.meeting(&m.id).unwrap();
            assert_eq!((got.title.as_str(), got.notes_md.as_str()), ("Roadmap 2027", "note di b"));
        }

        // tutti e due cambiano le note senza essersi visti: vince l'ultima, l'altra si tiene
        a.db.update_meeting(&m.id, None, Some("note di a, offline"), None, None).unwrap();
        a.sync(&dir);
        std::thread::sleep(Duration::from_millis(5));
        b.db.update_meeting(&m.id, None, Some("note di b, offline"), None, None).unwrap();
        b.sync(&dir);
        a.sync(&dir);
        for mac in [&a, &b] {
            assert_eq!(mac.meeting(&m.id).unwrap().notes_md, "note di b, offline");
        }
        let kept: String = a.db.conn().query_row("SELECT value FROM sync_conflicts WHERE meeting_id = ?1", [&m.id], |r| r.get(0)).unwrap();
        assert_eq!(kept, "note di a, offline");
        let on_b: i64 = b.db.conn().query_row("SELECT COUNT(*) FROM sync_conflicts", [], |r| r.get(0)).unwrap();
        assert_eq!(on_b, 1, "anche b tiene la versione di a");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hardened_meetings_stay_on_the_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let open = a.db.create_meeting("Aperto", None, &[], None).unwrap();
        let hardened = a.db.create_meeting_with("Blindato", None, &[], None, "", Privacy::Hardened).unwrap();
        a.db.add_segment(&hardened.id, "me", 0, 1000, "segreto").unwrap();
        a.sync(&dir);
        let log = std::fs::read_to_string(dir.join("log/aaa/0000000001.jsonl")).unwrap();
        assert!(!log.contains("Blindato") && !log.contains("segreto"));

        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        assert!(b.meeting(&open.id).is_some());
        assert!(b.meeting(&hardened.id).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scheduled_recordings_stay_on_the_mac() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Revisione", Some("ev@1"), &[], None).unwrap();
        a.sync(&dir);
        a.db.schedule_recording(&m.id, "ev@1", 1_000).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // la nota arriva, la programmazione no: la registrazione parte solo dove la si è chiesta
        assert!(b.meeting(&m.id).is_some());
        assert!(b.db.scheduled_recordings().unwrap().is_empty());
        assert_eq!(a.db.scheduled_recordings().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_note_hardened_here_does_not_change_from_outside_and_leaves_whole_when_opened() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Riunione", None, &[], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // A la blinda e ci scrive; B intanto la cambia
        a.db.set_privacy(&m.id, Privacy::Hardened).unwrap();
        a.db.update_meeting(&m.id, None, Some("solo qui"), None, None).unwrap();
        a.db.add_segment(&m.id, "me", 0, 1000, "detto a voce").unwrap();
        a.sync(&dir);
        b.db.update_meeting(&m.id, Some("Titolo di B"), Some("testo di B"), None, None).unwrap();
        b.sync(&dir);
        a.sync(&dir);
        let here = a.meeting(&m.id).unwrap();
        assert_eq!((here.title.as_str(), here.notes_md.as_str()), ("Riunione", "solo qui"));
        assert_eq!(here.privacy, Privacy::Hardened);
        assert!(read_journal(a.db.conn()).iter().any(|e| e.outcome == "private"));
        assert!(!std::fs::read_dir(dir.join("log/aaa"))
            .unwrap()
            .any(|f| std::fs::read_to_string(f.unwrap().path()).unwrap().contains("solo qui")));

        // riaperta, parte tutta: testo, titolo e trascrizione
        a.db.set_privacy(&m.id, Privacy::Open).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        let there = b.meeting(&m.id).unwrap();
        assert_eq!((there.title.as_str(), there.notes_md.as_str()), ("Riunione", "solo qui"));
        assert_eq!(b.db.segments(&m.id).unwrap()[0].text, "detto a voce");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn turning_sync_on_again_reads_first_and_does_not_cover_newer_changes() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Prima", None, &[], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // A spegne il sync; B cambia il titolo; A lo riaccende con la sua copia vecchia
        disable(&a.db).unwrap();
        b.db.update_meeting(&m.id, Some("Dopo"), None, None, None).unwrap();
        b.sync(&dir);
        enable(&a.db, &dir).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        assert_eq!(a.meeting(&m.id).unwrap().title, "Dopo");
        assert_eq!(b.meeting(&m.id).unwrap().title, "Dopo");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_folder_starts_its_log_from_one() {
        let (old, new) = (folder(), folder());
        let a = Mac::new("aaa", &old);
        for title in ["uno", "due", "tre"] {
            a.db.create_meeting(title, None, &[], None).unwrap();
            a.sync(&old);
        }
        disable(&a.db).unwrap();
        enable(&a.db, &new).unwrap();
        a.sync(&new);
        assert!(new.join("log/aaa/0000000001.jsonl").is_file());
        let b = Mac::new("bbb", &new);
        b.sync(&new);
        assert_eq!(b.db.list_meetings(None).unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(old);
        let _ = std::fs::remove_dir_all(new);
    }

    #[test]
    fn a_device_folder_without_files_removes_nothing() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Resta", None, &[], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // i file di A spariscono dalla cartella (svuotata, o iCloud non li elenca ancora)
        for f in std::fs::read_dir(dir.join("log/aaa")).unwrap() {
            std::fs::remove_file(f.unwrap().path()).unwrap();
        }
        reread(b.db.conn()).unwrap();
        b.sync(&dir);
        assert!(b.meeting(&m.id).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn groups_with_the_same_name_from_two_macs_both_arrive() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let b = Mac::new("bbb", &dir);
        let kind = crate::models::GroupKind::Team;
        a.db.save_group("", "Team", "", "", None, kind, &["Anna".into()], &[]).unwrap();
        b.db.save_group("", "Team", "", "", None, kind, &["Luca".into()], &[]).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        a.sync(&dir);
        for mac in [&a, &b] {
            let mut names: Vec<String> = mac.db.list_groups().unwrap().into_iter().map(|g| g.name).collect();
            names.sort();
            assert_eq!(names, vec!["Team", "Team (2)"]);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn group_members_changed_on_two_macs_are_merged() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let kind = crate::models::GroupKind::Team;
        let g = a.db.save_group("", "Team", "", "", None, kind, &["Anna".into(), "Bea".into()], &[]).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        // insieme, prima di sincronizzare: A aggiunge Luca e toglie Bea, B aggiunge Sara
        a.db.change_group_members(&g.id, &["Luca".into()], &["Bea".into()]).unwrap();
        b.db.change_group_members(&g.id, &["Sara".into()], &[]).unwrap();
        for _ in 0..3 {
            a.sync(&dir);
            b.sync(&dir);
        }
        for mac in [&a, &b] {
            let mut members = mac.db.list_groups().unwrap()[0].members.clone();
            members.sort();
            assert_eq!(members, vec!["Anna", "Luca", "Sara"]);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_database_on_a_new_mac_reads_only_what_the_old_one_writes_next() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Uno", None, &[], None).unwrap();
        a.sync(&dir);
        for text in ["prima", "dopo"] {
            a.db.update_meeting(&m.id, None, Some(text), None, None).unwrap();
            a.sync(&dir);
        }
        // lo stesso database su un Mac nuovo, con un altro id: i suoi file di prima non si rileggono
        sync_once(&a.db, "ccc", &dir).unwrap();
        let conflicts: i64 = a.db.conn().query_row("SELECT COUNT(*) FROM sync_conflicts", [], |r| r.get(0)).unwrap();
        assert_eq!(conflicts, 0);
        assert_eq!(a.meeting(&m.id).unwrap().notes_md, "dopo");
        // il Mac di prima continua a scrivere: quello nuovo lo legge
        let next = std::fs::read_dir(dir.join("log/aaa")).unwrap().count() as u64 + 1;
        let op = Op {
            hlc: format!("{:013}.00000.aaa", now_ms() + 1000),
            e: "meeting".into(),
            k: m.id.clone(),
            f: Map::from_iter([("title".into(), Value::from("Dal Mac di prima"))]),
            ..Default::default()
        };
        std::fs::write(dir.join(format!("log/aaa/{next:010}.jsonl")), serde_json::to_string(&op).unwrap() + "\n").unwrap();
        sync_once(&a.db, "ccc", &dir).unwrap();
        assert_eq!(a.meeting(&m.id).unwrap().title, "Dal Mac di prima");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn people_only_in_hardened_notes_stay_until_they_appear_elsewhere() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        a.db.create_meeting_with("Riservata", None, &["Teresa Segreta".into(), "Anna".into()], None, "", Privacy::Hardened).unwrap();
        let open = a.db.create_meeting("Aperta", None, &["Anna".into()], None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        let names = |mac: &Mac| mac.db.list_people().unwrap().into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert!(names(&b).contains(&"Anna".to_string()));
        assert!(!names(&b).contains(&"Teresa Segreta".to_string()));
        let logs: String =
            std::fs::read_dir(dir.join("log/aaa")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        assert!(!logs.contains("Teresa"));
        // compare in una nota normale: parte
        a.db.set_attendees(&open.id, &[("Anna".into(), None), ("Teresa Segreta".into(), None)]).unwrap();
        for _ in 0..2 {
            a.sync(&dir);
            b.sync(&dir);
        }
        assert!(names(&b).contains(&"Teresa Segreta".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn held_people_leave_no_trace_when_renamed_deleted_or_their_note_goes() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let secret =
            a.db.create_meeting_with("Riservata", None, &["Teresa Segreta".into(), "Ugo Nascosto".into()], None, "", Privacy::Hardened)
                .unwrap();
        a.sync(&dir);
        let id = |name: &str| a.db.list_people().unwrap().into_iter().find(|p| p.name == name).unwrap().id;
        // rinominata: il vecchio nome non esce con una cancellazione
        a.db.update_person_details(id("Teresa Segreta"), "Teresa S.", None, None, None).unwrap();
        a.sync(&dir);
        // la nota blindata se ne va: chi c'era resta qui lo stesso
        a.db.delete_meeting(&secret.id).unwrap();
        a.sync(&dir);
        a.db.delete_person(id("Ugo Nascosto")).unwrap();
        a.sync(&dir);
        let logs: String =
            std::fs::read_dir(dir.join("log/aaa")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect();
        for name in ["Teresa", "Ugo"] {
            assert!(!logs.contains(name), "{name} è uscito dal Mac");
        }
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        assert!(b.db.list_people().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_clock_from_the_future_is_ignored() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Giusto", None, &[], None).unwrap();
        a.sync(&dir);
        let far = format!("{:013}.00000.ccc", now_ms() + 30 * 86_400_000);
        let op = Op {
            hlc: far,
            e: "meeting".into(),
            k: m.id.clone(),
            f: Map::from_iter([("title".into(), Value::from("Dal futuro"))]),
            ..Default::default()
        };
        std::fs::create_dir_all(dir.join("log/ccc")).unwrap();
        std::fs::write(dir.join("log/ccc/0000000001.jsonl"), serde_json::to_string(&op).unwrap() + "\n").unwrap();
        a.sync(&dir);
        assert_eq!(a.meeting(&m.id).unwrap().title, "Giusto");
        assert!(read_journal(a.db.conn()).iter().any(|e| e.outcome == "clock"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn projects_with_the_same_name_end_up_the_same_on_both_macs() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let b = Mac::new("bbb", &dir);
        let pa = a.db.save_project("", "Lancio", "", "", None).unwrap();
        let pb = b.db.save_project("", "Lancio", "", "", None).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        a.sync(&dir);
        let (first, second) = if pa.id < pb.id { (&pa.id, &pb.id) } else { (&pb.id, &pa.id) };
        for mac in [&a, &b] {
            let names: HashMap<String, String> = mac.db.list_projects().unwrap().into_iter().map(|p| (p.id, p.name)).collect();
            assert_eq!(names[first], "Lancio");
            assert_eq!(names[second], "Lancio (2)");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sub_projects_travel_and_never_end_up_inside_themselves() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let b = Mac::new("bbb", &dir);
        let dambox = a.db.save_project("", "dambox", "", "", None).unwrap();
        let bizcard = a.db.save_project("", "bizcard", "", "", Some(&dambox.id)).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        let parent = |mac: &Mac, id: &str| mac.db.list_projects().unwrap().into_iter().find(|p| p.id == id).unwrap().parent_id;
        assert_eq!(parent(&b, &bizcard.id), Some(dambox.id.clone()));

        // su un Mac bizcard esce da dambox e dambox ci entra, sull'altro resta com'era
        a.db.save_project(&bizcard.id, "bizcard", "", "", None).unwrap();
        a.db.save_project(&dambox.id, "dambox", "", "", Some(&bizcard.id)).unwrap();
        b.db.save_project(&dambox.id, "dambox", "", "", None).unwrap();
        b.db.save_project(&bizcard.id, "bizcard", "", "", Some(&dambox.id)).unwrap();
        a.sync(&dir);
        b.sync(&dir);
        a.sync(&dir);
        for mac in [&a, &b] {
            let (d, z) = (parent(mac, &dambox.id), parent(mac, &bizcard.id));
            assert!(!(d.as_deref() == Some(bizcard.id.as_str()) && z.as_deref() == Some(dambox.id.as_str())), "{d:?} {z:?}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_file_stops_the_reading_until_it_arrives() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let first = a.db.create_meeting("Uno", None, &[], None).unwrap();
        a.sync(&dir);
        let second = a.db.create_meeting("Due", None, &[], None).unwrap();
        a.sync(&dir);
        // il servizio di sync non ha ancora consegnato il primo file
        let one = dir.join("log/aaa/0000000001.jsonl");
        let held = dir.join("trattenuto");
        std::fs::rename(&one, &held).unwrap();

        let b = Mac::new("bbb", &dir);
        b.sync(&dir);
        assert!(b.meeting(&second.id).is_none(), "il secondo aspetta il primo");
        std::fs::rename(&held, &one).unwrap();
        b.sync(&dir);
        assert!(b.meeting(&first.id).is_some() && b.meeting(&second.id).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_belongs_to_one_vault() {
        let dir = folder();
        let _a = Mac::new("aaa", &dir);
        // un altro vault, che si sincronizzava già altrove
        let other = Db::open_in_memory().unwrap();
        state_set(other.conn(), "vault_uid", "un-altro-vault").unwrap();
        assert!(enable(&other, &dir).is_err());
        // una cartella piena di altre cose
        let busy = folder();
        std::fs::write(busy.join("foto.jpg"), "x").unwrap();
        assert!(enable(&Db::open_in_memory().unwrap(), &busy).is_err());
        // spento il sync, le modifiche non si annotano più
        let db = Db::open_in_memory().unwrap();
        let empty = folder();
        enable(&db, &empty).unwrap();
        disable(&db).unwrap();
        db.create_meeting("Dopo", None, &[], None).unwrap();
        let pending: i64 = db.conn().query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
        assert_eq!(pending, 0);
        for d in [dir, busy, empty] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Un giro in cui le modifiche di questo Mac aspettano ancora una pausa.
    fn quiet_turn(mac: &Mac, dir: &Path) -> Vec<String> {
        let plan = begin(mac.db.conn(), mac.id, dir, false).unwrap();
        let batches = read_logs(dir, mac.id, &plan.seen).unwrap();
        finish(&mac.db, mac.id, dir, &plan, batches, None).unwrap()
    }

    #[test]
    fn changes_wait_for_a_pause_and_are_not_covered_by_an_incoming_one() {
        let dir = folder();
        let a = Mac::new("aaa", &dir);
        let m = a.db.create_meeting("Piano", None, &[], None).unwrap();
        a.db.update_meeting(&m.id, None, Some("base"), None, None).unwrap();
        a.sync(&dir);
        let b = Mac::new("bbb", &dir);
        b.sync(&dir);

        // b sta scrivendo: finché non si ferma non parte nessun file
        b.db.update_meeting(&m.id, None, Some("note di b, in corso"), None, None).unwrap();
        quiet_turn(&b, &dir);
        quiet_turn(&b, &dir);
        assert!(!dir.join("log/bbb").exists(), "nessun file mentre si scrive");
        let pending: i64 = b.db.conn().query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
        assert!(pending > 0, "la modifica resta annotata");

        // intanto a cambia la stessa nota: b scrive la sua prima di applicare quella di a
        a.db.update_meeting(&m.id, None, Some("note di a"), None, None).unwrap();
        a.sync(&dir);
        std::thread::sleep(Duration::from_millis(5));
        quiet_turn(&b, &dir);
        assert!(dir.join("log/bbb/0000000001.jsonl").exists(), "quello che arriva fa partire quello che aspettava");
        assert_eq!(b.meeting(&m.id).unwrap().notes_md, "note di b, in corso");
        let kept: String = b.db.conn().query_row("SELECT value FROM sync_conflicts WHERE meeting_id = ?1", [&m.id], |r| r.get(0)).unwrap();
        assert_eq!(kept, "note di a", "la versione di a non si perde");
        a.sync(&dir);
        assert_eq!(a.meeting(&m.id).unwrap().notes_md, "note di b, in corso");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn changes_leave_after_a_pause_or_after_waiting_too_long() {
        let s = Duration::from_secs;
        assert!(!wait_over(s(10), s(10)), "si sta ancora scrivendo");
        assert!(wait_over(QUIET, s(40)), "ci si è fermati");
        assert!(!wait_over(s(1), MAX_WAIT - s(1)));
        assert!(wait_over(s(1), MAX_WAIT), "si scrive senza sosta: parte lo stesso");
    }

    #[test]
    fn every_file_still_to_download_is_asked_for_at_once() {
        let dir = std::env::temp_dir().join(format!("granello-sync-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let folder = dir.as_path();
        std::fs::write(folder.join("0000000001.jsonl"), "").unwrap();
        std::fs::write(folder.join(".0000000002.jsonl.icloud"), "").unwrap();
        std::fs::write(folder.join("0000000003.jsonl"), "").unwrap();
        std::fs::write(folder.join(".0000000005.jsonl.icloud"), "").unwrap();
        std::fs::write(folder.join(".0000000004.jsonl.icloud"), "").unwrap();
        std::fs::write(folder.join(".0000000006.tmp"), "").unwrap();
        let names = |first| -> Vec<String> {
            to_fetch(folder, first).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect()
        };
        // i segnaposto, in ordine e con il nome vero; i file già scaricati no
        assert_eq!(names(1), ["0000000002.jsonl", "0000000004.jsonl", "0000000005.jsonl"]);
        // quelli già letti non si chiedono
        assert_eq!(names(5), ["0000000005.jsonl"]);
        assert!(to_fetch(&folder.join("non-esiste"), 1).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_status_says_which_file_of_which_mac_is_awaited() {
        let dir = folder();
        // nomi solo di questo test: l'attesa si tiene per dispositivo
        let a = Mac::new("attesa-a", &dir);
        a.db.create_meeting("Uno", None, &[], None).unwrap();
        a.sync(&dir);
        a.db.create_meeting("Due", None, &[], None).unwrap();
        a.sync(&dir);
        let one = dir.join("log/attesa-a/0000000001.jsonl");
        let held = dir.join("trattenuto");
        std::fs::rename(&one, &held).unwrap();

        let b = Mac::new("attesa-b", &dir);
        b.sync(&dir);
        let mine: HashSet<String> = ["attesa-b".to_string()].into();
        let list = peers(&dir, &mine, "attesa-b", &cursors(b.db.conn()).unwrap());
        assert_eq!(list.len(), 1, "b non ha ancora scritto niente");
        let p = &list[0];
        assert_eq!((p.device.as_str(), p.me, p.files, p.read), ("attesa-a", false, 2, 0));
        assert!(p.last_write.is_some());
        let w = p.waiting.as_ref().expect("si aspetta il primo file");
        assert_eq!((w.seq, w.why.as_str()), (1, "manca"));

        std::fs::rename(&held, &one).unwrap();
        b.sync(&dir);
        let list = peers(&dir, &mine, "attesa-b", &cursors(b.db.conn()).unwrap());
        assert_eq!((list[0].read, list[0].waiting.is_none()), (2, true));
        let _ = std::fs::remove_dir_all(dir);
    }
}
