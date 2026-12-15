// Cosa mostra la scheda «Adesso» della home: una cosa sola, quella che serve in questo momento.
import type { CalendarEvent, MeetingSummary, RecordingStatus } from "./types";

const MINUTE = 60_000;
/** Da quanto prima una riunione prende la scheda. */
const BEFORE = 45 * MINUTE;
/** Così vicina passa davanti anche a quella in corso o appena finita. */
const NEXT = 10 * MINUTE;
/** Una riunione appena finita passa davanti alla prossima, se c'è ancora tempo. */
const JUST_ENDED = 30 * MINUTE;
/** Per quanto si ricordano le note AI ancora da generare, se non c'è altro. */
const ENDED = 120 * MINUTE;

export type Moment =
  | { kind: "recording"; meeting: MeetingSummary }
  | { kind: "before" | "live"; event: CalendarEvent }
  | { kind: "after"; event: CalendarEvent; meeting: MeetingSummary }
  | { kind: "resume"; meeting: MeetingSummary };

export function pickMoment(
  events: CalendarEvent[],
  meetings: MeetingSummary[],
  rec: RecordingStatus,
  now: number,
): Moment | null {
  const byId = new Map(meetings.map((m) => [m.id, m]));
  // le serie dove di solito non si prendono note restano nell'agenda
  const loud = events.filter((e) => !e.quiet);
  // tra più riunioni in corso, quella cominciata per ultima: un blocco lungo non copre le altre
  const live = loud
    .filter((e) => e.start <= now && e.end > now)
    .toSorted((a, b) => b.start - a.start || a.end - b.end)[0];
  const next = loud
    .filter((e) => e.start > now && e.start - now <= BEFORE)
    .toSorted((a, b) => a.start - b.start)[0];

  const recording = rec.meetingId ? byId.get(rec.meetingId) : undefined;
  if (recording) {
    return live?.meetingId === recording.id
      ? { kind: "live", event: live }
      : { kind: "recording", meeting: recording };
  }
  if (next && next.start - now <= NEXT) return { kind: "before", event: next };
  if (live) return { kind: "live", event: live };

  const ended = loud
    .filter((e) => e.end <= now && now - e.end <= ENDED && e.meetingId)
    .toSorted((a, b) => b.end - a.end)
    .flatMap((event) => {
      const meeting = byId.get(event.meetingId!);
      return meeting && !meeting.hasEnhanced ? [{ kind: "after" as const, event, meeting }] : [];
    })[0];
  if (ended && (!next || now - ended.event.end <= JUST_ENDED)) return ended;
  if (next) return { kind: "before", event: next };

  const last = meetings.toSorted((a, b) => b.updatedAt - a.updatedAt)[0];
  return last ? { kind: "resume", meeting: last } : null;
}
