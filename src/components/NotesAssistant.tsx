import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Editor } from "@tiptap/react";
import { DOMParser as PMDOMParser, Slice, type Node as PMNode } from "@tiptap/pm/model";
import { TextSelection } from "@tiptap/pm/state";
import { api, errorText, newStreamId, on } from "../api";
import type { WriteAction, WriteTurn } from "../types";
import { Sparkles } from "../sparkles";
import Markdown from "./Markdown";
import { t } from "../i18n";

/**
 * L'assistente di scrittura sotto «Le mie note»: si incolla testo disordinato o si chiede una
 * tabella, una lista, una correzione, e il risultato entra direttamente nelle note. La
 * trascrizione la legge solo se l'utente la aggiunge, perché costa. La conversazione vive solo
 * finché la nota è aperta: non si salva e non si sincronizza.
 */

interface Props {
  meetingId: string;
  /** L'editor delle note; null mentre si guardano le note AI. */
  editor: Editor | null;
  /** Le note salvate, se l'editor non c'è. */
  notes: string;
  transcriptCount: number;
  /** Nascosto (ma vivo) mentre si guardano le note AI: una risposta in arrivo non si perde. */
  hidden: boolean;
}

interface Turn {
  id: number;
  ask: string;
  withSelection: boolean;
  /** Finché manca, l'AI sta scrivendo. */
  action?: WriteAction;
  reply?: string;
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

const MAX_INPUT_HEIGHT = 200;
/** Una richiesta più lunga di così è testo incollato: nel registro se ne vede l'inizio. */
const LONG_ASK = 280;

/** Toglie il segnaposto della prima riga (anche a metà) dal testo che arriva. */
function visible(s: string): string {
  const head = s.match(/^\s*[*#\s]*\[\[(INSERT|REPLACE|REPLY)\]\][*\s]*/);
  if (head) return s.slice(head[0].length);
  return /^\s*[*#\s]*\[\[?[A-Z]*\]?$/.test(s) ? "" : s;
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

export default function NotesAssistant({ meetingId, editor, notes, transcriptCount, hidden }: Props) {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [input, setInput] = useState("");
  const [streaming, setStreaming] = useState<string | null>(null);
  const [withTranscript, setWithTranscript] = useState(false);
  const [selection, setSelection] = useState<Selected | null>(null);
  const [ignoreSelection, setIgnoreSelection] = useState(false);
  const [focused, setFocused] = useState(false);
  // ogni cambio del documento ridisegna: «Annulla» sparisce quando la nota cambia ancora
  const [, setDocTick] = useState(0);
  const streamRef = useRef<string | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const logEnd = useRef<HTMLDivElement>(null);
  const pending = useRef<Pending | null>(null);
  // finché l'utente non ha messo il cursore nelle note, il testo va in fondo
  const touched = useRef(false);

  useEffect(() => {
    if (!editor) return;
    if (editor.isFocused) touched.current = true;
    const onFocus = () => (touched.current = true);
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

  useLayoutEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = Math.min(el.scrollHeight, MAX_INPUT_HEIGHT) + "px";
  }, [input]);

  useEffect(() => {
    logEnd.current?.scrollIntoView({ block: "end" });
  }, [turns.length, streaming]);

  // ⌘J: dalle note alla richiesta e ritorno
  useEffect(() => {
    if (hidden) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        if (document.activeElement === field.current) editor?.commands.focus();
        else field.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hidden, editor]);

  const update = useCallback(
    (id: number, patch: Partial<Turn>) =>
      setTurns((ts) => ts.map((x) => (x.id === id ? { ...x, ...patch } : x))),
    [],
  );

  /** Mette il testo nelle note. Ritorna un errore da mostrare, o null. */
  const apply = useCallback(
    (ed: Editor, p: Pending): string | null => {
      const before = ed.state.doc;
      let from: number;
      let to: number;
      if (p.action === "replace" && p.selection) {
        // la nota può essere cambiata mentre l'AI scriveva: si sostituisce solo se il testo è ancora quello
        ({ from, to } = p.selection);
        if (to > before.content.size || before.textBetween(from, to, "\n", " ") !== p.selection.text)
          return t("La nota è cambiata nel frattempo: il testo non è stato sostituito");
      } else if (p.action === "replace") {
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
      const parsed = parseMarkdown(ed, p.text.trim());
      // un solo paragrafo al posto di una selezione dentro una riga resta su quella riga
      const open =
        p.action === "replace" && p.selection && parsed.childCount === 1 && parsed.firstChild!.isTextblock
          ? 1
          : 0;
      let end: number;
      try {
        const tr = ed.state.tr.replaceRange(from, to, new Slice(parsed.content, open, open));
        end = tr.mapping.map(to, 1);
        // il testo sostituito resta selezionato, per ritoccarlo con la richiesta dopo; dopo
        // un'aggiunta il cursore va in fondo, così più testi incollati di fila restano in ordine
        tr.setSelection(
          p.action === "replace" && p.selection
            ? TextSelection.between(tr.doc.resolve(from), tr.doc.resolve(end))
            : TextSelection.near(tr.doc.resolve(end), -1),
        );
        ed.view.dispatch(tr);
      } catch {
        return t("Il testo dell'AI non è entrato nelle note. Riprova.");
      }
      touched.current = true;
      const after = ed.state.doc;
      if (after === before) return t("Il testo dell'AI non è entrato nelle note. Riprova.");
      glow(ed, from, end);
      update(p.turnId, { action: p.action, after });
      return null;
    },
    [update],
  );

  // una risposta arrivata mentre si guardavano le note AI entra appena l'editor torna
  useEffect(() => {
    const p = pending.current;
    if (!editor || !p) return;
    pending.current = null;
    const error = apply(editor, p);
    if (error) update(p.turnId, { error });
  }, [editor, apply, update]);

  const busy = streaming !== null;
  const target = ignoreSelection ? null : selection;
  const words = target ? target.text.trim().split(/\s+/).length : 0;

  const send = async (raw: string, opts: { transcript?: boolean } = {}) => {
    const ask = raw.trim();
    if (!ask || busy) return;
    const useTranscript = opts.transcript ?? withTranscript;
    if (opts.transcript) setWithTranscript(true);
    const history: WriteTurn[] = turns
      .filter((x) => x.action && !x.error && !x.undone)
      .map((x) => ({ ask: x.ask, action: x.action!, reply: x.reply }));
    const id = Date.now();
    const sel = target;
    setTurns((ts) => [...ts, { id, ask, withSelection: !!sel }]);
    setInput("");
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
          transcript: useTranscript && transcriptCount > 0,
          history,
        },
        sid,
      );
      if (res.action === "reply") update(id, { action: "reply", reply: res.text });
      else {
        const p: Pending = { turnId: id, action: res.action, text: res.text, selection: sel };
        if (editor) {
          const error = apply(editor, p);
          if (error) update(id, { error });
        } else pending.current = p;
      }
    } catch (e) {
      update(id, { error: errorText(e) });
      // la richiesta torna nel campo, per riprovare o correggerla
      setInput((cur) => cur || ask);
    } finally {
      streamRef.current = null;
      setStreaming(null);
    }
  };

  const undo = (turn: Turn) => {
    if (!editor || editor.state.doc !== turn.after) return;
    editor.chain().undo().run();
    update(turn.id, { action: undefined, after: undefined, undone: true });
  };

  const clear = () => {
    setTurns([]);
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
  if (!notesEmpty)
    suggestions.push({
      label: t("Estrai le azioni"),
      run: () =>
        send(t("Aggiungi una checklist con le azioni che emergono dalle note: chi, cosa, entro quando")),
    });
  if (transcriptCount > 0)
    suggestions.push({
      label: t("Riassumi la riunione"),
      run: () =>
        send(t("Scrivi un riassunto della riunione in punti, con decisioni e azioni"), { transcript: true }),
    });
  const showSuggestions = focused && !input && !busy && turns.length === 0;

  const doneLabel = (turn: Turn) =>
    turn.action === "replace"
      ? turn.withSelection
        ? t("Selezione sostituita")
        : t("Note riscritte")
      : t("Aggiunto alle note");

  return (
    <div className="scribe" hidden={hidden}>
      {(turns.length > 0 || showSuggestions) && (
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
          {turns.map((turn) => {
            const live = !turn.action && !turn.error && !turn.undone;
            return (
              <div key={turn.id} className="scribe-turn">
                <div className="scribe-ask" title={turn.ask.length > LONG_ASK ? undefined : turn.ask}>
                  {/* le richieste vecchie restano corte: il loro risultato è già nelle note */}
                  <span className="scribe-clip">{turn.ask}</span>
                  {turn.ask.length > LONG_ASK && (
                    <span className="muted small">
                      {t("Testo incollato · {n} caratteri", { n: turn.ask.length.toLocaleString() })}
                    </span>
                  )}
                </div>
                {live && (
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
                    <Markdown text={turn.reply ?? ""} />
                  </div>
                )}
                {(turn.action === "insert" || turn.action === "replace") && (
                  <div className="scribe-result done">
                    <span className="scribe-check" aria-hidden>
                      ✓
                    </span>
                    <span>{doneLabel(turn)}</span>
                    {editor && editor.state.doc === turn.after && (
                      <button type="button" className="scribe-undo" onClick={() => undo(turn)}>
                        {t("↶ Annulla")}
                      </button>
                    )}
                  </div>
                )}
                {turn.undone && <div className="scribe-result done">{t("Annullato")}</div>}
                {turn.error && <div className="scribe-result failed">{turn.error}</div>}
              </div>
            );
          })}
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
                : t("Incolla appunti da sistemare, o chiedi una tabella, una lista…")
            }
            aria-label={t("Richiesta all'assistente di scrittura")}
            onChange={(e) => setInput(e.target.value)}
            onFocus={() => setFocused(true)}
            onBlur={() => setFocused(false)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                send(input);
              } else if (e.key === "Escape") {
                e.preventDefault();
                editor?.commands.focus();
              }
            }}
          />
          <div className="composer-actions">
            {target && (
              <button
                type="button"
                className="scribe-chip on"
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
            {transcriptCount > 0 && (
              <button
                type="button"
                className={"scribe-chip" + (withTranscript ? " on" : "")}
                aria-pressed={withTranscript}
                onClick={(e) => {
                  e.stopPropagation();
                  setWithTranscript((v) => !v);
                }}
                title={
                  withTranscript
                    ? t("L'AI legge anche la trascrizione. Clic per toglierla.")
                    : t(
                        "Fa leggere all'AI anche la trascrizione ({n} frasi). Aggiungila solo quando serve: costa di più.",
                        {
                          n: transcriptCount,
                        },
                      )
                }
              >
                {withTranscript ? (
                  <>
                    {t("Trascrizione della riunione")}
                    <span aria-hidden> ×</span>
                  </>
                ) : (
                  t("+ Trascrizione della riunione")
                )}
              </button>
            )}
            <div className="spacer" />
            {turns.length > 0 && !busy && (
              <button
                type="button"
                className="btn small ghost"
                onClick={(e) => {
                  e.stopPropagation();
                  clear();
                }}
                title={t("Nuova conversazione")}
              >
                {t("Pulisci")}
              </button>
            )}
            {!busy && <span className="composer-hint">{t("↵ invia · ⌘J")}</span>}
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
              <button className="send" disabled={!input.trim()} title={t("Invia")} aria-label={t("Invia")}>
                ↑
              </button>
            )}
          </div>
        </div>
      </form>
    </div>
  );
}
