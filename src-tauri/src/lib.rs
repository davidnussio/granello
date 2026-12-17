// prima degli altri moduli: definisce le macro trf!/tra! che usano
#[macro_use]
mod i18n;
mod imports;
mod items;

mod attachments;
mod audio;
mod calendar;
#[cfg(test)]
mod certification;
mod cloud;
mod commands;
mod contacts;
mod db;
mod decode;
mod demo;
mod gladia;
mod home;
mod keep;
mod llm;
mod mcp;
mod models;
mod note_syntax;
mod obsidian;
mod preview;
mod prompts;
mod recordings;
#[cfg(target_os = "macos")]
mod schedule;
mod screen;
mod secrets;
#[cfg(test)]
mod speaker_bench;
mod sync;
mod transcribe;
mod updater;
mod vaults;
mod vocabulary;

use commands::AppState;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Tempo massimo concesso alla chiusura per finire di trascrivere l'audio in coda.
const QUIT_DRAIN_TIMEOUT: Duration = Duration::from_secs(120);

/// `granello mcp`: il server MCP per gli assistenti AI (vedi `mcp`). Non passa da Tauri: niente
/// finestra, istanza singola, log o microfono, e gira anche accanto all'app aperta.
pub fn run_mcp(args: &[String]) -> i32 {
    mcp::run(args)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // deve essere il primo plugin: una seconda istanza aprirebbe lo stesso database
        // e contenderebbe il microfono
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // se l'avvio non è riuscito la finestra resta nascosta: c'è già il messaggio
            if app.try_state::<AppState>().is_none() {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(2_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // la finestra riapre con dimensione e posizione dell'ultima volta (anche ingrandita o a
        // tutto schermo); senza VISIBLE e DECORATIONS, che restano quelli della configurazione
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags({
                    use tauri_plugin_window_state::StateFlags;
                    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED | StateFlags::FULLSCREEN
                })
                .build(),
        )
        .setup(|app| {
            // prima del database: se non si apre, il messaggio segue la lingua del sistema
            i18n::set(i18n::resolve("system"));
            if let Err(e) = setup(app) {
                startup_failed(app.handle(), &e.to_string());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_meetings,
            commands::set_demo_card_hidden,
            sync::sync_status,
            sync::pick_sync_dir,
            sync::enable_sync,
            sync::disable_sync,
            sync::sync_now,
            sync::sync_reread,
            imports::list_files,
            imports::delete_file,
            imports::pick_import_dir,
            imports::scan_obsidian,
            imports::import_obsidian,
            imports::list_imports,
            imports::undo_import,
            commands::get_meeting,
            commands::create_meeting,
            commands::update_meeting,
            commands::update_meeting_meta,
            commands::delete_meeting,
            commands::set_meeting_privacy,
            commands::redact_transcript,
            commands::review_transcript,
            commands::recordings_info,
            commands::list_recordings,
            commands::delete_recording,
            commands::trim_recording,
            commands::merge_recordings,
            commands::recording_waveform,
            commands::pick_recordings_dir,
            commands::kept_audio,
            commands::discard_audio,
            commands::refine_transcript,
            commands::rename_speaker,
            commands::set_speaker,
            commands::correct_transcript,
            commands::current_speakers,
            commands::assign_speaker,
            commands::list_tags,
            commands::tag_meetings,
            commands::print_window,
            commands::list_items,
            commands::set_action_done,
            commands::demo_status,
            commands::load_demo,
            commands::remove_demo,
            commands::list_projects,
            vaults::list_vaults,
            vaults::show_calendar_in_vault,
            vaults::pick_vault_dir,
            vaults::create_vault,
            vaults::update_vault,
            vaults::remove_vault,
            vaults::open_vault,
            commands::save_project,
            commands::archive_project,
            commands::delete_project,
            commands::set_meetings_project,
            commands::list_groups,
            commands::save_group,
            commands::change_group_members,
            commands::delete_group,
            commands::set_meetings_pinned,
            commands::update_person,
            commands::merge_people,
            commands::possible_duplicates,
            commands::suggested_groups,
            commands::add_group_to_meetings,
            commands::contacts_access,
            commands::request_contacts_access,
            commands::pick_vcard,
            commands::export_people,
            commands::list_dismissals,
            commands::dismiss,
            commands::add_people,
            commands::fill_emails_from_contacts,
            commands::list_people,
            commands::delete_person,
            commands::suggest_people,
            commands::calendar_match,
            commands::list_audio_devices,
            commands::start_recording,
            schedule::scheduled_recordings,
            schedule::schedule_recording,
            schedule::unschedule_recording,
            commands::stop_recording,
            commands::import_audio,
            commands::set_system_device,
            commands::recording_status,
            commands::recording_position,
            commands::enhance_notes,
            commands::fill_moments,
            commands::ai_assist,
            commands::write_notes,
            commands::draft_theme,
            commands::draft_template,
            commands::dictation_start,
            commands::dictation_take,
            commands::dictation_stop,
            commands::cancel_stream,
            commands::get_chat,
            commands::clear_chat,
            commands::chat,
            commands::save_chat_answer,
            commands::list_templates,
            commands::save_template,
            commands::delete_template,
            commands::get_settings,
            commands::save_settings,
            commands::app_info,
            commands::log_frontend_error,
            commands::has_api_key,
            commands::ai_ready,
            commands::system_time_format,
            commands::list_provider_models,
            commands::set_api_key,
            cloud::cloud_api_url,
            cloud::cloud_connect,
            cloud::cloud_connect_cancel,
            cloud::cloud_status,
            cloud::cloud_disconnect,
            commands::list_whisper_models,
            commands::download_whisper_model,
            commands::delete_whisper_model,
            commands::upcoming_events,
            commands::save_attachment,
            commands::pick_attachment,
            commands::capture_screenshot,
            commands::list_displays,
            commands::discard_attachment,
            commands::read_attachment,
            commands::open_attachment,
            commands::link_title,
        ])
        .build(tauri::generate_context!())
        .expect("errore nell'avvio di Granello");

    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            finish_recording_before_exit(app);
        }
        if matches!(event, tauri::RunEvent::Exit) {
            // le modifiche che aspettavano una pausa partono prima di chiudere
            if let Some(state) = app.try_state::<AppState>() {
                sync::write_pending(&state);
            }
            // libera il vault aperto: senza, gli altri computer lo vedrebbero ancora occupato
            if let Some(state) = app.try_state::<AppState>() {
                state.vault.write().lock.take();
            }
        }
    });
}

/// Apre il database principale e il vault, prepara lo stato e avvia i lavori in sottofondo.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let models_dir = data_dir.join("models");
    std::fs::create_dir_all(&models_dir)?;
    let db = db::Db::open(&data_dir.join("granello.sqlite"))?;
    match db.recover_interrupted() {
        Ok(0) => {}
        Ok(n) => log::warn!("{n} meeting erano rimasti in registrazione: chiusi e reindicizzati"),
        Err(e) => log::error!("recupero dei meeting interrotti: {e}"),
    }
    // lingua dell'interfaccia: dalle impostazioni, altrimenti quella del sistema
    let ui_language = db.get_settings().map(|s| s.ui_language).unwrap_or_default();
    i18n::set(i18n::resolve(&ui_language));
    db.seed_templates()?;
    log::info!("Granello {} avviato (lingua {:?})", env!("CARGO_PKG_VERSION"), i18n::lang());
    // il vault che era aperto l'ultima volta, o il principale
    let (vault_db, vault) = vaults::startup(&db, &data_dir)?;
    app.manage(AppState {
        db: Arc::new(Mutex::new(vault_db)),
        main: Arc::new(Mutex::new(db)),
        vault: parking_lot::RwLock::new(vault),
        data_dir,
        models_dir,
        transcribers: Arc::new(Default::default()),
        session: Mutex::new(None),
        dictation: Mutex::new(None),
        calendar: tokio::sync::Mutex::new(Default::default()),
        downloading: Mutex::new(Default::default()),
        http: commands::http_client(Duration::from_secs(120)),
        llm_http: commands::http_client(Duration::from_secs(600)),
        streams: Mutex::new(Default::default()),
        working: Arc::new(Default::default()),
    });
    {
        let state = app.state::<AppState>();
        let settings = state.main.lock().get_settings().unwrap_or_default();
        commands::allow_recordings_dir(app.handle(), &state.vault_dir(), state.chosen_recordings(&settings));
    }
    spawn_calendar_watcher(app.handle().clone());
    schedule::spawn(app.handle().clone());
    updater::spawn_check(app.handle().clone());
    sync::spawn(app.handle().clone());
    spawn_outside_writes_watcher(app.handle().clone());
    Ok(())
}

/// Un assistente AI con la scrittura accesa (`granello mcp`) salva note nel database del vault
/// da un altro processo. Ogni due secondi si guarda se il database è cambiato da fuori: se sì,
/// l'interfaccia ricarica elenco e nota aperta come dopo un sync.
fn spawn_outside_writes_watcher(app: tauri::AppHandle) {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    std::thread::spawn(move || {
        // il vault guardato, la versione del suo database e da quando cercare le note cambiate
        let mut last: Option<(String, i64)> = None;
        let mut since = now();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let state = app.state::<AppState>();
            let vault = state.vault.read().id.clone();
            let checked = now();
            let touched = {
                let db = state.db.lock();
                let Ok(version) = db.data_version() else { continue };
                let changed = last.as_ref().is_some_and(|(id, before)| *id == vault && *before != version);
                last = Some((vault, version));
                // un margine per gli orologi: chi scrive gira sullo stesso computer, ma salva un attimo prima
                if changed {
                    db.changed_since(since - 5_000).unwrap_or_default()
                } else {
                    Vec::new()
                }
            };
            since = checked;
            if !touched.is_empty() {
                let _ = app.emit("vault-synced", touched);
            }
        }
    });
}

/// Granello non può partire (per esempio il database viene da una versione più recente): lo
/// dice in una finestra ed esce. Un errore restituito dal setup chiuderebbe l'app di colpo,
/// senza messaggio.
fn startup_failed(app: &tauri::AppHandle, error: &str) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    log::error!("avvio non riuscito: {error}");
    // senza stato l'interfaccia non funzionerebbe: la finestra resta nascosta
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    let handle = app.clone();
    app.dialog()
        .message(error)
        .title(i18n::tr("Granello non si è avviato", "Granello could not start"))
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCustom(i18n::tr("Esci", "Quit").to_string()))
        .show(move |_| handle.exit(1));
}

/// Se si esce a registrazione in corso, ferma la cattura e finisce di trascrivere
/// quello che è già stato registrato, così il meeting non perde la coda.
fn finish_recording_before_exit(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(session) = state.session.lock().take() else {
        return;
    };
    let id = session.meeting_id.clone();
    log::info!("uscita con registrazione in corso ({id}): completo la trascrizione");
    if !session.finish(QUIT_DRAIN_TIMEOUT) {
        log::warn!("trascrizione di {id} non completata entro il tempo limite");
        // il thread di trascrizione non ha potuto chiudere il meeting: lo si fa qui
        if let Err(e) = state.db.lock().mark_ended(&id) {
            log::error!("chiusura meeting {id}: {e}");
        }
    }
}

/// Ogni 30s: aggiorna il calendario (cache 10 min) e notifica i meeting in partenza.
fn spawn_calendar_watcher(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let state = app.state::<AppState>();
            if let Ok(true) = commands::refresh_calendar(&state, false).await {
                let _ = app.emit("calendar-updated", ());
            }
            let before_min = state.main.lock().get_settings().map(|s| s.notify_before_min).unwrap_or(1);
            let now = chrono::Utc::now().timestamp_millis();
            let events = commands::current_events(&state).await;
            let mut cal = state.calendar.lock().await;
            for e in events {
                let until = e.start - now;
                if until <= before_min * 60_000 && until > -60_000 && cal.notified.insert(e.id.clone()) {
                    let _ = app
                        .notification()
                        .builder()
                        .title(trf!("Sta per iniziare: {}", "Starting soon: {}", e.title))
                        .body(i18n::tr(
                            "Apri Granello e premi Registra per prendere le note.",
                            "Open Granello and press Record to take notes.",
                        ))
                        .show();
                    let _ = app.emit("meeting-starting", e);
                }
            }
            drop(cal);
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}
