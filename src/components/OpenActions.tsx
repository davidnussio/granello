import type { RecentActions } from "../actions";
import { dayLabel } from "../format";
import { t } from "../i18n";
import type { LibraryItem } from "../types";
import ActionList from "./ActionList";

interface Props {
  found: RecentActions;
  onTick: (item: LibraryItem, done: boolean) => void;
  onOpenMeeting: (id: string) => void;
}

const MINE = 5;
const PER_NOTE = 3;

/** La colonna destra della home: le azioni a tuo nome, poi quelle delle ultime note. */
export default function OpenActions({ found, onTick, onOpenMeeting }: Props) {
  const { mine, notes } = found;
  const from = new Map(mine.map(({ item, meeting }) => [item.id, meeting]));
  return (
    <aside className="home-actions" aria-label={t("Azioni aperte")}>
      <h3>{t("Azioni aperte")}</h3>
      {mine.length > 0 && (
        <section>
          <h4>{t("Per te")}</h4>
          <ActionList
            items={mine.map((m) => m.item)}
            shown={MINE}
            onTick={onTick}
            from={from}
            onOpenMeeting={onOpenMeeting}
          />
        </section>
      )}
      {notes.map(({ meeting, items }) => (
        <section key={meeting.id}>
          <h4>
            <button
              className="now-link ellipsis"
              title={t("Apri la nota")}
              onClick={() => onOpenMeeting(meeting.id)}
            >
              {meeting.title || t("Senza titolo")}
            </button>
            <span className="muted">{dayLabel(meeting.createdAt)}</span>
          </h4>
          <ActionList items={items} shown={PER_NOTE} onTick={onTick} />
        </section>
      ))}
    </aside>
  );
}
