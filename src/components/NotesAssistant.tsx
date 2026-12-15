import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Editor } from "@tiptap/react";
import { DOMParser as PMDOMParser, Slice, type Node as PMNode } from "@tiptap/pm/model";
import { TextSelection } from "@tiptap/pm/state";
import { api, errorText, newStreamId, on } from "../api";
import type { ChatMessage, WriteAction } from "../types";
import { Sparkles } from "../sparkles";
import { copyText, type CopyFormat } from "../copy";
import CopyButton from "./CopyButton";
import Markdown from "./Markdown";
import { t } from "../i18n";
import { createDictation, micContent, micTitle, type DictationPhase } from "../editor/dictation";

/**
 * L'assistente AI sotto «Le mie note», l'unico di una nota: si incolla testo disordinato o si
 * chiede una tabella, una lista, una correzione, e il risultato entra direttamente nelle note;
 * a una domanda risponde in chat, e la risposta si porta nella nota con un clic. La
 * conversazione si salva e si sincronizza come la chat della nota. Il bottone ✦ in basso a
 * destra lo apre e lo chiude.
 */

interface Props {
  meetingId: string;
  /** L'editor delle note; null mentre si guardano le note AI. */
  editor: Editor | null;
  /** Le note salvate, se l'editor non c'è. */
  notes: string;
  transcriptCount: number;
  /** Il campo è aperto: lo decide il bottone ✦. */
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** «Le mie note» è la scheda in vista. Altrimenti l'assistente è nascosto ma vivo: una risposta in arrivo non si perde. */
  active: boolean;
  /** Avvisa quando l'AI comincia e finisce di scrivere: il bottone ✦ lo mostra anche a campo chiuso. */
  onBusy: (busy: boolean) => void;
  toast: (text: string) => void;
}

interface Turn {
  id: number;
  ask: string;
  withSelection: boolean;
  /** Viene dalla conversazione salvata: «Annulla» non c'è più. */
  past?: boolean;
  /** Finché manca, l'AI sta scrivendo (o la richiesta non ha avuto risposta). */
  action?: WriteAction;
  /** Il testo dell'AI: la risposta in chat, o quello messo nelle note. */
  text?: string;
  error?: string;
  undone?: boolean;
  /** Il documento subito dopo la modifica: «Annulla» c'è finché nessuno l'ha toccato. */
  after?: PMNode;
}

interface Selected {
  from: number;
  to: number;
  text: string;
}

/** Una risposta arrivata mentre l'editor non c'era: si applica quando torna. */
interface Pending {
  turnId: number;
  action: WriteAction;
  text: string;
  selection: Selected | null;
}

type Applied = { after: PMNode } | { error: string };

const MAX_INPUT_HEIGHT = 200;
/** Una richiesta più lunga di così è testo incollato: nel registro se ne vede l'inizio. */
const LONG_ASK = 280;
/** Le frecce del bottone a tutta pagina: verso gli angoli per allargare, verso il centro per tornare. */
const GROW = "M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7";
const SHRINK = "M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7";
/** Come il backend salva un testo messo nelle note (`prompts::write_stored`). */
const STORED = /^\[\[(INSERT|REPLACE)\]\]\n/;

/** Toglie il segnaposto della prima riga (anche a metà) dal testo che arriva. */
function visible(s: string): string {
  const head = s.match(/^\s*[*#\s]*\[\[(INSERT|REPLACE|REPLY)\]\][*\s]*/);
  if (head) return s.slice(head[0].length);
  return /^\s*[*#\s]*\[\[?[A-Z]*\]?$/.test(s) ? "" : s;
}

/** La prima riga di una risposta senza i segni del Markdown, per la riga di stato. */
function plain(md: string): string {
  const line = md.split("\n").find((l) => l.trim()) ?? "";
  return line
    .replace(/^\s*(?:#+|>|[-*+]|\d+\.)\s+/, "")
    .replace(/[*_`~]|\[\[|\]\]/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .trim();
}

/** La conversazione salvata come richieste con il loro esito. Una risposta senza segnaposto è in chat. */
function turnsFrom(messages: ChatMessage[]): Turn[] {
  const turns: Turn[] = [];
  for (const m of messages) {
    if (m.role === "user") {
      turns.push({ id: m.id, ask: m.content, withSelection: false, past: true });
      continue;
    }
    const mark = m.content.match(STORED);
    const result = {
      action: (mark ? mark[1].toLowerCase() : "reply") as WriteAction,
      text: mark ? m.content.slice(mark[0].length) : m.content,
    };
    const last = turns.at(-1);
    if (last && !last.action) Object.assign(last, result);
    else turns.push({ id: m.id, ask: "", withSelection: false, past: true, ...result });
  }
  return turns;
}

function markdownOf(editor: Editor): string {
  const md = editor.storage.markdown as { getMarkdown: () => string } | undefined;
  return md ? md.getMarkdown() : "";
}

/**
 * Il Markdown dell'AI come documento dell'editor. Il parser di ProseMirror completa ciò che lo
 * schema richiede (una cella vuota riceve il suo paragrafo), mentre `insertContentAt` lo
 * rifiuterebbe. Il documento HTML intermedio è inerte: nessuna immagine viene caricata.
 */
function parseMarkdown(editor: Editor, md: string): PMNode {
  const parser = (editor.storage.markdown as { parser: { parse: (s: string) => string } }).parser;
  const html = new window.DOMParser().parseFromString(`<body>${parser.parse(md)}</body>`, "text/html");
  return PMDOMParser.fromSchema(editor.schema).parse(html.body);
}

function selectionOf(editor: Editor): Selected | null {
  const { from, to, empty } = editor.state.selection;
  if (empty) return null;
  const text = editor.state.doc.textBetween(from, to, "\n", " ");
  return text.trim() ? { from, to, text } : null;
}

/** Fa brillare per un attimo i blocchi appena scritti e li porta in vista. */
function glow(editor: Editor, from: number, to: number) {
  const doc = editor.state.doc;
  const els: HTMLElement[] = [];
  doc.nodesBetween(Math.max(0, from), Math.min(to, doc.content.size), (_node, pos) => {
    const el = editor.view.nodeDOM(pos);
    if (el instanceof HTMLElement) els.push(el);
    return false;
  });
  els.forEach((el) => {
    el.classList.remove("ai-landed");
    void el.offsetWidth; // riparte l'animazione anche sullo stesso blocco
    el.classList.add("ai-landed");
    window.setTimeout(() => el.classList.remove("ai-landed"), 1800);
  });
  els[0]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
}

export default function NotesAssistant({
  meetingId,
  editor,
  notes,
  transcriptCount,
  open,
  onOpenChange,
  active,
  onBusy,
  toast,
}: Props) {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [input, setInput] = useState("");
  const [streaming, setStreaming] = useState<string | null>(null);
  const [liveId, setLiveId] = useState<number | null>(null);
  // null: la scelta di default, cioè la trascrizione c'è se la nota ce l'ha
  const [transcriptChoice, setTranscriptChoice] = useState<boolean | null>(null);
  const [selection, setSelection] = useState<Selected | null>(null);
  const [ignoreSelection, setIgnoreSelection] = useState(false);
  const [focused, setFocused] = useState(false);
  // la conversazione aperta sopra il campo; si richiude da sola quando il testo è nella nota
  const [expanded, setExpanded] = useState(false);
  // la conversazione a tutta pagina, al posto della nota: per leggere e chiedere con calma
  const [full, setFull] = useState(false);
  // ogni cambio del documento ridisegna: «Annulla» sparisce quando la nota cambia ancora
  const [, setDocTick] = useState(0);
  const [micPhase, setMicPhase] = useState<DictationPhase>("idle");
  const dictation = useRef<ReturnType<typeof createDictation>>();
  // quello che si detta si aggiunge al campo, che resta pronto da inviare o correggere
  dictation.current ??= createDictation(setMicPhase, (text) => {
    setInput((old) => (old.trim() ? `${old.trim()} ${text}` : text));
    field.current?.focus();
  });
  useEffect(() => () => dictation.current?.cancel(), []);
  const streamRef = useRef<string | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const logEnd = useRef<HTMLDivElement>(null);
  const pending = useRef<Pending | null>(null);
  // finché l'utente non ha messo il cursore nelle note, il testo va in fondo
  const touched = useRef(false);

  const reload = useCallback(
    () =>
      api
        .getChat(meetingId)
        .then((ms) => setTurns(turnsFrom(ms)))
        .catch(() => {}),
    [meetingId],
  );
  useEffect(() => {
    reload();
  }, [reload]);

  // messaggi arrivati da un altro Mac: la conversazione si rilegge (non mentre arriva una risposta)
  useEffect(
    () =>
      on("vault-synced", (ids) => {
        if (streamRef.current === null && (ids.includes(meetingId) || ids.includes(`chat:${meetingId}`)))
          reload();
      }),
    [meetingId, reload],
  );

  useEffect(() => {
    if (!editor) return;
    if (editor.isFocused) touched.current = true;
    // tornando a scrivere nella nota, la conversazione lascia lo spazio alla nota
    const onFocus = () => {
      touched.current = true;
      setExpanded(false);
    };
    const onSelection = () => {
      setSelection(selectionOf(editor));
      setIgnoreSelection(false);
    };
    const onDoc = () => setDocTick((n) => n + 1);
    setSelection(selectionOf(editor));
    editor.on("focus", onFocus);
    editor.on("selectionUpdate", onSelection);
    editor.on("update", onDoc);
    return () => {
      editor.off("focus", onFocus);
      editor.off("selectionUpdate", onSelection);
      editor.off("update", onDoc);
    };
  }, [editor]);

  useEffect(
    () =>
      on("llm-delta", (d) => {
        if (d.streamId === streamRef.current) setStreaming((s) => (s ?? "") + d.delta);
      }),
    [],
  );

  // chiudendo la nota, una risposta in arrivo non serve più
  useEffect(
    () => () => {
      if (streamRef.current) api.cancelStream(streamRef.current).catch(() => {});
    },
    [],
  );

  const busy = streaming !== null;
  const onBusyRef = useRef(onBusy);
  onBusyRef.current = onBusy;
  useEffect(() => onBusyRef.current(busy), [busy]);
  useEffect(() => () => onBusyRef.current(false), []);

  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = Math.min(el.scrollHeight, MAX_INPUT_HEIGHT) + "px";
  }, [input, focused]);

  useEffect(() => {
    logEnd.current?.scrollIntoView({ block: "end" });
  }, [turns.length, streaming, expanded]);

  // aperto con ✦ (o ⌘J), il cursore è già nel campo; aprire la nota invece non glielo porta
  const wasOpen = useRef(open);
  useEffect(() => {
    if (open && !wasOpen.current && active) field.current?.focus();
    wasOpen.current = open;
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- solo quando lo si apre
  }, [open]);

  // ⌘J: apre il campo, e da lì torna alla nota e ritorno
  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        if (!open) onOpenChange(true);
        else if (document.activeElement === field.current) editor?.commands.focus();
        else field.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, open, onOpenChange, editor]);

  const update = useCallback(
    (id: number, patch: Partial<Turn>) =>
      setTurns((ts) => ts.map((x) => (x.id === id ? { ...x, ...patch } : x))),
    [],
  );

  /** Mette il testo nelle note e ritorna il documento che ne esce, o l'errore da mostrare. */
  const apply = useCallback(
    (ed: Editor, action: WriteAction, text: string, sel: Selected | null): Applied => {
      const before = ed.state.doc;
      let from: number;
      let to: number;
      if (action === "replace" && sel) {
        // la nota può essere cambiata mentre l'AI scriveva: si sostituisce solo se il testo è ancora quello
        ({ from, to } = sel);
        if (to > before.content.size || before.textBetween(from, to, "\n", " ") !== sel.text)
          return { error: t("La nota è cambiata nel frattempo: il testo non è stato sostituito") };
      } else if (action === "replace") {
        from = 0;
        to = before.content.size;
      } else {
        // dopo il blocco in cui sta il cursore (o la selezione), oppure in fondo; una riga vuota la si riempie
        const $at = touched.current
          ? before.resolve(Math.min(ed.state.selection.to, before.content.size))
          : before.resolve(before.content.size);
        const index = $at.depth > 0 ? $at.index(0) : Math.max(0, $at.index(0) - 1);
        const block = before.maybeChild(index);
        let start = 0;
        for (let i = 0; i < index; i++) start += before.child(i).nodeSize;
        if (block && block.isTextblock && block.content.size === 0) {
          from = start;
          to = start + block.nodeSize;
        } else {
          from = to = block ? start + block.nodeSize : before.content.size;
        }
      }
      const parsed = parseMarkdown(ed, text.trim());
      // un solo paragrafo al posto di una selezione dentro una riga resta su quella riga
      const depth =
        action === "replace" && sel && parsed.childCount === 1 && parsed.firstChild!.isTextblock ? 1 : 0;
      let end: number;
      try {
        const tr = ed.state.tr.replaceRange(from, to, new Slice(parsed.content, depth, depth));
        end = tr.mapping.map(to, 1);
        // il testo sostituito resta selezionato, per ritoccarlo con la richiesta dopo; dopo
        // un'aggiunta il cursore va in fondo, così più testi incollati di fila restano in ordine
        tr.setSelection(
          action === "replace" && sel
            ? TextSelection.between(tr.doc.resolve(from), tr.doc.resolve(end))
            : TextSelection.near(tr.doc.resolve(end), -1),
        );
        ed.view.dispatch(tr);
      } catch {
        return { error: t("Il testo dell'AI non è entrato nelle note. Riprova.") };
      }
      touched.current = true;
      const after = ed.state.doc;
      if (after === before) return { error: t("Il testo dell'AI non è entrato nelle note. Riprova.") };
      glow(ed, from, end);
      return { after };
    },
    [],
  );

  /** Mette nelle note il testo di una richiesta. */
  const land = useCallback(
    (ed: Editor, p: Pending) => {
      const r = apply(ed, p.action, p.text, p.selection);
      if ("error" in r) update(p.turnId, { error: r.error });
      else {
        update(p.turnId, { action: p.action, text: p.text, after: r.after });
        // il risultato si vede nella nota: della conversazione resta una riga
        setExpanded(false);
        setFull(false);
      }
    },
    [apply, update],
  );

  // una risposta arrivata mentre si guardavano le note AI entra appena l'editor torna
  useEffect(() => {
    const p = pending.current;
    if (!editor || !p) return;
    pending.current = null;
    land(editor, p);
  }, [editor, land]);

  const target = ignoreSelection ? null : selection;
  const words = target ? target.text.trim().split(/\s+/).length : 0;
  const withTranscript = (transcriptChoice ?? true) && transcriptCount > 0;

  const send = async (raw: string, opts: { transcript?: boolean } = {}) => {
    const ask = raw.trim();
    if (!ask || busy) return;
    if (opts.transcript) setTranscriptChoice(true);
    const id = -Date.now();
    const sel = target;
    setTurns((ts) => [...ts, { id, ask, withSelection: !!sel }]);
    setInput("");
    setExpanded(true);
    setLiveId(id);
    const sid = newStreamId();
    streamRef.current = sid;
    setStreaming("");
    try {
      const res = await api.writeNotes(
        {
          meetingId,
          instruction: ask,
          notes: editor ? markdownOf(editor) : notes,
          selection: sel?.text ?? null,
          transcript: (opts.transcript ?? withTranscript) && transcriptCount > 0,
        },
        sid,
      );
      if (res.action === "reply") update(id, { action: "reply", text: res.text });
      else {
        const p: Pending = { turnId: id, action: res.action, text: res.text, selection: sel };
        if (editor) land(editor, p);
        else pending.current = p;
      }
    } catch (e) {
      update(id, { error: errorText(e) });
      // la richiesta torna nel campo, per riprovare o correggerla
      setInput((cur) => cur || ask);
    } finally {
      streamRef.current = null;
      setStreaming(null);
      setLiveId(null);
    }
  };

  /** «Inserisci nella nota» sotto una risposta in chat. */
  const insertReply = (turn: Turn) => {
    if (!editor || !turn.text) return;
    const r = apply(editor, "insert", turn.text, null);
    if ("error" in r) toast(r.error);
    else {
      update(turn.id, { after: r.after, undone: false });
      // si torna alla nota, dove la risposta si illumina
      setFull(false);
    }
  };

  const copy = async (md: string, format: CopyFormat) => {
    try {
      await copyText({ md, editor }, format);
      toast(
        format === "markdown" ? t("Markdown copiato negli appunti") : t("Risposta copiata negli appunti"),
      );
    } catch (e) {
      toast(errorText(e));
    }
  };

  const undo = (turn: Turn) => {
    if (!editor || editor.state.doc !== turn.after) return;
    editor.chain().undo().run();
    update(turn.id, { after: undefined, undone: true });
  };

  const clear = async () => {
    await api.clearChat(meetingId).catch(() => {});
    setTurns([]);
    setExpanded(false);
    field.current?.focus();
  };

  const notesEmpty = editor ? editor.isEmpty : !notes.trim();
  const suggestions: { label: string; run: () => void }[] = [];
  if (!notesEmpty)
    suggestions.push({
      label: t("Sistema le mie note"),
      run: () =>
        send(
          t(
            "Sistema le mie note: grammatica, chiarezza e formato (titoli, elenchi, grassetto), senza togliere nulla",
          ),
        ),
    });
  suggestions.push({
    label: t("Tabella…"),
    run: () => {
      setInput(t("Crea una tabella con le colonne: "));
      field.current?.focus();
    },
  });
  if (!notesEmpty || transcriptCount > 0)
    suggestions.push({
      label: t("Estrai le azioni"),
      run: () => send(t("Aggiungi una checklist con le azioni: chi, cosa, entro quando")),
    });
  if (transcriptCount > 0) {
    suggestions.push({
      label: t("Riassumi la riunione"),
      run: () =>
        send(t("Scrivi un riassunto della riunione in punti, con decisioni e azioni"), { transcript: true }),
    });
    suggestions.push({
      label: t("Scrivi una email di follow-up"),
      run: () => send(t("Scrivi una email di follow-up"), { transcript: true }),
    });
    suggestions.push({
      label: t("Cosa non è stato deciso?"),
      run: () => send(t("Cosa non è stato deciso?"), { transcript: true }),
    });
  }
  const showSuggestions = focused && !input && !busy && turns.length === 0;
  const showLog = full || busy || showSuggestions || (expanded && turns.length > 0);
  // la conversazione aperta è una chat: un pannello suo, distinto dalla nota
  const chatting = full || (showLog && turns.length > 0);
  // a riposo il campo è una riga sola; si allarga quando ci si scrive. Con la conversazione aperta
  // resta com'è: un clic su un suo bottone toglie il fuoco al campo, e un campo che si stringe
  // sposterebbe il bottone sotto il puntatore
  const compact = !focused && !input && !busy && !chatting && micPhase === "idle";
  const last = turns.at(-1);

  const doneLabel = (turn: Turn) =>
    turn.action === "replace"
      ? turn.past
        ? t("Note aggiornate")
        : turn.withSelection
          ? t("Selezione sostituita")
          : t("Note riscritte")
      : t("Aggiunto alle note");

  const canUndo = (turn: Turn) => !!editor && !!turn.after && editor.state.doc === turn.after;

  /** Com'è andata l'ultima richiesta, in una riga: quello che resta a conversazione chiusa. */
  const status = (turn: Turn) => {
    if (turn.error) return <span className="scribe-status failed">{turn.error}</span>;
    if (turn.undone && turn.action !== "reply")
      return <span className="scribe-status">{t("Annullato")}</span>;
    if (turn.action === "reply")
      return (
        <span className="scribe-status">
          <Sparkles /> {plain(turn.text ?? "")}
        </span>
      );
    if (!turn.action) return null;
    return (
      <>
        <span className="scribe-check" aria-hidden>
          ✓
        </span>
        <span className="scribe-status">{doneLabel(turn)}</span>
        {canUndo(turn) && (
          <button type="button" className="scribe-undo" onClick={() => undo(turn)}>
            {t("↶ Annulla")}
          </button>
        )}
      </>
    );
  };

  return (
    <div
      className={
        "scribe" + (compact ? " compact" : "") + (chatting ? " chatting" : "") + (full ? " full" : "")
      }
      hidden={!open || !active}
    >
      <div className="scribe-panel">
        {(turns.length > 0 || full) && (
          // i bottoni della barra non tolgono il fuoco al campo: compattandosi lo sposterebbe
          // sotto il puntatore e il clic andrebbe a vuoto
          <div className="scribe-bar" onMouseDown={(e) => e.preventDefault()}>
            {chatting ? (
              <span className="scribe-title">
                <Sparkles /> {t("Assistente AI")}
              </span>
            ) : (
              last && status(last)
            )}
            <div className="spacer" />
            {!busy && (
              <button
                type="button"
                className="scribe-toggle"
                onClick={clear}
                title={t("Nuova conversazione")}
              >
                {t("Pulisci")}
              </button>
            )}
            {!busy && !full && (
              <button
                type="button"
                className="scribe-toggle"
                aria-expanded={showLog}
                onClick={() => setExpanded(!showLog)}
                title={showLog ? t("Riduci la conversazione a una riga") : t("Mostra la conversazione")}
              >
                {showLog ? t("Riduci ▾") : t("Conversazione ({n}) ▴", { n: turns.length })}
              </button>
            )}
            <button
              type="button"
              className="scribe-toggle scribe-full"
              aria-pressed={full}
              onClick={() => {
                setFull(!full);
                setExpanded(true);
                field.current?.focus();
              }}
              title={full ? t("Torna alla nota (Esc)") : t("Conversazione a tutta pagina")}
              aria-label={full ? t("Torna alla nota (Esc)") : t("Conversazione a tutta pagina")}
            >
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d={full ? SHRINK : GROW} />
              </svg>
            </button>
          </div>
        )}

        {showLog && (
          <div className="scribe-log" aria-live="polite">
            {showSuggestions && (
              <div className="scribe-suggestions">
                {suggestions.map((s) => (
                  <button
                    key={s.label}
                    type="button"
                    className="suggestion"
                    // il campo non perde il fuoco: le proposte restano dove sono
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={s.run}
                  >
                    {s.label}
                  </button>
                ))}
              </div>
            )}
            {turns.map((turn) => (
              <div key={turn.id} className="scribe-turn">
                {turn.ask && (
                  <div className="scribe-ask" title={turn.ask.length > LONG_ASK ? undefined : turn.ask}>
                    {/* le richieste vecchie restano corte: il loro risultato è già nelle note */}
                    <span className="scribe-clip">{turn.ask}</span>
                    {turn.ask.length > LONG_ASK && (
                      <span className="muted small">
                        {t("Testo incollato · {n} caratteri", { n: turn.ask.length.toLocaleString() })}
                      </span>
                    )}
                  </div>
                )}
                {turn.id === liveId && (
                  <div className="scribe-result writing">
                    <span className="scribe-mark" aria-hidden>
                      <Sparkles />
                    </span>
                    {streaming && visible(streaming) ? (
                      <div className="scribe-preview">
                        <Markdown text={visible(streaming)} />
                      </div>
                    ) : (
                      <span className="thinking" aria-label={t("L'AI sta scrivendo…")}>
                        <i />
                        <i />
                        <i />
                      </span>
                    )}
                  </div>
                )}
                {turn.action === "reply" && (
                  <div className="scribe-result">
                    <span className="scribe-mark" aria-hidden>
                      <Sparkles />
                    </span>
                    <div className="scribe-answer">
                      <Markdown text={turn.text ?? ""} />
                      <div className="scribe-actions" onMouseDown={(e) => e.preventDefault()}>
                        {canUndo(turn) ? (
                          <>
                            <span className="scribe-check" aria-hidden>
                              ✓
                            </span>
                            <span>{t("Inserita nella nota")}</span>
                            <button type="button" className="scribe-undo" onClick={() => undo(turn)}>
                              {t("↶ Annulla")}
                            </button>
                          </>
                        ) : (
                          <button
                            type="button"
                            className="btn small"
                            disabled={!editor}
                            onClick={() => insertReply(turn)}
                            title={t("Aggiunge la risposta alle note, dopo la riga con il cursore")}
                          >
                            {t("↓ Inserisci nella nota")}
                          </button>
                        )}
                        <CopyButton
                          className="btn small ghost"
                          onCopy={(format) => copy(turn.text ?? "", format)}
                        >
                          {t("Copia")}
                        </CopyButton>
                      </div>
                    </div>
                  </div>
                )}
                {(turn.action === "insert" || turn.action === "replace") && !turn.undone && (
                  <div className="scribe-result done">
                    <span className="scribe-check" aria-hidden>
                      ✓
                    </span>
                    <span>{doneLabel(turn)}</span>
                    {canUndo(turn) && (
                      <button type="button" className="scribe-undo" onClick={() => undo(turn)}>
                        {t("↶ Annulla")}
                      </button>
                    )}
                  </div>
                )}
                {turn.undone && turn.action !== "reply" && (
                  <div className="scribe-result done">{t("Annullato")}</div>
                )}
                {turn.error && <div className="scribe-result failed">{turn.error}</div>}
              </div>
            ))}
            <div ref={logEnd} />
          </div>
        )}

        <form
          className="composer scribe-composer"
          onSubmit={(e) => {
            e.preventDefault();
            send(input);
          }}
        >
          <div className="composer-box" onClick={() => field.current?.focus()}>
            <textarea
              ref={field}
              rows={1}
              value={input}
              placeholder={
                target
                  ? t("Cosa faccio con la selezione? Sistemala, accorciala, fanne una tabella…")
                  : t("Scrivi, incolla o chiedi qualcosa sulla nota…")
              }
              aria-label={t("Richiesta all'assistente AI")}
              onChange={(e) => setInput(e.target.value)}
              onFocus={() => setFocused(true)}
              onBlur={() => setFocused(false)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  send(input);
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  // a tutta pagina Esc riporta alla nota; altrimenti chiude il campo
                  if (full) setFull(false);
                  else {
                    onOpenChange(false);
                    editor?.commands.focus();
                  }
                }
              }}
            />
            <div className="composer-actions">
              {target && (
                <button
                  type="button"
                  className="scribe-chip on"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={(e) => {
                    e.stopPropagation();
                    setIgnoreSelection(true);
                  }}
                  title={t("La richiesta lavora sul testo selezionato. Clic per lavorare su tutta la nota.")}
                >
                  {words === 1 ? t("Selezione: 1 parola") : t("Selezione: {n} parole", { n: words })}
                  <span aria-hidden> ×</span>
                </button>
              )}
              {transcriptCount > 0 && (withTranscript || !compact) && (
                <button
                  type="button"
                  className={"scribe-chip" + (withTranscript ? " on" : "")}
                  aria-pressed={withTranscript}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={(e) => {
                    e.stopPropagation();
                    setTranscriptChoice(!withTranscript);
                  }}
                  title={
                    withTranscript
                      ? t(
                          "L'AI legge anche la trascrizione e le note AI. Clic per toglierle quando sistemi solo del testo: costa meno.",
                        )
                      : t("Fa leggere all'AI anche la trascrizione ({n} frasi) e le note AI.", {
                          n: transcriptCount,
                        })
                  }
                >
                  {withTranscript ? t("Trascrizione della riunione ✓") : t("+ Trascrizione della riunione")}
                </button>
              )}
              <div className="spacer" />
              {!busy && !compact && <span className="composer-hint">{t("↵ invia · ⌘J")}</span>}
              {!busy && (
                <button
                  type="button"
                  className={"mic-btn scribe-mic" + (micPhase === "listening" ? " on" : "")}
                  title={micTitle(micPhase)}
                  aria-label={micTitle(micPhase)}
                  disabled={micPhase === "transcribing"}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={(e) => {
                    e.stopPropagation();
                    dictation.current?.toggle();
                  }}
                  dangerouslySetInnerHTML={{ __html: micContent(micPhase) }}
                />
              )}
              {busy ? (
                <button
                  type="button"
                  className="send stop"
                  title={t("Interrompi la risposta")}
                  aria-label={t("Interrompi la risposta")}
                  onClick={() => streamRef.current && api.cancelStream(streamRef.current).catch(() => {})}
                >
                  ■
                </button>
              ) : (
                <button
                  className="send"
                  disabled={!input.trim()}
                  title={t("Invia")}
                  aria-label={t("Invia")}
                  onMouseDown={(e) => e.preventDefault()}
                >
                  ↑
                </button>
              )}
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
