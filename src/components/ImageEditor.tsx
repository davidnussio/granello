import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { api, errorText, type Attachment } from "../api";
import { t } from "../i18n";

interface Props {
  /** Percorso dell'allegato, `attachments/…`. */
  src: string;
  onClose: () => void;
  /** Mette nella nota l'immagine nuova, già salvata. Un errore resta scritto nella finestra. */
  onSaved: (image: Attachment) => Promise<void>;
}

type Tool = "crop" | "highlight" | "pen" | "arrow" | "cover";
type Point = { x: number; y: number };
interface Rect extends Point {
  w: number;
  h: number;
}
/** Un segno sull'immagine, in pixel dell'immagine originale. */
type Mark =
  | { kind: "crop"; rect: Rect }
  | { kind: "cover"; rect: Rect }
  | { kind: "highlight"; rect: Rect; color: string }
  | { kind: "pen" | "arrow"; points: Point[]; color: string; width: number };

const COLORS: { css: string; label: () => string }[] = [
  { css: "#e5383b", label: () => t("Rosso") },
  { css: "#ffd60a", label: () => t("Giallo") },
  { css: "#2fbf71", label: () => t("Verde") },
  { css: "#2f80ed", label: () => t("Blu") },
];
const TOOLS: { id: Tool; label: () => string; icon: string }[] = [
  { id: "crop", label: () => t("Ritaglia"), icon: "M6 2v16h16M2 6h16v16" },
  { id: "highlight", label: () => t("Evidenzia"), icon: "M4 20h16M6 15l9-11 4 3-9 11H6z" },
  { id: "pen", label: () => t("Penna"), icon: "M4 20l1-5L16 4l4 4L9 19z" },
  { id: "arrow", label: () => t("Freccia"), icon: "M5 19L19 5M9 5h10v10" },
  { id: "cover", label: () => t("Copri"), icon: "M4 7h16v10H4zM4 13l6-6M8 17L18 7M14 17l6-6" },
];

const within = (v: number) => Math.min(1, Math.max(0, v));
const rectOf = (a: Point, b: Point): Rect => ({
  x: Math.min(a.x, b.x),
  y: Math.min(a.y, b.y),
  w: Math.abs(a.x - b.x),
  h: Math.abs(a.y - b.y),
});

/** La parte visibile: l'ultimo ritaglio, oppure tutta l'immagine. */
function viewOf(image: HTMLImageElement, marks: Mark[]): Rect {
  const crop = marks.findLast((m) => m.kind === "crop");
  return crop && "rect" in crop ? crop.rect : { x: 0, y: 0, w: image.naturalWidth, h: image.naturalHeight };
}

function drawMark(ctx: CanvasRenderingContext2D, mark: Mark) {
  if (mark.kind === "crop") return;
  if (mark.kind === "cover") {
    // opaco: sotto non si deve poter leggere niente
    ctx.fillStyle = "#111111";
    ctx.fillRect(mark.rect.x, mark.rect.y, mark.rect.w, mark.rect.h);
    return;
  }
  if (mark.kind === "highlight") {
    // trasparente e non "multiply": si vede anche sulle slide scure
    ctx.globalAlpha = 0.38;
    ctx.fillStyle = mark.color;
    ctx.fillRect(mark.rect.x, mark.rect.y, mark.rect.w, mark.rect.h);
    ctx.globalAlpha = 1;
    return;
  }
  const { points, width, color } = mark;
  const [first] = points;
  const last = points[points.length - 1];
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(first.x, first.y);
  if (mark.kind === "pen") {
    for (const p of points.slice(1)) ctx.lineTo(p.x, p.y);
    // un solo punto non si vedrebbe: diventa un trattino minimo
    if (points.length === 1) ctx.lineTo(first.x + 0.1, first.y);
  } else {
    const angle = Math.atan2(last.y - first.y, last.x - first.x);
    const head = Math.min(width * 5, Math.hypot(last.x - first.x, last.y - first.y));
    ctx.lineTo(last.x, last.y);
    for (const side of [-1, 1]) {
      ctx.moveTo(last.x, last.y);
      ctx.lineTo(last.x - head * Math.cos(angle + side * 0.5), last.y - head * Math.sin(angle + side * 0.5));
    }
  }
  ctx.stroke();
}

/** Disegna l'immagine ritagliata con i suoi segni: la stessa cosa a schermo e nel file salvato. */
function draw(canvas: HTMLCanvasElement, image: HTMLImageElement, marks: Mark[], pending: Mark | null) {
  const view = viewOf(image, marks);
  const [w, h] = [Math.round(view.w), Math.round(view.h)];
  // cambiare le dimensioni svuota il canvas: solo quando servono
  if (canvas.width !== w) canvas.width = w;
  if (canvas.height !== h) canvas.height = h;
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.translate(-view.x, -view.y);
  ctx.drawImage(image, 0, 0);
  for (const mark of marks) drawMark(ctx, mark);
  if (!pending) return;
  if (pending.kind !== "crop") return drawMark(ctx, pending);
  // ciò che il ritaglio toglierà si scurisce
  const { rect } = pending;
  ctx.fillStyle = "rgba(0, 0, 0, 0.55)";
  ctx.beginPath();
  ctx.rect(view.x, view.y, view.w, view.h);
  ctx.rect(rect.x, rect.y, rect.w, rect.h);
  ctx.fill("evenodd");
}

/**
 * Finestra per ritagliare un'immagine della nota e disegnarci sopra. I segni entrano nei pixel
 * del file: ciò che è coperto o tagliato fuori non c'è più.
 */
export default function ImageEditor({ src, onClose, onSaved }: Props) {
  const [image, setImage] = useState<HTMLImageElement | null>(null);
  const [tool, setTool] = useState<Tool>("crop");
  const [color, setColor] = useState<Partial<Record<Tool, string>>>({ highlight: COLORS[1].css });
  const [marks, setMarks] = useState<Mark[]>([]);
  const [pending, setPending] = useState<Mark | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  /** Si sta chiudendo con dei segni non salvati: il secondo clic li scarta. */
  const [leaving, setLeaving] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const start = useRef<Point | null>(null);

  useEffect(() => root.current?.focus(), []);
  useEffect(() => {
    let alive = true;
    api
      .readAttachment(src)
      .then(async (url) => {
        const img = new Image();
        img.src = url;
        await img.decode();
        if (alive) setImage(img);
      })
      .catch(
        (e) => alive && setError(e instanceof DOMException ? t("Immagine non leggibile") : errorText(e)),
      );
    return () => {
      alive = false;
    };
  }, [src]);

  useEffect(() => {
    if (image && canvas.current) draw(canvas.current, image, marks, pending);
  }, [image, marks, pending]);

  const toolColor = color[tool] ?? COLORS[0].css;

  /** Dal puntatore ai pixel dell'immagine originale, senza uscire dalla parte visibile. */
  const at = (e: ReactPointerEvent): Point => {
    const box = canvas.current!.getBoundingClientRect();
    const view = viewOf(image!, marks);
    return {
      x: view.x + within((e.clientX - box.left) / box.width) * view.w,
      y: view.y + within((e.clientY - box.top) / box.height) * view.h,
    };
  };
  /** Quanti pixel dell'immagine fa un pixel a schermo: i tratti hanno sempre lo stesso spessore. */
  const ratio = () => canvas.current!.width / canvas.current!.getBoundingClientRect().width;

  const markTo = (from: Point, to: Point): Mark => {
    if (tool === "crop" || tool === "cover") return { kind: tool, rect: rectOf(from, to) };
    if (tool === "highlight") return { kind: tool, rect: rectOf(from, to), color: toolColor };
    const points = tool === "pen" && pending?.kind === "pen" ? [...pending.points, to] : [from, to];
    return { kind: tool, points, color: toolColor, width: 4 * ratio() };
  };

  const down = (e: ReactPointerEvent) => {
    if (!image || busy || e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    start.current = at(e);
    setLeaving(false);
    if (tool === "pen") {
      setPending({ kind: "pen", points: [start.current], color: toolColor, width: 4 * ratio() });
    }
  };
  const move = (e: ReactPointerEvent) => {
    if (start.current) setPending(markTo(start.current, at(e)));
  };
  const up = () => {
    if (!start.current) return;
    start.current = null;
    setPending(null);
    if (!pending) return;
    // un clic senza trascinare non è un ritaglio né un riquadro
    const min = 6 * ratio();
    if ("rect" in pending) {
      if (pending.rect.w < min || pending.rect.h < min) return;
      if (pending.kind === "crop") {
        // sui pixel interi, così il bordo non sfuma
        const { x, y, w, h } = pending.rect;
        const [left, top] = [Math.round(x), Math.round(y)];
        const rect = { x: left, y: top, w: Math.round(x + w) - left, h: Math.round(y + h) - top };
        setMarks([...marks, { kind: "crop", rect }]);
        return;
      }
    } else if (pending.kind === "arrow") {
      const [a, b] = pending.points;
      if (Math.hypot(a.x - b.x, a.y - b.y) < min) return;
    }
    setMarks([...marks, pending]);
  };
  const cancelDrag = () => {
    start.current = null;
    setPending(null);
  };

  const undo = useCallback(() => setMarks((list) => list.slice(0, -1)), []);
  const leave = () => {
    if (busy) return;
    if (marks.length && !leaving) setLeaving(true);
    else onClose();
  };

  const save = async () => {
    if (!image || busy) return;
    if (!marks.length) return onClose();
    setBusy(true);
    setError("");
    try {
      const out = document.createElement("canvas");
      draw(out, image, marks, null);
      // una foto resta JPEG: in PNG peserebbe molte volte tanto
      const photo = /\.(jpe?g|heic)$/i.test(src);
      const url = out.toDataURL(photo ? "image/jpeg" : "image/png", 0.92);
      const name = photo ? "immagine.jpg" : "immagine.png";
      await onSaved(await api.saveAttachment(name, url.slice(url.indexOf(",") + 1)));
      onClose();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };

  return (
    <div
      className="modal-bg"
      onMouseDown={(e) => e.target === e.currentTarget && !marks.length && leave()}
      onKeyDown={(e) => {
        // i tasti restano nella finestra: sotto c'è la nota
        e.stopPropagation();
        if (e.key === "Escape") {
          if (start.current) cancelDrag();
          else leave();
        } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z" && !e.shiftKey) {
          e.preventDefault();
          if (!busy) undo();
        } else if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
          e.preventDefault();
          void save();
        }
      }}
    >
      <div
        ref={root}
        className="modal image-editor"
        role="dialog"
        aria-modal="true"
        aria-label={t("Modifica l'immagine")}
        tabIndex={-1}
      >
        <div className="image-tools">
          <div className="image-tool-set" role="radiogroup" aria-label={t("Strumento")}>
            {TOOLS.map((item) => (
              <button
                key={item.id}
                type="button"
                role="radio"
                aria-checked={tool === item.id}
                className={"image-tool" + (tool === item.id ? " on" : "")}
                onClick={() => setTool(item.id)}
              >
                <svg
                  viewBox="0 0 24 24"
                  width="16"
                  height="16"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.8"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  aria-hidden="true"
                >
                  <path d={item.icon} />
                </svg>
                {item.label()}
              </button>
            ))}
          </div>
          {tool !== "crop" && tool !== "cover" && (
            <div className="image-colors" role="radiogroup" aria-label={t("Colore")}>
              {COLORS.map((c) => (
                <button
                  key={c.css}
                  type="button"
                  role="radio"
                  aria-checked={toolColor === c.css}
                  aria-label={c.label()}
                  title={c.label()}
                  className={"sketch-color" + (toolColor === c.css ? " on" : "")}
                  style={{ background: c.css }}
                  onClick={() => setColor({ ...color, [tool]: c.css })}
                />
              ))}
            </div>
          )}
          <button
            type="button"
            className="block-add image-undo"
            title="⌘Z"
            disabled={!marks.length || busy}
            onClick={undo}
          >
            {t("Annulla ultimo")}
          </button>
        </div>
        <div className="image-stage">
          <canvas
            ref={canvas}
            role="img"
            aria-label={t("Immagine da modificare")}
            onPointerDown={down}
            onPointerMove={move}
            onPointerUp={up}
            onPointerCancel={cancelDrag}
          />
        </div>
        {error && <p className="warn small">{error}</p>}
        <div className="project-buttons">
          <span className="muted small image-note">
            {t("Salvando, l'immagine originale viene sostituita: ciò che tagli o copri non si recupera.")}
          </span>
          <button type="button" className="btn ghost" onClick={leave} disabled={busy}>
            {leaving ? t("Scarta le modifiche") : t("Annulla")}
          </button>
          <button type="button" className="btn" onClick={save} disabled={!image || !marks.length || busy}>
            {t("Salva")}
          </button>
        </div>
      </div>
    </div>
  );
}
