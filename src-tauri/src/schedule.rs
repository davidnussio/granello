//! Registrazioni programmate: la nota di una riunione che deve ancora cominciare registra da sola
//! all'ora d'inizio. La programmazione sta nel vault aperto (tabella locale, fuori dal sync) e un
//! giro ogni pochi secondi avvia quelle arrivate all'ora.

use crate::commands::{self, err, AppState, CmdResult};
use crate::i18n::tr;
use crate::models::ScheduledRecording;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

/// Ogni quanto si guarda se una registrazione deve partire.
const TICK: Duration = Duration::from_secs(5);
/// Oltre questo ritardo (Mac in stop, Granello chiuso) non si parte più da soli: si avvisa.
const LATE_MS: i64 = 5 * 60_000;

/// Cosa fare con una registrazione programmata arrivata all'ora.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Due {
    /// Si avvia.
    Start,
    /// Su questa nota si sta già registrando: niente da fare.
    AlreadyRecording,
    /// Si sta registrando un'altra nota: non la si ferma da soli, si chiede.
    Busy,
    /// L'ora è passata da troppo: non parte, si avvisa.
    Missed,
    /// L'evento non c'è più nel calendario (cancellato o spostato): non parte, si avvisa.
    Cancelled,
}

/// La decisione, separata da database e audio per poterla provare.
/// `event_found`: l'evento c'è ancora tra quelli del calendario; `calendar_ok`: i calendari si
/// sono letti senza errori (se no un evento che manca non vuol dire che sia stato cancellato).
/// `session`: la nota che si sta registrando, se ce n'è una.
pub(crate) fn decide(s: &ScheduledRecording, now: i64, event_found: bool, calendar_ok: bool, session: Option<&str>) -> Due {
    if session == Some(s.meeting_id.as_str()) {
        return Due::AlreadyRecording;
    }
    if now - s.start_at > LATE_MS {
        return Due::Missed;
    }
    if !event_found && calendar_ok {
        return Due::Cancelled;
    }
    if session.is_some() {
        return Due::Busy;
    }
    Due::Start
}

/// Avvisa l'interfaccia che l'elenco delle programmazioni è cambiato.
pub(crate) fn changed(app: &AppHandle) {
    let _ = app.emit("scheduled-recordings-changed", ());
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Le registrazioni programmate nel vault aperto.
#[tauri::command]
pub fn scheduled_recordings(state: State<AppState>) -> CmdResult<Vec<ScheduledRecording>> {
    state.db.lock().scheduled_recordings().map_err(err)
}

/// Programma la registrazione della nota all'inizio del suo evento.
#[tauri::command]
pub async fn schedule_recording(app: AppHandle, state: State<'_, AppState>, meeting_id: String) -> CmdResult<ScheduledRecording> {
    let event_id =
        state.db.lock().get_meeting(&meeting_id).map_err(err)?.ok_or(tr("Nota non trovata", "Note not found"))?.calendar_event_id.ok_or(
            tr(
                "Questa nota non è collegata a una riunione del calendario: premi Registra quando comincia",
                "This note isn't linked to a calendar meeting: press Record when it starts",
            ),
        )?;
    let now = chrono::Utc::now().timestamp_millis();
    let event = commands::current_events(&state).await.into_iter().find(|e| e.id == event_id).ok_or(tr(
        "La riunione non c'è più nel calendario: premi Registra quando comincia",
        "The meeting is no longer in the calendar: press Record when it starts",
    ))?;
    if event.start <= now {
        return Err(tr("La riunione è già cominciata: premi Registra", "The meeting has already started: press Record").into());
    }
    // senza modello la registrazione non partirebbe: lo si dice adesso, non all'ora d'inizio
    let settings = state.main.lock().get_settings().map_err(err)?;
    if !crate::transcribe::model_path(&state.models_dir, &settings.whisper_model).exists() {
        return Err(tr(
            "Per registrare serve il modello di trascrizione: scaricalo dalle Impostazioni",
            "Recording needs the transcription model: download it in Settings",
        )
        .into());
    }
    state.db.lock().schedule_recording(&meeting_id, &event.id, event.start).map_err(err)?;
    log::info!("registrazione programmata per {meeting_id}");
    changed(&app);
    Ok(ScheduledRecording { meeting_id, event_id: event.id, start_at: event.start })
}

/// Toglie la programmazione; la nota resta.
#[tauri::command]
pub fn unschedule_recording(app: AppHandle, state: State<AppState>, meeting_id: String) -> CmdResult<()> {
    if state.db.lock().unschedule_recording(&meeting_id).map_err(err)? {
        log::info!("registrazione programmata annullata per {meeting_id}");
        changed(&app);
    }
    Ok(())
}

/// Ogni pochi secondi avvia le registrazioni arrivate all'ora.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(TICK).await;
            let state = app.state::<AppState>();
            let now = chrono::Utc::now().timestamp_millis();
            let due: Vec<ScheduledRecording> = match state.db.lock().scheduled_recordings() {
                Ok(all) => all.into_iter().filter(|s| s.start_at <= now).collect(),
                Err(e) => {
                    log::error!("registrazioni programmate: {e}");
                    continue;
                }
            };
            for s in due {
                fire(&app, &state, s, now).await;
            }
        }
    });
}

async fn fire(app: &AppHandle, state: &AppState, s: ScheduledRecording, now: i64) {
    // una programmazione si usa una volta sola, comunque vada
    if let Err(e) = state.db.lock().unschedule_recording(&s.meeting_id) {
        log::error!("registrazione programmata {}: {e}", s.meeting_id);
        return;
    }
    changed(app);
    let Some(title) = state.db.lock().get_meeting(&s.meeting_id).ok().flatten().map(|m| m.title) else {
        return;
    };
    let event_found = commands::current_events(state).await.iter().any(|e| e.id == s.event_id);
    let calendar_ok = state.calendar.lock().await.feeds.iter().all(|f| !f.enabled || f.last_error.is_none());
    let session = state.session.lock().as_ref().map(|x| x.meeting_id.clone());
    let decision = decide(&s, now, event_found, calendar_ok, session.as_deref());
    log::info!("registrazione programmata {}: {decision:?}", s.meeting_id);
    match decision {
        Due::AlreadyRecording => {}
        Due::Missed => notify(
            app,
            tr("La registrazione programmata non è partita", "The scheduled recording didn't start"),
            &trf!(
                "{}: Granello era chiuso o il Mac in stop. Apri la nota e premi Registra.",
                "{}: Granello was closed or the Mac was asleep. Open the note and press Record.",
                title
            ),
        ),
        Due::Cancelled => notify(
            app,
            tr("Registrazione programmata annullata", "Scheduled recording cancelled"),
            &trf!(
                "{}: la riunione non c'è più nel calendario. La nota resta.",
                "{}: the meeting is no longer in the calendar. The note stays.",
                title
            ),
        ),
        Due::Busy => {
            notify(
                app,
                &trf!("Sta per iniziare: {}", "Starting soon: {}", title),
                tr(
                    "Stai già registrando un'altra nota: fermala e premi Registra in questa.",
                    "You're already recording another note: stop it and press Record in this one.",
                ),
            );
            let _ = app.emit("scheduled-recording-blocked", serde_json::json!({ "meetingId": s.meeting_id, "title": title }));
        }
        Due::Start => {
            // caricare il modello può richiedere qualche secondo
            let handle = app.clone();
            let id = s.meeting_id.clone();
            let started = tokio::task::spawn_blocking(move || {
                let state = handle.state::<AppState>();
                commands::start_session(&handle, &state, id, None)
            })
            .await
            .map_err(err)
            .and_then(|r| r);
            match started {
                Ok(()) => {
                    notify(
                        app,
                        tr("Registrazione avviata", "Recording started"),
                        &trf!("{}: è cominciata la riunione.", "{}: the meeting has started.", title),
                    );
                    let _ = app.emit("scheduled-recording-started", s.meeting_id);
                }
                Err(e) => {
                    log::error!("registrazione programmata {} non avviata: {e}", s.meeting_id);
                    notify(
                        app,
                        tr("La registrazione programmata non è partita", "The scheduled recording didn't start"),
                        &trf!("{}: {}. Apri la nota e premi Registra.", "{}: {}. Open the note and press Record.", title, e),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start_at: i64) -> ScheduledRecording {
        ScheduledRecording { meeting_id: "m".into(), event_id: "ev@1".into(), start_at }
    }

    #[test]
    fn starts_on_time_and_a_little_late() {
        assert_eq!(decide(&at(1_000), 1_000, true, true, None), Due::Start);
        assert_eq!(decide(&at(1_000), 1_000 + LATE_MS, true, true, None), Due::Start);
    }

    #[test]
    fn too_late_is_missed() {
        assert_eq!(decide(&at(1_000), 1_001 + LATE_MS, true, true, None), Due::Missed);
    }

    #[test]
    fn never_stops_another_recording() {
        assert_eq!(decide(&at(1_000), 1_000, true, true, Some("altra")), Due::Busy);
        assert_eq!(decide(&at(1_000), 1_000, true, true, Some("m")), Due::AlreadyRecording);
    }

    #[test]
    fn a_missing_event_cancels_only_when_the_calendar_answered() {
        assert_eq!(decide(&at(1_000), 1_000, false, true, None), Due::Cancelled);
        // calendario irraggiungibile: l'evento che manca non dice niente, si registra
        assert_eq!(decide(&at(1_000), 1_000, false, false, None), Due::Start);
    }
}
