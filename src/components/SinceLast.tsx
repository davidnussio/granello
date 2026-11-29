import { useEffect, useState } from "react";
import { api } from "../api";
import { dayLabel } from "../format";
import { t } from "../i18n";
import { projectBranch } from "../tree";
import type { Group, LibraryItem, MeetingSummary } from "../types";

interface Props {
  meetingId: string;
  /** Quando è stata la riunione di questa nota: conta solo quello che viene prima. */
  when: number;
  /** I gruppi della nota. */
  groups: Group[];
  onOpenMeeting: (id: string) => void;
}

/** Il testo di un elemento senza la sintassi Markdown: menzioni, date, evidenziatore. */
const plain = (text: string) =>
  text
    .replace(/@\[([^\]]+)\]/g, "@$1")
    .replace(/\[\[([^\]|]+)(\|[^\]]*)?\]\]/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|==|`|\*/g, "");

interface Found {
  /** La nota precedente con uno dei gruppi, e il gruppo in comune. */
  last: MeetingSummary | null;
  group: Group | null;
  /** Decisioni e azioni aperte di quella nota. */
  items: LibraryItem[];
  /** Azioni aperte assegnate a un gruppo della nota (`@[Team Mobile]`) in altre note precedenti. */
  assigned: LibraryItem[];
  titles: Map<string, string>;
}

/**
 * «Dall'ultima volta»: in una nota con un gruppo, cosa si era deciso e cosa era rimasto aperto
 * nell'ultima riunione dello stesso gruppo, e le azioni ancora aperte assegnate al gruppo.
 * Chiusa all'inizio: una riga sola, che si apre con un clic.
 */
export default function SinceLast({ meetingId, when, groups, onOpenMeeting }: Props) {
  const [found, setFound] = useState<Found | null>(null);
  const [open, setOpen] = useState(false);
  const ids = groups.map((g) => g.id).join(",");

  useEffect(() => {
    if (!groups.length) {
      setFound(null);
      return;
    }
    let live = true;
    Promise.all([api.listMeetings(), api.listItems(), api.listGroups()])
      .then(([meetings, items, everyGroup]) => {
        if (!live) return;
        const before = meetings.filter((m) => m.id !== meetingId && m.createdAt < when);
        // il gruppo della nota e quelli dentro: una riunione di «Leit» è anche una riunione di «AETD»
        const branchOf = new Map(groups.map((g) => [g.id, projectBranch(g.id, everyGroup)]));
        const inBranch = (id: string) => [...branchOf.values()].some((b) => b.has(id));
        const last =
          before.filter((m) => m.groupIds.some(inBranch)).toSorted((a, b) => b.createdAt - a.createdAt)[0] ??
          null;
        const group = last
          ? (groups.find((g) => last.groupIds.some((id) => branchOf.get(g.id)?.has(id))) ?? null)
          : null;
        const mine = last
          ? items.filter(
              (i) => i.meetingId === last.id && (i.kind === "decision" || (i.kind === "action" && !i.done)),
            )
          : [];
        const earlier = new Set(before.map((m) => m.id));
        const tags = everyGroup.filter((g) => inBranch(g.id)).map((g) => `@[${g.name}]`);
        const assigned = items.filter(
          (i) =>
            i.kind === "action" &&
            !i.done &&
            earlier.has(i.meetingId) &&
            i.meetingId !== last?.id &&
            tags.some((tag) => i.text.includes(tag)),
        );
        setFound({
          last,
          group,
          items: mine,
          assigned,
          titles: new Map(meetings.map((m) => [m.id, m.title])),
        });
      })
      .catch(() => {});
    return () => {
      live = false;
    };
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- i gruppi contano per id
  }, [meetingId, when, ids]);

  if (!found || (!found.last && !found.assigned.length)) return null;
  const { last, group, items, assigned } = found;
  const decisions = items.filter((i) => i.kind === "decision").length;
  const actions = items.filter((i) => i.kind === "action").length + assigned.length;
  const summary = [
    actions === 1 ? t("1 azione aperta") : actions > 1 ? t("{n} azioni aperte", { n: actions }) : "",
    decisions === 1 ? t("1 decisione") : decisions > 1 ? t("{n} decisioni", { n: decisions }) : "",
  ]
    .filter(Boolean)
    .join(" · ");

  const row = (i: LibraryItem, k: number) => (
    <li key={k} className={"since-item " + i.kind}>
      <span className="since-mark" aria-hidden="true">
        {i.kind === "decision" ? "✓" : "☐"}
      </span>
      <button className="since-text" onClick={() => onOpenMeeting(i.meetingId)} title={t("Apri la nota")}>
        {plain(i.text)}
      </button>
      {i.meetingId !== last?.id && (
        <span className="muted small since-from">{found.titles.get(i.meetingId)}</span>
      )}
    </li>
  );

  return (
    <section className={"since-last" + (open ? " open" : "")} aria-label={t("Dall'ultima volta")}>
      <button className="since-head" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <span className="since-icon" aria-hidden="true">
          ↺
        </span>
        <span className="since-title">
          {group && last
            ? t("Dall'ultima volta con «{name}»", { name: group.name })
            : t("Azioni aperte del gruppo")}
        </span>
        {last && (
          <span className="muted small ellipsis">
            {last.title} · {dayLabel(last.createdAt)}
          </span>
        )}
        <span className="since-summary small">{summary || t("niente di aperto")}</span>
        <span className="since-chev" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>
      </button>
      {open && (
        <div className="since-body">
          {items.length > 0 && <ul>{items.map(row)}</ul>}
          {assigned.length > 0 && (
            <>
              <div className="since-sub muted small">{t("Assegnate al gruppo in altre note")}</div>
              <ul>{assigned.map(row)}</ul>
            </>
          )}
          {!items.length && !assigned.length && (
            <p className="muted small">{t("L'ultima volta non era rimasto niente di aperto.")}</p>
          )}
          {last && (
            <button className="people-link since-open" onClick={() => onOpenMeeting(last.id)}>
              {t("Apri «{title}» →", { title: last.title })}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
