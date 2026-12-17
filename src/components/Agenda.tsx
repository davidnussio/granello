import { useState } from "react";
import { dayInText, groupByDay, time } from "../format";
import { t } from "../i18n";
import type { CalendarEvent, CalendarInfo, ScheduledRecording } from "../types";

interface Props {
  /** Gli eventi non ancora finiti. */
  events: CalendarEvent[];
  /** L'evento della scheda «Adesso», che qui non si ripete. */
  shownId: string | null;
  now: number;
  /** Le registrazioni programmate: la riga lo segna. */
  scheduled: ScheduledRecording[];
  calendars: CalendarInfo[];
  /** Mostra o nasconde un calendario nel vault aperto. */
  onToggleCalendar: (id: string, shown: boolean) => void;
  onOpenEvent: (e: CalendarEvent) => void;
  onRefresh: () => void;
}

/** Quanti giorni con eventi si vedono senza aprire gli altri. */
const DAYS = 2;

/** I prossimi eventi, una riga ciascuno: i primi due giorni, gli altri con un clic. */
export default function Agenda({
  events,
  shownId,
  now,
  scheduled,
  calendars,
  onToggleCalendar,
  onOpenEvent,
  onRefresh,
}: Props) {
  const [all, setAll] = useState(false);
  // un calendario spento nelle impostazioni non c'è in nessun vault; gli altri si scelgono qui
  const usable = calendars.filter((c) => c.enabled);
  const active = usable.filter((c) => c.shown);
  // da quale calendario arriva un evento interessa solo se ce n'è più di uno attivo
  const calendarName = (id: string) =>
    active.length > 1 ? calendars.find((c) => c.id === id)?.name : undefined;
  const days = groupByDay(
    events.filter((e) => e.id !== shownId),
    (e) => e.start,
  );
  const rest = days.slice(DAYS);

  const armedAt = (e: CalendarEvent) =>
    e.meetingId ? scheduled.find((s) => s.meetingId === e.meetingId)?.startAt : undefined;
  const row = (e: CalendarEvent) => {
    const live = e.start <= now;
    const people =
      e.attendees.slice(0, 5).join(", ") + (e.attendees.length > 5 ? ` +${e.attendees.length - 5}` : "");
    return (
      <div
        key={e.id}
        className={"agenda-row" + (e.quiet ? " quiet" : "")}
        title={e.quiet ? t("In questa serie di solito non prendi note") : people || undefined}
      >
        <span className="agenda-time">
          {time(e.start)} – {time(e.end)}
        </span>
        <span className="agenda-title ellipsis">{e.title}</span>
        {live && <span className="live-dot" title={t("In corso")} />}
        {armedAt(e) !== undefined && (
          <span className="chip tiny sched-chip" title={t("Registrazione programmata")}>
            <span className="sched-dot" aria-hidden="true" />
            {time(armedAt(e)!)}
          </span>
        )}
        {calendarName(e.calendarId) && (
          <span className="chip tiny event-calendar">{calendarName(e.calendarId)}</span>
        )}
        <button
          className="btn small"
          aria-label={`${e.meetingId ? t("Apri note") : t("Prendi note")}: ${e.title}`}
          onClick={() => onOpenEvent(e)}
        >
          {e.meetingId ? t("Apri note") : t("Prendi note")}
        </button>
      </div>
    );
  };

  return (
    <section className="agenda" aria-label={t("In agenda")}>
      <div className="agenda-head">
        <h3>{t("In agenda")}</h3>
        {usable.length > 0 && (
          <div className="calendar-toggles" role="group" aria-label={t("Calendari")}>
            {usable.map((c) => (
              <button
                key={c.id}
                className={"chip calendar-toggle" + (c.shown ? " on" : "") + (c.error ? " failed" : "")}
                aria-pressed={c.shown}
                onClick={() => onToggleCalendar(c.id, !c.shown)}
                title={
                  c.error
                    ? t("Aggiornamento non riuscito: {error}", { error: c.error })
                    : c.shown
                      ? t("Nascondi gli eventi di questo calendario in questo vault")
                      : t("Mostra gli eventi di questo calendario in questo vault")
                }
              >
                <span className="calendar-dot" />
                {c.name}
                {c.error && " ⚠"}
              </button>
            ))}
          </div>
        )}
        {usable.length > 0 && (
          <button
            className="btn small ghost agenda-refresh"
            onClick={onRefresh}
            title={t("Aggiorna calendario")}
            aria-label={t("Aggiorna calendario")}
          >
            ↻
          </button>
        )}
      </div>
      {days.length === 0 && (
        <p className="muted small">
          {calendars.length === 0
            ? t(
                "Nessun evento. Aggiungi l'URL iCal del tuo calendario nelle Impostazioni per vedere qui i tuoi eventi.",
              )
            : usable.length === 0
              ? t("Tutti i calendari sono disattivati.")
              : active.length === 0
                ? t("Questo vault non mostra nessun calendario: sceglili qui sopra.")
                : shownId
                  ? t("Nient'altro nei prossimi giorni.")
                  : t("Nessun evento nei prossimi giorni.")}
        </p>
      )}
      {(all ? days : days.slice(0, DAYS)).map(([day, items]) => (
        <section key={day} className="agenda-day">
          <h4>{day}</h4>
          {items.map(row)}
        </section>
      ))}
      {rest.length > 0 && (
        <button className="now-link agenda-all" aria-expanded={all} onClick={() => setAll((a) => !a)}>
          {all
            ? t("▾ Mostra meno")
            : t("▸ Fino a {day}", { day: dayInText(rest[rest.length - 1][1][0].start) })}
        </button>
      )}
    </section>
  );
}
