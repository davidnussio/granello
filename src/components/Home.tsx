import { useEffect, useState } from "react";
import type {
  CalendarEvent,
  CalendarInfo,
  MeetingSummary,
  RecordingStatus,
  ScheduledRecording,
} from "../types";
import type { SetupStatus } from "../App";
import { recentActions, useOpenActions } from "../actions";
import { api } from "../api";
import { longDay } from "../format";
import { t } from "../i18n";
import { pickMoment } from "../now";
import Agenda from "./Agenda";
import DemoButton, { type Demo } from "./DemoData";
import NowCard from "./NowCard";
import OpenActions from "./OpenActions";

interface Props {
  events: CalendarEvent[];
  calendars: CalendarInfo[];
  /** Tutte le note del vault aperto; `null` finché non sono arrivate. */
  meetings: MeetingSummary[] | null;
  rec: RecordingStatus;
  /** Le registrazioni programmate: la scheda e l'agenda le segnano. */
  scheduled: ScheduledRecording[];
  onScheduledChanged: () => void;
  /** Mostra o nasconde un calendario nel vault aperto. */
  onToggleCalendar: (id: string, shown: boolean) => void;
  onNew: () => void;
  onOpenEvent: (e: CalendarEvent) => void;
  onOpenMeeting: (id: string) => void;
  /** Rilegge gli eventi; `true` scarica di nuovo i calendari. */
  onRefresh: (force: boolean) => void;
  /** Una nota è cambiata dalla home. */
  onChanged: () => void;
  onError: (text: string) => void;
  setup: SetupStatus | null;
  demo: Demo;
  /** La scheda dei dati di esempio è stata chiusa. */
  demoHidden: boolean;
  onHideDemo: () => void;
  onOpenSettings: () => void;
}

/** Con meno note di così la home spiega ancora come si comincia. */
const NEWCOMER = 3;

/** L'ora, aggiornata da sola: la home cambia con il momento della giornata. */
function useNow(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const iv = setInterval(() => setNow(Date.now()), 15_000);
    return () => clearInterval(iv);
  }, []);
  return now;
}

function useUserName(): string {
  const [name, setName] = useState("");
  useEffect(() => {
    api
      .getSettings()
      .then((s) => setName(s.userName ?? ""))
      .catch(() => {});
  }, []);
  return name;
}

export default function Home({
  events,
  calendars,
  meetings,
  rec,
  scheduled,
  onScheduledChanged,
  onToggleCalendar,
  onNew,
  onOpenEvent,
  onOpenMeeting,
  onRefresh,
  onChanged,
  onError,
  setup,
  demo,
  demoHidden,
  onHideDemo,
  onOpenSettings,
}: Props) {
  const now = useNow();
  const moment = meetings && pickMoment(events, meetings, rec, now);
  const shownId = moment?.kind === "before" || moment?.kind === "live" ? moment.event.id : null;
  const relatedId =
    moment?.kind === "before" || moment?.kind === "live" ? (moment.event.related?.meetingId ?? null) : null;
  const { actions, tick } = useOpenActions(meetings, onChanged, onError);
  const userName = useUserName();
  const found = recentActions(actions, meetings ?? [], userName, relatedId, now);
  const aside = found.mine.length > 0 || found.notes.length > 0;

  return (
    <div className={"page home" + (aside ? " wide" : "")}>
      <h1 className="page-title">{longDay(now)}</h1>
      {meetings && meetings.length < NEWCOMER && (
        <div className="home-intro">
          <p className="muted">
            {t(
              "Apri un evento dal calendario o crea una nota nuova. Scrivi quello che ti sembra importante: Granello trascrive in locale e alla fine l'AI arricchisce le tue note con la trascrizione.",
            )}
          </p>
          <button className="btn" onClick={onNew}>
            {t("+ Nuova nota")}
          </button>
        </div>
      )}

      {setup && (!setup.hasKey || !setup.hasModel) && (
        <section className="card setup">
          <h3>{t("Completa la configurazione")}</h3>
          <ul className="checklist">
            <li className={setup.hasModel ? "done" : ""}>
              <strong>{t("Modello di trascrizione")}</strong>
              <span className="muted small">
                {setup.hasModel
                  ? t("Scaricato")
                  : t("Serve per registrare: scaricalo una volta, poi funziona offline.")}
              </span>
            </li>
            <li className={setup.hasKey ? "done" : ""}>
              <strong>{t("Modello AI")}</strong>
              <span className="muted small">
                {setup.hasKey
                  ? t("Configurato")
                  : t("Serve per le note AI e la chat: una API key di Claude oppure un modello locale.")}
              </span>
            </li>
            <li className={setup.hasCalendar ? "done" : "optional"}>
              <strong>{t("Calendario")}</strong>
              <span className="muted small">
                {setup.hasCalendar ? t("Collegato") : t("Facoltativo: mostra qui i prossimi eventi.")}
              </span>
            </li>
          </ul>
          <button className="btn primary small" onClick={onOpenSettings}>
            {t("Apri le impostazioni")}
          </button>
        </section>
      )}

      <div className="home-columns">
        <div className="home-day">
          {moment && (
            <NowCard
              moment={moment}
              now={now}
              scheduled={scheduled}
              onScheduledChanged={onScheduledChanged}
              canEnhance={!!setup?.hasKey}
              actions={actions}
              onTick={tick}
              onOpenEvent={onOpenEvent}
              onOpenMeeting={onOpenMeeting}
              onChanged={onChanged}
              onUnlinked={() => onRefresh(false)}
              onError={onError}
            />
          )}

          {!demoHidden && (
            <section className="card demo-card">
              <div>
                <h3>{demo.count ? t("Stai vedendo i dati di esempio") : t("Vuoi vedere cosa sa fare?")}</h3>
                <p className="muted small">
                  {demo.count
                    ? t(
                        "{n} note inventate, con trascrizioni e progetti. Quando hai finito di esplorare puoi toglierle: le tue note restano.",
                        { n: demo.count },
                      )
                    : t(
                        "Carica qualche nota inventata ma realistica: tutti i blocchi dell'editor, trascrizioni, note AI e progetti nella Libreria. Si tolgono con un clic.",
                      )}
                </p>
              </div>
              <DemoButton demo={demo} primary={demo.count === 0} />
              <button
                className="demo-close"
                onClick={onHideDemo}
                aria-label={t("Chiudi")}
                title={t("Chiudi: i dati di esempio restano in Impostazioni → Dati e privacy")}
              >
                ×
              </button>
            </section>
          )}

          <Agenda
            events={events.filter((e) => e.end > now)}
            shownId={shownId}
            now={now}
            scheduled={scheduled}
            calendars={calendars}
            onToggleCalendar={onToggleCalendar}
            onOpenEvent={onOpenEvent}
            onRefresh={() => onRefresh(true)}
          />
        </div>
        {aside && <OpenActions found={found} onTick={tick} onOpenMeeting={onOpenMeeting} />}
      </div>
    </div>
  );
}
