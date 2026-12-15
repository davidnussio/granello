import { useState } from "react";
import { dayLabel, plainItem } from "../format";
import { t } from "../i18n";
import type { LibraryItem, MeetingSummary } from "../types";

interface Props {
  items: LibraryItem[];
  /** Quante se ne vedono prima di «Altre N». */
  shown: number;
  onTick: (item: LibraryItem, done: boolean) => void;
  /** Cosa fa «Altre N»; senza, apre le altre sul posto. */
  onMore?: () => void;
  /** Da quale nota viene ogni azione: con questo, una riga sotto il testo la apre. */
  from?: ReadonlyMap<string, MeetingSummary>;
  onOpenMeeting?: (id: string) => void;
}

/** Azioni da spuntare: le prime, e le altre con un clic. */
export default function ActionList({ items, shown, onTick, onMore, from, onOpenMeeting }: Props) {
  const [all, setAll] = useState(false);
  const more = items.length - shown;
  return (
    <>
      <ul className="now-actions-list">
        {(all ? items : items.slice(0, shown)).map((i) => {
          const note = from?.get(i.id);
          return (
            <li key={i.id} className={i.done ? "done" : ""}>
              <label>
                <input type="checkbox" checked={i.done} onChange={(e) => onTick(i, e.target.checked)} />
                <span title={plainItem(i.text)}>{plainItem(i.text)}</span>
              </label>
              {note && (
                <button
                  className="now-link now-from ellipsis"
                  title={t("Apri la nota")}
                  onClick={() => onOpenMeeting?.(note.id)}
                >
                  {note.title || t("Senza titolo")} · {dayLabel(note.createdAt)}
                </button>
              )}
            </li>
          );
        })}
      </ul>
      {more > 0 && (
        <button
          className="now-link now-more"
          aria-expanded={onMore ? undefined : all}
          onClick={onMore ?? (() => setAll((a) => !a))}
        >
          {all
            ? t("▾ Mostra meno")
            : more === 1
              ? t("Un'altra azione aperta")
              : t("Altre {n} azioni aperte", { n: more })}
        </button>
      )}
    </>
  );
}
