//! Cosa mostra la home di ogni evento: se di solito in quella serie non si prendono note, e
//! quale nota conviene rileggere prima di cominciare.
//!
//! Regole semplici, niente modelli e niente statistiche: tutto si legge dal calendario e dai
//! titoli delle note, e ogni collegamento dice perché c'è. Se il legame è debole non si propone
//! niente.

use crate::models::{CalendarEvent, RelatedNote, RelatedReason};
use chrono::{Local, TimeZone};
use std::collections::HashSet;

/// Il tipo delle proposte scartate con «Non c'entra».
pub const DISMISSAL: &str = "event";

/// Quanto indietro si guarda nel calendario per capire in quali serie si prendono note.
pub const HISTORY_DAYS: i64 = 60;

/// Di una serie contano le ultime volte, e quante al massimo possono avere note.
const LAST_TIMES: usize = 5;
const QUIET_NOTES: usize = 1;

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
/// Gli eventi finiti da meno di così restano nell'elenco.
const JUST_ENDED: i64 = 12 * 60 * MINUTE;
/// Quanto prima di un evento se ne cerca la nota collegata.
const SOON: i64 = 60 * MINUTE;
/// Una parola in comune basta solo con una nota recente.
const WORD_DAYS: i64 = 30;
/// Una parola che sta in più titoli diversi di così non dice di cosa parla l'evento.
const COMMON_TITLES: usize = 4;

/// Parole dei titoli che dicono che tipo di riunione è, non di cosa parla.
const GENERIC: &[&str] = &[
    // italiano
    "aggiornamento",
    "allineamento",
    "altro",
    "appuntamento",
    "avanzamento",
    "breve",
    "chiamata",
    "colloquio",
    "con",
    "confronto",
    "dei",
    "del",
    "della",
    "delle",
    "demo",
    "discussione",
    "gli",
    "giornaliero",
    "gruppo",
    "incontro",
    "mensile",
    "modulo",
    "nel",
    "nella",
    "note",
    "nuova",
    "nuovo",
    "oggi",
    "per",
    "pianificazione",
    "plenaria",
    "presentazione",
    "progetto",
    "prova",
    "punto",
    "retrospettiva",
    "revisione",
    "riunione",
    "senza",
    "settimana",
    "settimanale",
    "stima",
    "sui",
    "sul",
    "sulla",
    "team",
    "titolo",
    "tra",
    "una",
    // inglese
    "and",
    "call",
    "catch",
    "check",
    "daily",
    "demo",
    "discussion",
    "for",
    "from",
    "grooming",
    "kickoff",
    "meeting",
    "monthly",
    "new",
    "planning",
    "presentation",
    "project",
    "refinement",
    "retro",
    "retrospective",
    "review",
    "session",
    "sprint",
    "stand",
    "standup",
    "status",
    "sync",
    "the",
    "untitled",
    "update",
    "weekly",
    "with",
    "workshop",
    // giorni
    "lunedì",
    "martedì",
    "mercoledì",
    "giovedì",
    "venerdì",
    "sabato",
    "domenica",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Una nota, per quello che serve a collegarla a un evento.
#[derive(Debug, Clone)]
pub struct NoteRef {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub event_id: Option<String>,
}

/// La serie di un evento: l'UID del calendario, uguale per tutte le sue volte. L'id è
/// `<uid>@<inizio>`, e anche l'UID può contenere una `@`.
fn series(event_id: &str) -> Option<&str> {
    event_id.rsplit_once('@').map(|(uid, _)| uid).filter(|uid| !uid.is_empty())
}

/// Un titolo per confrontarlo con un altro: minuscolo, con gli spazi in ordine.
fn title_key(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Il titolo senza i prefissi tra quadre (`[Team] Riunione`): dicono di chi è, non di cosa parla.
fn without_tags(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(start) = rest.find('[') {
        let Some(end) = rest[start..].find(']') else { break };
        out.push_str(&rest[..start]);
        out.push(' ');
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

/// Le parole di un titolo che dicono di cosa parla, com'erano scritte.
fn subject_words(title: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in without_tags(title).split(|c: char| !c.is_alphanumeric()) {
        let lower = word.to_lowercase();
        if word.chars().count() >= 3
            && word.chars().any(char::is_alphabetic)
            && !GENERIC.contains(&lower.as_str())
            && !out.iter().any(|w| w.to_lowercase() == lower)
        {
            out.push(word.to_string());
        }
    }
    out
}

fn same_day(a: i64, b: i64) -> bool {
    let day = |ms: i64| Local.timestamp_millis_opt(ms).single().map(|d| d.date_naive());
    day(a) == day(b)
}

/// Se per quella volta c'è una nota: quella aperta dall'evento, una con lo stesso titolo nello
/// stesso giorno, o una cominciata durante l'evento senza passare dal calendario.
fn noted(event: &CalendarEvent, notes: &[NoteRef]) -> bool {
    let title = title_key(&event.title);
    notes.iter().any(|n| {
        n.event_id.as_deref() == Some(event.id.as_str())
            || (same_day(n.created_at, event.start) && title_key(&n.title) == title)
            || (n.event_id.is_none() && (event.start..event.end).contains(&n.created_at))
    })
}

/// Una serie dove di solito non si prendono note: nelle ultime cinque volte, al massimo una.
/// Contano solo le volte da quando si aprono note dal calendario: a chi ha appena cominciato
/// non si nasconde niente.
fn is_quiet(event: &CalendarEvent, all: &[CalendarEvent], notes: &[NoteRef], now: i64) -> bool {
    let Some(uid) = series(&event.id) else { return false };
    let Some(since) = notes.iter().filter(|n| n.event_id.is_some()).map(|n| n.created_at).min() else { return false };
    if event.meeting_id.is_some() {
        return false;
    }
    let mut past: Vec<&CalendarEvent> = all.iter().filter(|e| e.end <= now && e.start >= since && series(&e.id) == Some(uid)).collect();
    past.sort_by_key(|e| std::cmp::Reverse(e.start));
    past.truncate(LAST_TIMES);
    past.len() == LAST_TIMES && past.iter().filter(|e| noted(e, notes)).count() <= QUIET_NOTES
}

/// La nota da rileggere prima di un evento: l'ultima della stessa serie, poi l'ultima con lo
/// stesso titolo, poi una recente che ha nel titolo le stesse parole.
fn related(event: &CalendarEvent, notes: &[NoteRef], dismissed: &HashSet<String>) -> Option<RelatedNote> {
    let uid = series(&event.id).unwrap_or(&event.id);
    let key = |n: &NoteRef| format!("{uid}|{}", n.id);
    let mut before: Vec<&NoteRef> = notes
        .iter()
        .filter(|n| n.created_at < event.start && event.meeting_id.as_deref() != Some(n.id.as_str()))
        .filter(|n| n.event_id.as_deref() != Some(event.id.as_str()))
        .collect();
    before.sort_by_key(|n| std::cmp::Reverse(n.created_at));
    let found = |n: &NoteRef, reason, word| RelatedNote {
        meeting_id: n.id.clone(),
        title: n.title.clone(),
        created_at: n.created_at,
        reason,
        word,
        dismiss_key: key(n),
    };

    // di una serie o di un titolo interessa solo l'ultima nota: se quella non c'entra, le più
    // vecchie c'entrano ancora meno
    let same_series = |n: &NoteRef| series(&event.id).is_some() && n.event_id.as_deref().and_then(series) == Some(uid);
    if let Some(n) = before.iter().find(|n| same_series(n)).filter(|n| !dismissed.contains(&key(n))) {
        return Some(found(n, RelatedReason::Series, None));
    }
    before.retain(|n| !same_series(n));
    let title = title_key(&event.title);
    if let Some(n) = before.iter().find(|n| title_key(&n.title) == title).filter(|n| !dismissed.contains(&key(n))) {
        return Some(found(n, RelatedReason::Title, None));
    }

    let recent: Vec<(&NoteRef, Vec<String>)> = before
        .iter()
        .filter(|n| n.created_at >= event.start - WORD_DAYS * DAY)
        .map(|n| (*n, subject_words(&n.title).iter().map(|w| w.to_lowercase()).collect()))
        .collect();
    let telling: Vec<String> = subject_words(&event.title)
        .into_iter()
        .filter(|w| {
            let lower = w.to_lowercase();
            let titles: HashSet<String> = recent.iter().filter(|(_, ws)| ws.contains(&lower)).map(|(n, _)| title_key(&n.title)).collect();
            (1..=COMMON_TITLES).contains(&titles.len())
        })
        .collect();
    let mut best: Option<(usize, &NoteRef, &String)> = None;
    for (n, ws) in &recent {
        // lo stesso titolo è già stato guardato sopra: qui arriva solo se è stato scartato
        if dismissed.contains(&key(n)) || title_key(&n.title) == title {
            continue;
        }
        let common: Vec<&String> = telling.iter().filter(|w| ws.contains(&w.to_lowercase())).collect();
        // dalla più recente: a pari parole resta la prima
        if let Some(word) = common.first().filter(|_| best.is_none_or(|(most, _, _)| common.len() > most)) {
            best = Some((common.len(), n, word));
        }
    }
    best.map(|(_, n, word)| found(n, RelatedReason::Word, Some(word.clone())))
}

/// Gli eventi per la home, da tutti quelli letti (passati compresi): restano quelli appena finiti
/// e quelli che vengono, ognuno con la sua nota, se è di una serie senza note e cosa rileggere.
pub fn prepare(all: Vec<CalendarEvent>, notes: &[NoteRef], dismissed: &HashSet<String>, now: i64) -> Vec<CalendarEvent> {
    let mut out: Vec<CalendarEvent> = all.iter().filter(|e| e.end > now - JUST_ENDED).cloned().collect();
    for e in &mut out {
        e.meeting_id =
            notes.iter().filter(|n| n.event_id.as_deref() == Some(e.id.as_str())).max_by_key(|n| n.created_at).map(|n| n.id.clone());
        e.quiet = is_quiet(e, &all, notes, now);
        if !e.quiet && e.end > now && e.start < now + SOON {
            e.related = related(e, notes, dismissed);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * MINUTE;
    /// Un mezzogiorno qualunque, lontano dai cambi d'ora.
    fn noon() -> i64 {
        Local.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap().timestamp_millis()
    }

    fn event(uid: &str, title: &str, start: i64) -> CalendarEvent {
        CalendarEvent {
            id: format!("{uid}@{}", start / 1000),
            title: title.into(),
            start,
            end: start + HOUR,
            attendees: vec![],
            emails: vec![],
            people: vec![],
            location: None,
            meeting_id: None,
            calendar_id: String::new(),
            quiet: false,
            related: None,
        }
    }

    fn note(id: &str, title: &str, created_at: i64, event: Option<&CalendarEvent>) -> NoteRef {
        NoteRef { id: id.into(), title: title.into(), created_at, event_id: event.map(|e| e.id.clone()) }
    }

    fn none() -> HashSet<String> {
        HashSet::new()
    }

    #[test]
    fn the_last_note_of_the_series_comes_first() {
        let now = noon();
        let next = event("abc@example.com", "Punto Nord", now + HOUR / 2);
        let last = event("abc@example.com", "Punto Nord", now - 7 * DAY);
        let older = event("abc@example.com", "Punto Nord", now - 14 * DAY);
        let notes = [
            note("parola", "Contratto Nord", now - DAY, None),
            // rinominata: la serie la riconosce lo stesso
            note("ultima", "Nord, sconto", last.start, Some(&last)),
            note("vecchia", "Punto Nord", older.start, Some(&older)),
        ];
        let r = related(&next, &notes, &none()).unwrap();
        assert_eq!((r.meeting_id.as_str(), r.reason), ("ultima", RelatedReason::Series));

        // scartata l'ultima della serie non si scende a quelle più vecchie della serie
        let r = related(&next, &notes, &HashSet::from([r.dismiss_key])).unwrap();
        assert_eq!((r.meeting_id.as_str(), r.reason), ("parola", RelatedReason::Word));
        // senza una serie in comune basta lo stesso titolo
        let moved = event("nuova-serie", "punto  nord", now + HOUR / 2);
        let r = related(&moved, &notes, &none()).unwrap();
        assert_eq!((r.meeting_id.as_str(), r.reason), ("vecchia", RelatedReason::Title));
    }

    #[test]
    fn a_word_links_only_when_it_says_something() {
        let now = noon();
        let next = event("x", "[Team] Review modulo decorsi Ortles", now + HOUR / 2);
        let by_word = [note("a", "Ortles allineamento", now - DAY, None), note("b", "Stime ortles", now - 10 * DAY, None)];
        let r = related(&next, &by_word, &none()).unwrap();
        assert_eq!((r.meeting_id.as_str(), r.reason, r.word.as_deref()), ("a", RelatedReason::Word, Some("Ortles")));
        assert_eq!(related(&next, &by_word, &HashSet::from([r.dismiss_key])).unwrap().meeting_id, "b");

        // il prefisso del team e le parole generiche non collegano, e nemmeno una nota vecchia
        let weak = [
            note("a", "[Team] Presentazione del portale", now - DAY, None),
            note("b", "Review del modulo fatture", now - DAY, None),
            note("c", "Ortles allineamento", now - 40 * DAY, None),
        ];
        assert_eq!(related(&next, &weak, &none()), None);

        // una parola che sta dappertutto non dice di cosa parla l'evento
        let everywhere: Vec<NoteRef> = (0..5).map(|i| note(&i.to_string(), &format!("Ortles {i}"), now - DAY, None)).collect();
        assert_eq!(related(&next, &everywhere, &none()), None);
    }

    #[test]
    fn the_note_of_the_event_itself_is_not_related() {
        let now = noon();
        let next = event("x", "Punto Ortles", now + HOUR / 2);
        let notes = [note("sua", "Punto Ortles", now - HOUR, Some(&next))];
        let out = prepare(vec![next], &notes, &none(), now);
        assert_eq!(out[0].meeting_id.as_deref(), Some("sua"));
        assert_eq!(out[0].related, None);
    }

    #[test]
    fn a_series_without_notes_becomes_quiet() {
        let now = noon();
        let days =
            |range: std::ops::RangeInclusive<i64>| range.map(|d| event("standup", "Standup", now + HOUR - d * DAY)).collect::<Vec<_>>();
        // da domani a sei giorni fa: cinque volte già passate, più oggi che deve ancora cominciare
        let all = days(-1..=5);
        let other = event("altro", "Altro", now - 20 * DAY);
        let started = note("prima", "Altro", other.start, Some(&other));
        let quiet = |all: &[CalendarEvent], notes: &[NoteRef]| {
            let out = prepare(all.to_vec(), notes, &none(), now);
            out.into_iter().filter(|e| e.start > now).map(|e| e.quiet).collect::<Vec<_>>()
        };
        assert_eq!(quiet(&all, std::slice::from_ref(&started)), [true, true]);

        // una nota sola non basta a toglierla, due sì: anche senza passare dal calendario
        let one = note("uno", "Standup", all[2].start, Some(&all[2]));
        let two = note("due", "Nota", all[3].start + 5 * MINUTE, None);
        assert_eq!(quiet(&all, &[started.clone(), one.clone()]), [true, true]);
        assert_eq!(quiet(&all, &[started.clone(), one, two]), [false, false]);

        // con la nota già aperta per oggi, oggi torna in vista
        let today = note("oggi", "Standup", now - HOUR, Some(&all[1]));
        assert_eq!(quiet(&all, &[started, today]), [true, false]);

        // chi non ha mai aperto note dal calendario, o ha appena cominciato, vede tutto
        assert_eq!(quiet(&all, &[]), [false, false]);
        assert_eq!(quiet(&all, &[note("ieri", "Altro", now - DAY, Some(&other))]), [false, false]);
    }

    #[test]
    fn only_near_events_get_a_related_note() {
        let now = noon();
        let notes = [note("a", "Ortles", now - DAY, None)];
        let all = vec![
            event("finito", "Punto Ortles", now - 2 * HOUR),
            event("corso", "Punto Ortles", now - HOUR / 2),
            event("vicino", "Punto Ortles", now + HOUR / 2),
            event("lontano", "Punto Ortles", now + 3 * HOUR),
            event("vecchio", "Punto Ortles", now - 3 * DAY),
        ];
        let out = prepare(all, &notes, &none(), now);
        let linked: Vec<(&str, bool)> = out.iter().map(|e| (series(&e.id).unwrap(), e.related.is_some())).collect();
        assert_eq!(linked, [("finito", false), ("corso", true), ("vicino", true), ("lontano", false)]);
    }
}
