import type { Editor } from "@tiptap/react";
import { marked } from "marked";
import DOMPurify from "dompurify";
import { totals } from "./editor/plugins/matrix";
import { dayInText, mmss } from "./format";
import { t } from "./i18n";

/**
 * La copia negli appunti. `rich` ci mette due versioni insieme, e sceglie il programma in cui si
 * incolla: Teams, Word e la posta prendono l'HTML, con titoli, elenchi e tabelle; un campo di solo
 * testo prende il Markdown. `markdown` lascia solo il Markdown, per quando il programma sceglie
 * male. Nell'HTML i blocchi di Granello (riquadri, sondaggi, lavagne…) diventano elenchi e tabelle
 * normali: un altro programma non li conosce.
 */
export type CopyFormat = "rich" | "markdown";

interface Source {
  md: string;
  /** Il titolo della nota, messo in testa. */
  title?: string;
  /** L'editor che sa leggere i blocchi di Granello; senza, il testo è Markdown normale. */
  editor?: Editor | null;
}

export async function copyText(source: Source, format: CopyFormat): Promise<void> {
  const { md, title } = source;
  const text = title === undefined ? md : `# ${title}\n\n${md}`;
  if (format === "markdown") return navigator.clipboard.writeText(text);
  // niente await prima di `write`: WebKit accetta la copia solo dentro il clic
  await navigator.clipboard.write([
    new ClipboardItem({
      "text/html": new Blob([toHtml(source)], { type: "text/html" }),
      "text/plain": new Blob([text], { type: "text/plain" }),
    }),
  ]);
}

/** Il testo in HTML per gli altri programmi. */
export function toHtml({ md, title, editor }: Source): string {
  const root = convert(md, editor);
  if (title !== undefined) root.prepend(make(root.ownerDocument, "h1", title));
  style(root);
  // solo adesso: prima DOMPurify toglierebbe i dati dei blocchi che contengono «-->» (i diagrammi)
  return DOMPurify.sanitize(root.outerHTML);
}

function make(doc: Document, tag: string, ...children: (Node | string)[]): HTMLElement {
  const el = doc.createElement(tag);
  el.append(...children);
  return el;
}

function convert(md: string, editor?: Editor | null): HTMLElement {
  const parser = (editor?.storage.markdown as { parser: { parse(md: string): string } } | undefined)?.parser;
  const raw = parser
    ? parser.parse(md)
    : (marked.parse(md, { async: false, gfm: true, breaks: true }) as string);
  // un documento a parte: le immagini non si caricano e gli script non partono
  const doc = new DOMParser().parseFromString(raw, "text/html");
  const root = make(doc, "div", ...doc.body.childNodes);

  // prima delle caselle: conta quelle della sezione
  for (const el of root.querySelectorAll<HTMLElement>('[data-block="progress"]')) {
    const { done, total } = sectionTasks(root, el);
    const pct = total ? Math.round((done / total) * 100) : 0;
    if (total) el.replaceWith(make(doc, "p", t("{done} di {total} · {pct}%", { done, total, pct })));
    else el.remove();
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-block]")) {
    el.replaceWith(...block(doc, el.dataset.block ?? "", el.dataset.json ?? "{}", editor));
  }
  tasks(root);
  inline(root);
  containers(root);

  // «<li><p>testo</p>»: Word lascerebbe una riga vuota tra una voce e l'altra
  for (const p of root.querySelectorAll("li > p:first-child")) p.replaceWith(...p.childNodes);
  return root;
}

const isTask = (li: Element) => li.matches('[data-type="taskItem"]') || !!li.querySelector(CHECKBOX);
const CHECKBOX = ":scope > input[type=checkbox], :scope > p:first-child > input[type=checkbox]";
const isDone = (li: Element) =>
  li.getAttribute("data-checked") === "true" || !!li.querySelector(CHECKBOX)?.hasAttribute("checked");

/** Le caselle diventano ☐ e ☑: quelle vere non si incollano. */
function tasks(root: HTMLElement) {
  for (const li of root.querySelectorAll("li")) {
    if (!isTask(li)) continue;
    const mark = isDone(li) ? "☑ " : "☐ ";
    li.querySelector(CHECKBOX)?.remove();
    const first = li.firstElementChild;
    // il testo sta nel primo paragrafo, o direttamente nella voce
    const own = [...li.childNodes].find((n) => n.nodeType === Node.ELEMENT_NODE || n.textContent?.trim());
    const into = own === first && first?.tagName === "P" ? first : li;
    const text = into.firstChild;
    if (text?.nodeType === Node.TEXT_NODE) text.textContent = text.textContent?.trimStart() ?? "";
    into.prepend(mark);
    // le liste dentro un blocco AI ripassano di qui con il resto della nota
    li.removeAttribute("data-type");
  }
}

/** Il livello di un titolo; 0 se non lo è. */
const level = (el: Element) => (/^H[1-6]$/.test(el.tagName) ? Number(el.tagName[1]) : 0);

/** Le azioni tra il titolo che precede il blocco e il prossimo dello stesso livello o superiore. */
function sectionTasks(root: HTMLElement, at: HTMLElement): { done: number; total: number } {
  const all = [...root.children];
  const here = all.findIndex((el) => el.contains(at));
  let from = here;
  while (from >= 0 && !level(all[from])) from--;
  const own = from >= 0 ? level(all[from]) : 0;
  const next = own ? all.findIndex((el, i) => i > here && level(el) > 0 && level(el) <= own) : -1;
  const items = all
    .slice(Math.max(from, 0), next < 0 ? undefined : next)
    .flatMap((el) => [...el.querySelectorAll("li")])
    .filter(isTask);
  return { done: items.filter(isDone).length, total: items.length };
}

function inline(root: HTMLElement) {
  const doc = root.ownerDocument;
  for (const el of root.querySelectorAll<HTMLElement>("time[data-date]")) {
    const iso = el.getAttribute("datetime") ?? "";
    const ts = new Date(`${iso}T12:00:00`).getTime();
    // il giorno per intero: «domani», letto la settimana dopo, sarebbe sbagliato
    el.replaceWith(Number.isNaN(ts) ? iso : dayInText(ts));
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-note-link]")) {
    el.replaceWith(el.dataset.label || el.dataset.noteLink || "");
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-rating]")) {
    const n = Number(el.dataset.rating);
    el.replaceWith("★".repeat(n) + "☆".repeat(Math.max(0, 5 - n)));
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-math]")) {
    el.replaceWith(make(doc, "code", el.dataset.math ?? ""));
  }
  for (const img of root.querySelectorAll("img")) {
    const alt = img.getAttribute("alt")?.trim();
    const label = make(doc, "em", `[${t("Immagine")}${alt ? `: ${alt}` : ""}]`);
    img.replaceWith(img.closest("p, li, td, th, h1, h2, h3, h4, h5, h6") ? label : make(doc, "p", label));
  }
  // un allegato sta nella cartella di Granello: fuori resta solo il suo nome
  for (const a of root.querySelectorAll("a")) {
    if (!/^(https?|mailto|tel):/i.test(a.getAttribute("href") ?? "")) a.replaceWith(...a.childNodes);
  }
}

/** Riquadri, sezioni richiudibili, colonne, formule e anteprime di link. */
function containers(root: HTMLElement) {
  const doc = root.ownerDocument;
  for (const el of root.querySelectorAll<HTMLElement>("[data-callout]")) {
    const kind = el.dataset.callout;
    const name = kind === "warning" ? t("Attenzione") : kind === "decision" ? t("Decisione") : t("Nota");
    el.prepend(make(doc, "p", make(doc, "strong", name)));
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-toggle-summary]")) {
    el.replaceWith(make(doc, "p", make(doc, "strong", ...el.childNodes)));
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-toggle], [data-columns], [data-column]")) {
    el.replaceWith(...el.childNodes);
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-math-block]")) {
    el.replaceWith(make(doc, "pre", el.dataset.mathBlock ?? ""));
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-link-card], [data-embed]")) {
    const url = el.dataset.url ?? "";
    const label = el.dataset.title || url;
    if (!/^https?:/i.test(url)) {
      el.replaceWith(make(doc, "p", label));
      continue;
    }
    const a = make(doc, "a", label);
    a.setAttribute("href", url);
    el.replaceWith(make(doc, "p", a));
  }
  for (const el of root.querySelectorAll("[data-toc]")) el.remove();
}

const num = (n: number) => String(Math.round(n * 100) / 100);

/** Un blocco fatto di dati, scritto con elementi che ogni programma conosce. */
function block(doc: Document, tag: string, json: string, editor?: Editor | null): Node[] {
  let data;
  try {
    data = JSON.parse(json);
  } catch {
    return [];
  }
  const p = (...c: (Node | string)[]) => make(doc, "p", ...c);
  const strong = (s: string) => make(doc, "strong", s);
  const list = (items: string[]) => make(doc, "ul", ...items.map((s) => make(doc, "li", s)));
  const table = (head: string[], rows: string[][]) => {
    const row = (cell: string, values: string[]) => make(doc, "tr", ...values.map((v) => make(doc, cell, v)));
    return make(
      doc,
      "table",
      make(doc, "thead", row("th", head)),
      make(doc, "tbody", ...rows.map((r) => row("td", r))),
    );
  };

  switch (tag) {
    case "poll":
      return [
        p(strong(data.question)),
        list(
          data.options.map(
            (o: { text: string; votes: number }) => `${o.text} (${t("{n} voti", { n: o.votes })})`,
          ),
        ),
      ];
    case "kanban":
      return data.columns.flatMap((c: { title: string; cards: string[] }) => [
        p(strong(c.title)),
        ...(c.cards.length ? [list(c.cards)] : []),
      ]);
    case "timeline":
      return [
        list(
          data.items.map((i: { date: string; text: string }) => {
            const ts = /^\d{4}-\d{2}-\d{2}$/.test(i.date) ? new Date(`${i.date}T12:00:00`).getTime() : NaN;
            const day = Number.isNaN(ts) ? i.date : dayInText(ts);
            return day ? `${day}: ${i.text}` : i.text;
          }),
        ),
      ];
    case "pros-cons":
      return [
        ...(data.pros.length ? [p(strong(t("Pro"))), list(data.pros)] : []),
        ...(data.cons.length ? [p(strong(t("Contro"))), list(data.cons)] : []),
        ...(data.verdict ? [p(strong(`${t("Verdetto")}:`), ` ${data.verdict}`)] : []),
      ];
    case "matrix":
      return [
        table(
          [t("Criterio"), t("Peso"), ...data.options],
          [
            ...data.criteria.map((c: { name: string; weight: number; scores: number[] }) => [
              c.name,
              num(c.weight),
              ...data.options.map((_: string, i: number) => num(c.scores[i] ?? 0)),
            ]),
            [t("Totale"), "", ...totals(data).map(num)],
          ],
        ),
      ];
    case "quote":
      return [
        make(doc, "blockquote", p(data.text), p([data.who, mmss(data.ms)].filter(Boolean).join(" · "))),
      ];
    case "moment":
      return [p(strong(mmss(data.ms)), data.text ? ` ${data.text}` : "")];
    case "timer":
      return [p(mmss(data.seconds * 1000))];
    case "ai":
      return [
        ...(data.request ? [p(strong(data.request))] : []),
        ...(data.result ? convert(data.result, editor).childNodes : []),
      ];
    case "mermaid":
      return [make(doc, "pre", data.code)];
    case "sketch":
      return [p(make(doc, "em", `[${t("Lavagna")}]`))];
    // un grafico disegna la tabella che ha sopra: i numeri ci sono già
    default:
      return [];
  }
}

const HIGHLIGHT: Record<string, string> = { green: "#c9ecc4", blue: "#c5e2fb", pink: "#fbd0e2" };

/** Lo stile sta sugli elementi: gli altri programmi non leggono un foglio di stile. */
function style(root: HTMLElement) {
  const set = (selector: string, css: string) => {
    for (const el of root.querySelectorAll(selector)) el.setAttribute("style", css);
  };
  // senza un carattere indicato Word userebbe il Times
  root.setAttribute("style", "font-family: Aptos, Calibri, Arial, sans-serif; font-size: 11pt");
  set("table", "border-collapse: collapse");
  for (const cell of root.querySelectorAll<HTMLElement>("th, td")) {
    cell.style.border = "1px solid #bfbfbf";
    cell.style.padding = "4px 8px";
    if (cell.tagName === "TH") cell.style.fontWeight = "bold";
  }
  set("pre, code", "font-family: Consolas, Menlo, monospace");
  for (const mark of root.querySelectorAll<HTMLElement>("mark")) {
    const span = make(root.ownerDocument, "span", ...mark.childNodes);
    span.style.backgroundColor = HIGHLIGHT[mark.dataset.color ?? ""] ?? "#fff2a8";
    mark.replaceWith(span);
  }
  // gli attributi dell'editor fuori non servono a nessuno
  for (const el of root.querySelectorAll("*")) {
    for (const name of el.getAttributeNames()) {
      if (name === "class" || name.startsWith("data-")) el.removeAttribute(name);
    }
  }
}
