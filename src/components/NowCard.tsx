import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import { startEnhance, useEnhanceRun } from "../enhance";
import { dayLabel, shortWhen, time } from "../format";
import { t } from "../i18n";
import type { Moment } from "../now";
import { sparkle } from "../sparkles";
import type { CalendarEvent, LibraryItem, MeetingSummary, RelatedNote, ScheduledRecording } from "../types";
import { atTime, untilText } from "./ScheduleCard";
import ActionList from "./ActionList";

interface Props {
  moment: Moment;
  now: number;
  /** Le registrazioni programmate: una riunione in arrivo programmata lo dice nella scheda. */
  scheduled: ScheduledRecording[];
  onScheduledChanged: () => void;
  /** C'è un modello AI con cui generare le note. */
  canEnhance: boolean;
  /** Le azioni aperte di tutte le note. */
  actions: LibraryItem[];
  onTick: (item: LibraryItem, done: boolean) => void;
  onOpenEvent: (e: CalendarEvent) => void;
  onOpenMeeting: (id: string) => void;
  /** Le note AI sono state generate. */
  onChanged: () => void;
  /** Un collegamento è stato scartato: gli eventi vanno riletti. */
  onUnlinked: () => void;
  onError: (text: string) => void;
}

const minutes = (ms: number) => Math.floor(ms / 60_000);

/** Una riga sopra il titolo: quando, e fino a quando. */
function when(moment: Moment, now: number): [string, string] {
  if (moment.kind === "recording") return [t("In registrazione"), ""];
  if (moment.kind === "resume") {
    return [t("Riprendi"), t("ultima modifica: {when}", { when: shortWhen(moment.meeting.updatedAt) })];
  }
  const { start, end } = moment.event;
  const range = `${time(start)} – ${time(end)}`;
  if (moment.kind === "before") return [t("Tra {n} min", { n: Math.ceil((start - now) / 60_000) }), range];
  if (moment.kind === "after") {
    const n = minutes(now - end);
    return [n < 1 ? t("Appena finita") : t("Finita da {n} min", { n }), range];
  }
  const n = minutes(now - start);
  return [
    n < 1 ? t("Comincia adesso") : t("In corso da {n} min", { n }),
    t("fino alle {time}", { time: time(end) }),
  ];
}

/**
 * La scheda «Adesso» della home: una cosa sola, scelta da `pickMoment`, con il pulsante per farla
 * e, per una riunione, cosa era rimasto aperto nella nota collegata.
 */
export default function NowCard(p: Props) {
  const { moment, now } = p;
  const event = "event" in moment ? moment.event : null;
  const meeting = "meeting" in moment ? moment.meeting : null;
  const [lead, detail] = when(moment, now);
  const related = moment.kind === "before" || moment.kind === "live" ? moment.event.related : null;
  const title = event && moment.kind !== "after" ? event.title : meeting?.title;
  const armed =
    moment.kind === "before" ? p.scheduled.find((s) => s.meetingId === moment.event.meetingId) : undefined;
  if (armed) return <ArmedCard {...p} event={moment.kind === "before" ? moment.event : null} armed={armed} />;

  return (
    <section className={"now-card" + (moment.kind === "live" ? " live" : "")} aria-label={t("Adesso")}>
      <div className="now-top">
        <div className="now-body">
          <div className="now-when">
            {lead}
            {detail && <span className="muted"> · {detail}</span>}
          </div>
          <h2>{title || t("Senza titolo")}</h2>
          {moment.kind === "after" && <AfterText meeting={moment.meeting} />}
        </div>
        {moment.kind === "after" ? (
          <AfterButtons {...p} meeting={moment.meeting} />
        ) : (
          <button
            className="btn primary"
            onClick={() => (event ? p.onOpenEvent(event) : meeting && p.onOpenMeeting(meeting.id))}
          >
            {moment.kind === "resume"
              ? t("Continua")
              : event && !event.meetingId
                ? t("Prendi note")
                : t("Apri note")}
          </button>
        )}
      </div>
      {related && (
        <Related key={related.dismissKey} {...p} related={related} folds={moment.kind === "live"} />
      )}
    </section>
  );
}

/** La riunione in arrivo ha la registrazione programmata: la scheda dice quando parte. */
function ArmedCard(p: Props & { event: CalendarEvent | null; armed: ScheduledRecording }) {
  const [busy, setBusy] = useState(false);
  const { armed, now } = p;
  const unschedule = () => {
    setBusy(true);
    api
      .unscheduleRecording(armed.meetingId)
      .then(p.onScheduledChanged)
      .catch((e) => p.onError(errorText(e)))
      .finally(() => setBusy(false));
  };
  return (
    <section className="now-card armed" aria-label={t("Adesso")}>
      <div className="now-top">
        <div className="now-body">
          <div className="now-when">
            <span className="sched-dot" aria-hidden="true" />
            {t("Registrazione automatica {at}", { at: atTime(armed.startAt) })}
            {armed.startAt > now && <span className="muted"> · {untilText(armed.startAt - now)}</span>}
          </div>
          <h2>{p.event?.title || t("Senza titolo")}</h2>
        </div>
        <div className="now-actions">
          <button className="btn small ghost" disabled={busy} onClick={unschedule}>
            {t("Annulla")}
          </button>
          <button className="btn primary" onClick={() => p.onOpenMeeting(armed.meetingId)}>
            {t("Apri note")}
          </button>
        </div>
      </div>
    </section>
  );
}

function AfterText({ meeting }: { meeting: MeetingSummary }) {
  const [transcript, setTranscript] = useState(false);
  useEffect(() => {
    let live = true;
    api
      .getMeeting(meeting.id)
      .then((d) => live && setTranscript(d.segments.length > 0))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [meeting.id, meeting.updatedAt]);
  return (
    <p className="now-sub muted">
      {transcript ? t("La trascrizione c'è, le note AI non ancora.") : t("Le note AI non ci sono ancora.")}
    </p>
  );
}

function AfterButtons(p: Props & { meeting: MeetingSummary }) {
  const { id } = p.meeting;
  const run = useEnhanceRun(id);
  const enhance = () => {
    // la generazione continua da sola; nella nota si vede il testo che arriva
    startEnhance(id)
      .then((text) => text !== null && p.onChanged())
      .catch((e) => p.onError(errorText(e)));
    p.onOpenMeeting(id);
  };
  const open = (primary: boolean) => (
    <button className={"btn" + (primary ? " primary" : "")} onClick={() => p.onOpenMeeting(id)}>
      {t("Apri note")}
    </button>
  );
  if (!p.canEnhance || run) return open(true);
  return (
    <div className="now-actions">
      {open(false)}
      <button className="btn primary" onClick={enhance}>
        {sparkle(t("✦ Genera note AI"))}
      </button>
    </div>
  );
}

/** Quante azioni aperte mostra la scheda prima di «Altre N». */
const SHOWN = 3;

function Related({
  related,
  folds,
  actions: every,
  onTick,
  onOpenMeeting,
  onUnlinked,
  onError,
}: Props & { related: RelatedNote; folds: boolean }) {
  const [open, setOpen] = useState(false);
  const [gone, setGone] = useState(false);
  const id = related.meetingId;
  const actions = every.filter((i) => i.meetingId === id);

  const unlink = () => {
    setGone(true);
    api
      .dismiss("event", [related.dismissKey])
      .then(onUnlinked)
      .catch((e) => {
        setGone(false);
        onError(errorText(e));
      });
  };
  if (gone) return null;

  const title = related.title || t("Senza titolo");
  const why =
    related.reason === "series"
      ? t("stessa serie")
      : related.reason === "title"
        ? t("stesso titolo")
        : t("parla di «{word}»", { word: related.word ?? "" });
  const left = actions.filter((i) => !i.done).length;
  // durante la riunione le azioni stanno chiuse in una riga: si aprono se servono
  const folded = folds && actions.length > 0;

  return (
    <div className="now-related">
      <div className="now-related-head">
        {folded && (
          <button className="now-link now-fold" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
            <span aria-hidden="true">{open ? "▾" : "▸"}</span>{" "}
            {left === 1 ? t("1 azione aperta") : t("{n} azioni aperte", { n: left })}
          </button>
        )}
        <button
          className="now-link now-note ellipsis"
          title={t("Apri la nota")}
          onClick={() => onOpenMeeting(id)}
        >
          {title}
        </button>
        <span className="muted small now-why ellipsis">
          {dayLabel(related.createdAt)}, {time(related.createdAt)} · {why}
        </span>
        <button
          className="now-link now-unlink"
          title={t("Non proporre più questa nota per questo evento")}
          onClick={unlink}
        >
          {t("Non c'entra")}
        </button>
      </div>
      {actions.length > 0 && (!folds || open) && (
        <ActionList items={actions} shown={SHOWN} onTick={onTick} onMore={() => onOpenMeeting(id)} />
      )}
    </div>
  );
}
