import { useCallback, useEffect, useRef, useState } from "react";
import { sparkle } from "./sparkles";
import { api, errorText, on } from "./api";
import type {
  CalendarEvent,
  CalendarInfo,
  MeetingSummary,
  Group,
  Project,
  RecordingStatus,
  ScheduledRecording,
  Vault,
  View,
} from "./types";
import Sidebar from "./components/Sidebar";
import MeetingView from "./components/MeetingView";
import ChatPanel from "./components/ChatPanel";
import SettingsView from "./components/SettingsView";
import SettingsNav, { DEFAULT_SECTION } from "./components/SettingsNav";
import Home from "./components/Home";
import LibraryView from "./components/LibraryView";
import PeopleView from "./components/PeopleView";
import type { Demo } from "./components/DemoData";
import { getLang, resolveLang, setLang, t } from "./i18n";
import { isMac } from "./platform";
import { setTimeFormat } from "./format";
import { OPEN_NOTE, linkTitle } from "./editor/plugins/noteLink";

export interface SetupStatus {
  hasKey: boolean;
  hasModel: boolean;
  hasCalendar: boolean;
}

export interface Toast {
  id: number;
  text: string;
  action?: { label: string; run: () => void };
}

export default function App() {
  const [view, setView] = useState<View>({ kind: "home" });
  /** L'ultima vista prima delle impostazioni: ci si torna uscendo. */
  const beforeSettings = useRef<View>({ kind: "home" });
  /** La vista corrente, per chi la legge da un ascoltatore registrato una volta sola. */
  const viewRef = useRef<View>(view);
  viewRef.current = view;
  if (view.kind !== "settings") beforeSettings.current = view;
  const [query, setQuery] = useState("");
  // tutti i meeting (le sezioni della barra laterale) e, a parte, i risultati della ricerca:
  // con un elenco solo, una risposta di ricerca in ritardo prendeva il posto di quello intero
  const [meetings, setMeetings] = useState<MeetingSummary[]>([]);
  /** L'elenco è arrivato: prima di allora «nessuna nota» non vuol dire che non ce ne siano. */
  const [listed, setListed] = useState(false);
  const [results, setResults] = useState<MeetingSummary[]>([]);
  /** Numero dell'ultima ricerca partita: le risposte di quelle prima si scartano. */
  const searchSeq = useRef(0);
  const [events, setEvents] = useState<CalendarEvent[]>([]);
  const [calendars, setCalendars] = useState<CalendarInfo[]>([]);
  const [rec, setRec] = useState<RecordingStatus>({
    meetingId: null,
    recording: false,
    importing: false,
    pendingChunks: 0,
  });
  const [scheduled, setScheduled] = useState<ScheduledRecording[]>([]);
  const refreshScheduled = useCallback(() => {
    api
      .scheduledRecordings()
      .then(setScheduled)
      .catch(() => {});
  }, []);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const refreshGroups = useCallback(() => {
    api
      .listGroups()
      .then(setGroups)
      .catch(() => {});
  }, []);
  useEffect(() => {
    api
      .listProjects()
      .then(setProjects)
      .catch(() => {});
    refreshGroups();
  }, [refreshGroups]);
  const [vaults, setVaults] = useState<Vault[]>([]);
  useEffect(() => {
    api
      .listVaults()
      .then(setVaults)
      .catch(() => {});
  }, []);
  const vault = vaults.find((v) => v.active);
  const [setup, setSetup] = useState<SetupStatus | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  // cambiare lingua ridisegna tutta l'interfaccia: t() legge la lingua corrente
  const [, setLangState] = useState(getLang());
  const applyLang = useCallback((setting: string) => {
    setLang(resolveLang(setting));
    setLangState(getLang());
  }, []);
  // il formato dell'ora segue l'impostazione, che di default è quella di macOS
  const [, setTimeVersion] = useState(0);
  const applyTimeFormat = useCallback((setting: string) => {
    api
      .systemTimeFormat()
      .catch(() => null)
      .then((system) => {
        setTimeFormat(setting, system);
        setTimeVersion((v) => v + 1);
      });
  }, []);
  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        applyLang(s.uiLanguage);
        applyTimeFormat(s.timeFormat);
        setDemoHidden(s.hideDemoCard);
      })
      .catch(() => {});
  }, [applyLang, applyTimeFormat]);

  const toast = useCallback((text: string, action?: Toast["action"]) => {
    const id = Date.now() + Math.random();
    setToasts((list) => [...list, { id, text, action }]);
    setTimeout(() => setToasts((list) => list.filter((x) => x.id !== id)), action ? 15000 : 6000);
  }, []);

  // avvisi da punti dell'app che non ricevono `toast` (i plugin dell'editor, l'apertura dei link)
  useEffect(() => {
    const onNotify = (e: Event) => toast((e as CustomEvent<string>).detail);
    window.addEventListener("granello:notify", onNotify);
    return () => window.removeEventListener("granello:notify", onNotify);
  }, [toast]);

  // un link [[Titolo]] in una nota: apre la nota con quel titolo (la più recente, se sono più d'una)
  useEffect(() => {
    const onOpenNote = (e: Event) => {
      const title = linkTitle((e as CustomEvent<string>).detail).toLowerCase();
      api
        .listMeetings()
        .then((list) => {
          const found = list
            .filter((m) => linkTitle(m.title).toLowerCase() === title)
            .toSorted((a, b) => b.updatedAt - a.updatedAt)[0];
          if (found) setView({ kind: "meeting", id: found.id });
          else
            toast(
              t("Nessuna nota si chiama «{title}». Crea una nota con questo titolo e il link la apre.", {
                title: (e as CustomEvent<string>).detail,
              }),
            );
        })
        .catch((err) => toast(errorText(err)));
    };
    window.addEventListener(OPEN_NOTE, onOpenNote);
    return () => window.removeEventListener(OPEN_NOTE, onOpenNote);
  }, [toast]);

  /** La scheda dei dati di esempio nella Home è stata chiusa. */
  const [demoHidden, setDemoHidden] = useState(true);
  const hideDemo = () => {
    setDemoHidden(true);
    api.setDemoCardHidden(true).catch((e) => toast(errorText(e)));
    toast(t("I dati di esempio restano in Impostazioni → Dati e privacy."));
  };

  /** Cresce quando un altro dispositivo cambia il meeting aperto: lo fa ricaricare. */
  const [syncRev, setSyncRev] = useState(0);

  const refreshList = useCallback(() => {
    api
      .listMeetings()
      .then((list) => {
        setMeetings(list);
        setListed(true);
      })
      .catch((e) => toast(errorText(e)));
  }, [toast]);

  const runSearch = useCallback(() => {
    const seq = ++searchSeq.current;
    if (!query.trim()) {
      setResults([]);
      return;
    }
    api
      .listMeetings(query)
      .then((found) => {
        if (seq === searchSeq.current) setResults(found);
      })
      .catch((e) => toast(errorText(e)));
  }, [query, toast]);

  const refreshMeetings = useCallback(() => {
    refreshList();
    runSearch();
  }, [refreshList, runSearch]);

  const refreshEvents = useCallback(
    (force = false) => {
      api
        .upcomingEvents(force)
        .then((overview) => {
          setEvents(overview.events);
          setCalendars(overview.calendars);
          // un calendario che non risponde non nasconde gli altri: lo si segnala solo quando
          // l'aggiornamento l'ha chiesto l'utente
          const failed = overview.calendars.filter((c) => c.error);
          if (force && failed.length) {
            toast(
              t("Calendario: {error}", { error: failed.map((c) => `${c.name}: ${c.error}`).join(" · ") }),
            );
          }
        })
        .catch((e) => {
          if (force) toast(t("Calendario: {error}", { error: errorText(e) }));
        });
    },
    [toast],
  );

  const toggleCalendar = useCallback(
    async (id: string, shown: boolean) => {
      // risposta immediata; eventi e stato reale arrivano con l'aggiornamento
      setCalendars((cs) => cs.map((c) => (c.id === id ? { ...c, shown } : c)));
      try {
        await api.showCalendarInVault(id, shown);
      } catch (e) {
        toast(errorText(e));
      }
      refreshEvents();
    },
    [toast, refreshEvents],
  );

  const refreshRec = useCallback(() => {
    api
      .recordingStatus()
      .then(setRec)
      .catch(() => {});
  }, []);

  const refreshSetup = useCallback(() => {
    Promise.all([api.aiReady(), api.listWhisperModels(), api.getSettings()])
      .then(([hasKey, models, settings]) =>
        setSetup({
          hasKey,
          hasModel: models.some((m) => m.name === settings.whisperModel && m.downloaded),
          hasCalendar: settings.calendars.length > 0,
        }),
      )
      .catch(() => {});
  }, []);

  // ricontrolla la configurazione quando si torna dalle impostazioni
  useEffect(() => {
    if (view.kind === "home") refreshSetup();
  }, [view.kind, refreshSetup]);

  useEffect(() => void refreshList(), [refreshList]);

  // a campo vuoto la ricerca si chiude subito (e scarta le risposte ancora in arrivo); mentre
  // si scrive aspetta una pausa
  useEffect(() => {
    if (!query.trim()) return void runSearch();
    const timer = setTimeout(runSearch, 150);
    return () => clearTimeout(timer);
  }, [query, runSearch]);

  // modifiche arrivate da un altro dispositivo: elenco, progetti e, se è tra quelli toccati,
  // il meeting aperto
  useEffect(
    () =>
      on("vault-synced", (ids) => {
        refreshMeetings();
        api
          .listProjects()
          .then(setProjects)
          .catch(() => {});
        refreshGroups();
        if (view.kind === "meeting" && ids.includes(view.id)) setSyncRev((r) => r + 1);
      }),
    [view, refreshMeetings, refreshGroups],
  );

  useEffect(() => {
    refreshEvents();
    refreshRec();
    refreshScheduled();
    const iv = setInterval(() => refreshEvents(), 60_000);
    const offs = [
      on("calendar-updated", () => refreshEvents()),
      on("recording-started", refreshRec),
      on("recording-stopped", refreshRec),
      on("recording-finished", () => {
        refreshRec();
        refreshMeetings();
      }),
      on("transcription-error", (e) => toast(t("Trascrizione: {error}", { error: e.message }))),
      on("recording-warning", (e) => toast(e.message)),
      on("recording-error", (e) => {
        // il dispositivo audio è sparito: la cattura si è già fermata, si chiude la sessione
        toast(
          t("Registrazione interrotta: {error}. La parte già registrata viene trascritta.", {
            error: e.message,
          }),
        );
        api
          .stopRecording()
          .catch(() => {})
          .finally(refreshRec);
      }),
      on("scheduled-recordings-changed", refreshScheduled),
      on("scheduled-recording-started", (id) => {
        refreshRec();
        // dalla home si va alla nota che registra; da un'altra nota non ti sposta
        if (viewRef.current.kind === "home") setView({ kind: "meeting", id });
        else if (!(viewRef.current.kind === "meeting" && viewRef.current.id === id))
          toast(t("La registrazione programmata è partita."), {
            label: t("Apri"),
            run: () => setView({ kind: "meeting", id }),
          });
      }),
      on("scheduled-recording-blocked", (e) =>
        toast(
          t("Doveva partire la registrazione di «{title}», ma ne è in corso un'altra.", { title: e.title }),
          {
            label: t("Ferma e registra"),
            run: () =>
              void api
                .stopRecording()
                .then(() => api.startRecording(e.meetingId))
                .then(() => setView({ kind: "meeting", id: e.meetingId }))
                .catch((err) => toast(errorText(err)))
                .finally(refreshRec),
          },
        ),
      ),
      on("meeting-starting", (e) =>
        toast(t("Sta per iniziare: {title}", { title: e.title }), {
          label: t("Prendi note"),
          run: () => openEvent(e),
        }),
      ),
    ];
    return () => {
      clearInterval(iv);
      offs.forEach((o) => o());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // dati di esempio: meeting inventati per provare l'app, riconoscibili dall'id
  const [demoCount, setDemoCount] = useState(0);
  useEffect(() => {
    api
      .demoStatus()
      .then(setDemoCount)
      .catch(() => {});
  }, []);
  const demo: Demo = {
    count: demoCount,
    load: async () => {
      try {
        const count = await api.loadDemo();
        setDemoCount(count);
        setProjects(await api.listProjects());
        refreshGroups();
        refreshMeetings();
        toast(
          t("{n} note di esempio caricate. Sfogliale dalla Libreria o dall'elenco a sinistra.", {
            n: count,
          }),
        );
        setView({ kind: "library" });
      } catch (e) {
        toast(errorText(e));
      }
    },
    remove: async () => {
      try {
        const removed = await api.removeDemo();
        setDemoCount(0);
        setProjects(await api.listProjects());
        refreshGroups();
        refreshMeetings();
        // il meeting aperto potrebbe essere uno di quelli appena tolti
        setView((v) => (v.kind === "meeting" && v.id.startsWith("demo-") ? { kind: "home" } : v));
        toast(t("{n} note di esempio tolte", { n: removed }));
      } catch (e) {
        toast(errorText(e));
      }
    },
  };

  /**
   * Passa a un altro vault. Prima si esce dal meeting aperto, così le modifiche in sospeso
   * vengono salvate nel vault a cui appartengono; poi l'interfaccia riparte da capo, perché
   * tutto quello che mostra (meeting, progetti, persone, chat) è di un vault solo.
   */
  const openVault = async (id: string, force = false) => {
    setView({ kind: "home" });
    await new Promise((resolve) => setTimeout(resolve, 200));
    try {
      await api.openVault(id, force);
      window.location.reload();
    } catch (e) {
      toast(errorText(e));
    }
  };

  const newMeetingRef = useRef<() => void>(() => {});
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.metaKey && !e.ctrlKey) return;
      if (e.key === "n") {
        e.preventDefault();
        newMeetingRef.current();
      } else if (e.key === "k") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      } else if (e.key === ",") {
        e.preventDefault();
        setView({ kind: "settings" });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const newMeeting = async () => {
    try {
      const m = await api.createMeeting({ title: "" });
      setView({ kind: "meeting", id: m.id });
      refreshMeetings();
    } catch (e) {
      toast(errorText(e));
    }
  };

  newMeetingRef.current = newMeeting;

  const openEvent = async (e: CalendarEvent) => {
    try {
      const m = e.meetingId
        ? { id: e.meetingId }
        : await api.createMeeting({ title: e.title, calendarEventId: e.id, attendees: e.attendees });
      setView({ kind: "meeting", id: m.id });
      refreshMeetings();
      refreshEvents();
    } catch (err) {
      toast(errorText(err));
    }
  };

  return (
    <div className="app">
      {isMac && <div className="titlebar" data-tauri-drag-region />}
      {view.kind === "settings" ? (
        <SettingsNav
          section={view.section ?? DEFAULT_SECTION}
          onSection={(section) => setView({ kind: "settings", section })}
          onBack={() => setView(beforeSettings.current)}
        />
      ) : (
        <Sidebar
          view={view}
          setView={setView}
          query={query}
          setQuery={setQuery}
          meetings={meetings}
          results={results}
          events={events}
          rec={rec}
          scheduled={scheduled}
          onNew={newMeeting}
          onOpenEvent={openEvent}
          vaults={vaults}
          onOpenVault={openVault}
          searchRef={searchRef}
        />
      )}
      <main className="main">
        {view.kind === "home" && (
          <Home
            events={events}
            calendars={calendars}
            meetings={listed ? meetings : null}
            rec={rec}
            scheduled={scheduled}
            onScheduledChanged={refreshScheduled}
            onToggleCalendar={toggleCalendar}
            setup={setup}
            demo={demo}
            demoHidden={demoHidden}
            onHideDemo={hideDemo}
            onNew={newMeeting}
            onOpenEvent={openEvent}
            onOpenMeeting={(id) => setView({ kind: "meeting", id })}
            onRefresh={refreshEvents}
            onChanged={refreshMeetings}
            onError={toast}
            onOpenSettings={() => setView({ kind: "settings" })}
          />
        )}
        {view.kind === "meeting" && (
          <MeetingView
            key={`${view.id}:${syncRev}`}
            id={view.id}
            rec={rec}
            toast={toast}
            onChanged={refreshMeetings}
            onRecChanged={refreshRec}
            projects={projects}
            onProjectsChanged={setProjects}
            groups={groups}
            onGroupsChanged={refreshGroups}
            onOpenGroup={(group) => setView({ kind: "people", group })}
            onOpenMeeting={(id) => setView({ kind: "meeting", id })}
            minPrivacy={vault?.minPrivacy ?? "open"}
            events={events}
            scheduled={scheduled}
            onScheduledChanged={refreshScheduled}
            onDeleted={() => {
              setView({ kind: "home" });
              refreshMeetings();
            }}
          />
        )}
        {view.kind === "library" && (
          <LibraryView
            // aperta su una persona, su un gruppo (dalla pagina Persone) o su tutte le note
            // riparte da lì
            key={(view.person ?? view.group ?? (view.all ? "all" : "")) + (view.items ? ":items" : "")}
            person={view.person}
            group={view.group}
            all={view.all}
            items={view.items}
            projects={projects}
            groups={groups}
            onProjectsChanged={setProjects}
            onOpen={(id) => setView({ kind: "meeting", id })}
            onMeetingsChanged={refreshMeetings}
            toast={toast}
          />
        )}
        {view.kind === "people" && (
          <PeopleView
            groups={groups}
            onGroupsChanged={setGroups}
            initialGroup={view.group}
            toast={toast}
            onOpenPerson={(person) => setView({ kind: "library", person })}
            onOpenMeeting={(id) => setView({ kind: "meeting", id })}
            onOpenGroup={(group, items) => setView({ kind: "library", group, items })}
            onOpenSettings={() => setView({ kind: "settings", section: "people" })}
          />
        )}
        {view.kind === "chat" && (
          <ChatPanel
            scope="global"
            toast={toast}
            onOpenNote={(id) => setView({ kind: "meeting", id })}
            onNotesChanged={refreshMeetings}
            big
            title={t("Chiedi a tutte le tue note")}
            subtitle={t(
              "Granello cerca le note più pertinenti alla domanda e risponde citando titolo e data.",
            )}
            suggestions={[
              t("Quali azioni sono rimaste aperte questa settimana?"),
              t("Cosa abbiamo deciso nell'ultimo incontro con il cliente?"),
              t("Riassumi i temi ricorrenti degli standup"),
            ]}
          />
        )}
        {view.kind === "settings" && (
          <SettingsView
            section={view.section ?? DEFAULT_SECTION}
            toast={toast}
            demo={demo}
            vaults={vaults}
            onVaultsChanged={setVaults}
            onOpenVault={openVault}
            onCalendarChanged={() => refreshEvents(true)}
            onTimeFormatChanged={applyTimeFormat}
            onOpenPeople={() => setView({ kind: "people" })}
            onMeetingsChanged={refreshMeetings}
            onOpenLibrary={() => setView({ kind: "library" })}
            onLangChanged={(l) => {
              applyLang(l);
              refreshMeetings();
            }}
          />
        )}
      </main>
      <div className="toasts">
        {toasts.map((item) => (
          <div key={item.id} className="toast" role="status">
            <span>{item.text}</span>
            {item.action && (
              <button
                className="btn small primary"
                onClick={() => {
                  item.action!.run();
                  setToasts((x) => x.filter((y) => y.id !== item.id));
                }}
              >
                {sparkle(item.action.label)}
              </button>
            )}
            <button
              className="toast-x"
              aria-label={t("Chiudi notifica")}
              onClick={() => setToasts((x) => x.filter((y) => y.id !== item.id))}
            >
              ×
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
