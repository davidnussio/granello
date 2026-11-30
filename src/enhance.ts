// Le note AI in generazione, per nota. Vivono fuori dalla pagina della nota: si può aprire
// un'altra nota mentre la generazione continua, e tornando si ritrova il testo che arriva e
// il pulsante per interromperla.
import { useSyncExternalStore } from "react";
import { api, newStreamId, on } from "./api";

export interface EnhanceRun {
  streamId: string;
  /** Il testo arrivato finora. */
  text: string;
}

/** Come è finita una generazione: il testo salvato, oppure niente se è fallita o annullata. */
export type EnhanceEnd = { meetingId: string; text: string | null };

const runs = new Map<string, EnhanceRun>();
const watchers = new Set<() => void>();
const enders = new Set<(end: EnhanceEnd) => void>();
let stopDeltas: (() => void) | null = null;

function changed() {
  watchers.forEach((w) => w());
}

function listenDeltas() {
  if (stopDeltas) return;
  stopDeltas = on("llm-delta", (d) => {
    for (const [meetingId, run] of runs) {
      if (run.streamId !== d.streamId) continue;
      runs.set(meetingId, { ...run, text: run.text + d.delta });
      changed();
      return;
    }
  });
}

/** La generazione in corso su questa nota, se c'è. */
export function enhanceRun(meetingId: string): EnhanceRun | null {
  return runs.get(meetingId) ?? null;
}

function subscribe(watcher: () => void) {
  watchers.add(watcher);
  return () => {
    watchers.delete(watcher);
  };
}

/** La generazione in corso su questa nota, aggiornata a ogni pezzo di testo. */
export function useEnhanceRun(meetingId: string): EnhanceRun | null {
  return useSyncExternalStore(subscribe, () => enhanceRun(meetingId));
}

/** Avvisa quando una generazione finisce, su qualunque nota. */
export function onEnhanceEnd(cb: (end: EnhanceEnd) => void): () => void {
  enders.add(cb);
  return () => {
    enders.delete(cb);
  };
}

/**
 * Genera le note AI di una nota. Il backend le salva quando sono complete; la promessa
 * restituisce il testo, o l'errore. Una seconda richiesta sulla stessa nota mentre la prima
 * è in corso non parte.
 */
export async function startEnhance(meetingId: string): Promise<string | null> {
  if (runs.has(meetingId)) return null;
  listenDeltas();
  const streamId = newStreamId();
  runs.set(meetingId, { streamId, text: "" });
  changed();
  let text: string | null = null;
  try {
    text = await api.enhanceNotes(meetingId, streamId);
    return text;
  } finally {
    runs.delete(meetingId);
    changed();
    enders.forEach((end) => end({ meetingId, text }));
  }
}

/** Interrompe la generazione su questa nota: le note AI precedenti restano invariate. */
export function cancelEnhance(meetingId: string) {
  const run = runs.get(meetingId);
  if (run) api.cancelStream(run.streamId).catch(() => {});
}
