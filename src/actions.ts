// Le azioni aperte che mostra la home: quelle delle ultime note e quelle a nome di chi usa l'app.
import { useCallback, useEffect, useState } from "react";
import { api, errorText } from "./api";
import { plainItem } from "./format";
import type { LibraryItem, MeetingSummary } from "./types";

const DAY = 86_400_000;
/** Più indietro di così un'azione mai spuntata di solito non interessa più: resta nella sua nota. */
const RECENT = 30 * DAY;
/** Di quante note si mostrano le azioni. */
const NOTES = 3;

const words = (text: string): string[] =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .match(/\p{L}+/gu) ?? [];

/**
 * L'azione comincia con questo nome: `@[David Nussio] …`, «David: …», «Nussio David, Anna: …».
 * Un nome in mezzo al testo non conta: «Avvisare David» è di qualcun altro.
 */
export function assignedTo(text: string, name: string): boolean {
  const me = words(name);
  if (!me.length) return false;
  const mention = /^\W*@\[([^\]]+)\]/.exec(text)?.[1];
  const plain = plainItem(text);
  const colon = plain.indexOf(":");
  const head = colon > 0 && colon <= 60 ? plain.slice(0, colon) : "";
  const names = [...(mention ? [mention] : []), ...head.split(/[,/&+]|\s(?:e|con|and|with)\s/i)];
  return names.some((n) => {
    const who = words(n);
    if (!who.length) return false;
    if (who.every((w) => me.includes(w))) return true;
    // con il solo nome nelle impostazioni vale anche «David Nussio», ma non «Sentire David»
    return me.length > 1 ? who.length <= 3 && me.every((w) => who.includes(w)) : who[0] === me[0];
  });
}

/** Il testo senza il nome davanti, se c'è solo quello: sotto «Per te» si sa già di chi è. */
export function withoutName(text: string, name: string): string {
  const plain = plainItem(text).trim();
  const mention = /^\W*@\[([^\]]+)\]/.exec(text)?.[1];
  const colon = plain.indexOf(":");
  // fino ai due punti, oppure la sola menzione: `@[David Nussio] chiamare il fornitore`
  const end = colon > 0 && colon <= 60 ? colon : mention ? plain.indexOf(mention) + mention.length - 1 : -1;
  const me = words(name);
  const who = words(plain.slice(0, end + 1));
  const rest = plain.slice(end + 1).trim();
  // «David, Anna: …» resta com'è: il secondo nome serve
  if (!rest || !who.length || !who.every((w) => me.includes(w) || (mention && words(mention).includes(w)))) {
    return plain;
  }
  return rest[0].toUpperCase() + rest.slice(1);
}

export interface RecentActions {
  /** A nome di chi usa l'app, dalla nota più recente. */
  mine: { item: LibraryItem; meeting: MeetingSummary }[];
  /** Le altre, delle ultime note che ne hanno. */
  notes: { meeting: MeetingSummary; items: LibraryItem[] }[];
}

/** Le azioni della colonna destra. `skip`: la nota che la scheda «Adesso» mostra già. */
export function recentActions(
  actions: LibraryItem[],
  meetings: MeetingSummary[],
  userName: string,
  skip: string | null,
  now: number,
): RecentActions {
  const byNote = new Map<string, LibraryItem[]>();
  for (const i of actions) byNote.set(i.meetingId, [...(byNote.get(i.meetingId) ?? []), i]);
  const found: RecentActions = { mine: [], notes: [] };
  for (const meeting of meetings.toSorted((a, b) => b.createdAt - a.createdAt)) {
    if (now - meeting.createdAt > RECENT) break;
    if (meeting.id === skip) continue;
    const others: LibraryItem[] = [];
    for (const item of byNote.get(meeting.id) ?? []) {
      if (assignedTo(item.text, userName))
        found.mine.push({ item: { ...item, text: withoutName(item.text, userName) }, meeting });
      else others.push(item);
    }
    if (others.length && found.notes.length < NOTES) found.notes.push({ meeting, items: others });
  }
  return found;
}

/**
 * Le azioni aperte di tutte le note, rilette quando le note cambiano. Una spuntata dalla home
 * resta al suo posto, barrata, finché la home è aperta: ci si può ripensare.
 */
export function useOpenActions(
  meetings: MeetingSummary[] | null,
  onChanged: () => void,
  onError: (text: string) => void,
): { actions: LibraryItem[]; tick: (item: LibraryItem, done: boolean) => void } {
  const [items, setItems] = useState<LibraryItem[]>([]);
  const [ticked, setTicked] = useState<ReadonlyMap<string, boolean>>(new Map());
  useEffect(() => {
    if (!meetings) return;
    let live = true;
    api
      .listItems()
      .then((all) => live && setItems(all.filter((i) => i.kind === "action")))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [meetings]);

  const tick = useCallback(
    (item: LibraryItem, done: boolean) => {
      const set = (value: boolean) => setTicked((m) => new Map(m).set(item.id, value));
      set(done);
      api
        .setActionDone(item.id, done)
        .then(onChanged)
        .catch((e) => {
          set(!done);
          onError(errorText(e));
        });
    },
    [onChanged, onError],
  );

  const actions = items
    .filter((i) => !i.done || ticked.has(i.id))
    .map((i) => ({ ...i, done: ticked.get(i.id) ?? i.done }));
  return { actions, tick };
}
