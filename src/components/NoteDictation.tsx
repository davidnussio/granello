import { useEffect, useRef, useState } from "react";
import type { Editor } from "@tiptap/react";
import { createLiveDictation, type LiveDictationPhase } from "../editor/dictation";
import { DICTATE_EVENT } from "../editor/plugins/voice";
import { t } from "../i18n";

/**
 * Dettatura nella nota: dal menu "/" o con ⇧⌘D si parla e il testo entra al cursore, una frase
 * alla volta, trascritto in locale. Mentre ascolta, nella barra in basso lampeggia un segnale
 * con il tempo e il bottone per fermare (anche Esc o di nuovo ⇧⌘D).
 */

interface Props {
  /** L'editor in cui dettare con la scorciatoia: quello delle note, se c'è. */
  fallback: () => Editor | null;
}

/** Aggiunge il testo detto al cursore, staccato da quello che c'è prima. */
function insertSpoken(editor: Editor, text: string) {
  const { from } = editor.state.selection;
  const before = editor.state.doc.textBetween(Math.max(0, from - 1), from, "\n", "\n");
  const spaced = before && !/\s/.test(before) ? ` ${text}` : text;
  editor.chain().insertContent({ type: "text", text: spaced }).scrollIntoView().run();
}

const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

export default function NoteDictation({ fallback }: Props) {
  const [phase, setPhase] = useState<LiveDictationPhase>("idle");
  const [busy, setBusy] = useState(false);
  const [seconds, setSeconds] = useState(0);
  const target = useRef<Editor | null>(null);
  const live = useRef<ReturnType<typeof createLiveDictation>>();
  live.current ??= createLiveDictation(
    setPhase,
    (text) => {
      const editor = target.current;
      if (editor && !editor.isDestroyed) insertSpoken(editor, text);
    },
    setBusy,
  );

  const fallbackRef = useRef(fallback);
  fallbackRef.current = fallback;

  useEffect(() => {
    const dictation = live.current!;
    const toggle = (editor: Editor | null) => {
      if (dictation.phase === "listening") return void dictation.stop();
      if (dictation.phase !== "idle" || !editor) return;
      target.current = editor;
      // dalla scorciatoia, senza un cursore nella nota: si scrive in fondo
      if (!editor.isFocused) editor.commands.focus("end");
      setSeconds(0);
      void dictation.start();
    };
    const onAsk = (e: Event) => toggle((e as CustomEvent<Editor>).detail);
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        toggle(fallbackRef.current());
      } else if (e.key === "Escape" && dictation.phase === "listening") {
        e.preventDefault();
        void dictation.stop();
      }
    };
    window.addEventListener(DICTATE_EVENT, onAsk);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener(DICTATE_EVENT, onAsk);
      window.removeEventListener("keydown", onKey);
      // chiudendo la nota, quello che si stava dicendo non ha più dove andare
      dictation.cancel();
    };
  }, []);

  useEffect(() => {
    if (phase !== "listening") return;
    const timer = window.setInterval(() => setSeconds((s) => s + 1), 1000);
    return () => window.clearInterval(timer);
  }, [phase]);

  if (phase === "idle") return null;
  const finishing = phase === "finishing";
  return (
    <div className={"dictating" + (finishing ? " finishing" : "")} role="status">
      <span className="dictating-dot" aria-hidden />
      <span className="dictating-label">
        {finishing ? t("Scrivo l'ultima frase…") : busy ? t("Trascrivo…") : t("Ti ascolto")}
      </span>
      {!finishing && <span className="mono">{mmss(seconds)}</span>}
      {!finishing && (
        <button
          type="button"
          className="dictating-stop"
          // il cursore resta nella nota: il testo continua ad arrivare lì
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => void live.current?.stop()}
          title={t("Ferma la dettatura (Esc o ⇧⌘D)")}
        >
          ■ {t("Ferma")}
        </button>
      )}
    </div>
  );
}
