import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import { dayInText, sameDay, time } from "../format";
import { t } from "../i18n";
import type { CalendarEvent, ScheduledRecording } from "../types";

interface Props {
  meetingId: string;
  /** L'evento del calendario collegato alla nota, se c'è. */
  event: CalendarEvent | undefined;
  scheduled: ScheduledRecording | undefined;
  /** Su questa nota si sta già registrando (o trascrivendo un file). */
  inSession: boolean;
  /** Si sta registrando un'altra nota: «Adesso» non può partire. */
  otherRecording: boolean;
  onStartNow: () => void;
  onChanged: () => void;
  toast: (text: string) => void;
}

const MINUTE = 60_000;

/** Le note in cui l'avviso è stato chiuso: restano chiuse finché l'app è aperta. */
const closed = new Set<string>();

/** «alle 15:00», o con il giorno se non è oggi: «domani alle 09:30». */
export function atTime(ts: number): string {
  if (sameDay(ts, Date.now())) return t("alle {time}", { time: time(ts) });
  if (sameDay(ts, Date.now() + 86_400_000)) return t("domani alle {time}", { time: time(ts) });
  return t("{day} alle {time}", { day: dayInText(ts), time: time(ts) });
}

/** Quanto manca, per la riga dell'avviso: «tra 12 min», «tra 3 h». */
export function untilText(ms: number): string {
  const min = Math.max(1, Math.ceil(ms / MINUTE));
  return min < 60 ? t("tra {n} min", { n: min }) : t("tra {n} h", { n: Math.floor(min / 60) });
}

function useNow(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const iv = setInterval(() => setNow(Date.now()), 15_000);
    return () => clearInterval(iv);
  }, []);
  return now;
}

/**
 * In cima alla nota di una riunione che deve ancora cominciare: propone di avviare la registrazione
 * all'ora d'inizio e, una volta programmata, dice quando parte. Sparisce all'inizio della riunione
 * o quando parte una registrazione.
 */
export default function ScheduleCard(p: Props) {
  const now = useNow();
  const [busy, setBusy] = useState(false);
  const [, setClosedRev] = useState(0);
  const { event, scheduled } = p;
  const start = scheduled?.startAt ?? event?.start;
  if (!event || start === undefined || start <= now || p.inSession) return null;
  if (!scheduled && closed.has(p.meetingId)) return null;

  const run = (job: () => Promise<unknown>) => {
    setBusy(true);
    job()
      .then(p.onChanged)
      .catch((e) => p.toast(errorText(e)))
      .finally(() => setBusy(false));
  };
  const at = atTime(start);
  const until = untilText(start - now);

  if (scheduled) {
    return (
      <section className="now-card schedule-card armed" aria-label={t("Registrazione programmata")}>
        <div className="now-top">
          <div className="now-body">
            <div className="now-when">
              <span className="sched-dot" aria-hidden="true" />
              {t("Registrazione automatica {at}", { at })}
              <span className="muted"> · {until}</span>
            </div>
            <h2>{t("Parte da sola all'inizio della riunione")}</h2>
            <p className="now-sub muted small">
              {t("Tieni il Mac acceso e Granello aperto; puoi passare ad altre note.")}
            </p>
          </div>
          <div className="now-actions">
            <button
              className="btn small ghost"
              disabled={busy}
              onClick={() => run(() => api.unscheduleRecording(p.meetingId))}
            >
              {t("Annulla")}
            </button>
            <button className="btn" disabled={busy || p.otherRecording} onClick={p.onStartNow}>
              {t("Avvia adesso")}
            </button>
          </div>
        </div>
      </section>
    );
  }

  return (
    <section className="now-card schedule-card" aria-label={t("Registrazione programmata")}>
      <div className="now-top">
        <div className="now-body">
          <div className="now-when">
            {t("Comincia {at}", { at })}
            <span className="muted"> · {until}</span>
          </div>
          <h2>{t("Avvia la registrazione all'inizio")}</h2>
        </div>
        <div className="now-actions">
          <button
            className="btn"
            disabled={busy || p.otherRecording}
            title={t("Registra subito, senza aspettare l'inizio")}
            onClick={p.onStartNow}
          >
            {t("Adesso")}
          </button>
          <button
            className="btn primary"
            disabled={busy}
            onClick={() => run(() => api.scheduleRecording(p.meetingId))}
          >
            <span className="sched-dot solid" aria-hidden="true" />
            {t("Registra {at}", { at })}
          </button>
        </div>
      </div>
      <button
        className="schedule-close"
        aria-label={t("Chiudi")}
        title={t("Non proporlo più per questa nota")}
        onClick={() => {
          closed.add(p.meetingId);
          setClosedRev((r) => r + 1);
        }}
      >
        ×
      </button>
    </section>
  );
}
