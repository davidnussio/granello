import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText } from "../api";
import { useDismissed } from "../dismissed";
import { parseList } from "../pasteList";
import {
  MAX_GROUP_MEMBERS,
  type Duplicate,
  type Group,
  type ImportedPerson,
  type Person,
  type LibraryItem,
  type MeetingSummary,
  type SuggestedGroup,
} from "../types";
import { dayLabel, sameDay, shortWhen } from "../format";
import { t } from "../i18n";
import {
  PATH_SEPARATOR,
  groupLabel,
  groupOptions,
  innermostGroups,
  projectBranch,
  projectPath,
  projectTitle,
  projectTree,
} from "../tree";
import GroupDialog, { kindHint } from "./GroupDialog";
import { MergeRow, VcardImport } from "./PeopleParts";
import PersonDialog from "./PersonDialog";
import { ProjectDot } from "./ProjectDialog";

interface Props {
  groups: Group[];
  onGroupsChanged: (groups: Group[]) => void;
  /** Il gruppo da mostrare all'apertura (dal chip di una nota). */
  initialGroup?: string;
  toast: (text: string, action?: { label: string; run: () => void }) => void;
  /** Apre la Libreria sulle note di una persona. */
  onOpenPerson: (name: string) => void;
  /** Apre una nota. */
  onOpenMeeting: (id: string) => void;
  /** Apre la Libreria sulle note di un gruppo, o sui loro elementi (`items`). */
  onOpenGroup: (id: string, items?: boolean) => void;
  /** Apre Impostazioni → Persone (la rubrica del Mac). */
  onOpenSettings: () => void;
}

/** La colonna per cui si ordina, e in che verso. */
type SortKey = "name" | "email" | "role" | "meetings" | "recent";
/**
 * Cosa mostra l'elenco: tutti, chi non è in nessun gruppo, chi non è in nessuna nota, le coppie
 * che sembrano la stessa persona, o i membri di un gruppo (id).
 */
type Scope = "all" | "none" | "unused" | "dupes" | "suggested" | string;
/** Le viste che non sono un gruppo. */
const SPECIAL: readonly string[] = ["all", "none", "unused", "dupes", "suggested"];

/** Dove le versioni di prima tenevano le coppie e i gruppi proposti scartati. */
const IGNORED_KEY = "granello.duplicates.ignored";
const DISMISSED_KEY = "granello.groups.dismissed";

/** Un gruppo proposto si riconosce dai suoi membri. */
const membersKey = (members: string[]) =>
  members
    .map((m) => m.toLowerCase())
    .toSorted()
    .join("\u0000");

/** Una coppia si riconosce dai nomi, che restano gli stessi su ogni Mac. */
const pairKey = (a: string, b: string) => [a.toLowerCase(), b.toLowerCase()].toSorted().join("\u0000");
/** La riga in modifica: i valori dei campi e quello che ha il cursore. */
interface Editing {
  id: number;
  name: string;
  email: string;
  role: string;
  field: "name" | "email" | "role";
}

/** Voci del menu delle persone scelte che non sono un gruppo. */
const NEW_GROUP = "+new";
const REMOVE_FROM = "-out";
/** I chip dei gruppi in una riga, prima di «+N»: la riga resta alta uguale alle altre. */
const CHIPS = 2;

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
const peopleCount = (n: number) => (n === 1 ? t("1 persona") : t("{n} persone", { n }));
/** «Oggi», «Ieri», «Lun», «11 nov»: una riga sola anche nella colonna stretta. */
const lastLabel = (ts: number) => {
  if (sameDay(ts, Date.now())) return dayLabel(ts);
  const s = shortWhen(ts);
  return s.charAt(0).toUpperCase() + s.slice(1);
};

/** Il messaggio dopo aver aggiunto `n` persone al gruppo `name`. */
const added = (n: number, name: string) =>
  n === 0
    ? t("Sono già tutte in «{name}»", { name })
    : n === 1
      ? t("1 persona aggiunta a «{name}»", { name })
      : t("{n} persone aggiunte a «{name}»", { n, name });

/** Dove si ricordano i gruppi chiusi nell'albero. */
const CLOSED_KEY = "granello.people.closed";
/** Da quanti gruppi in su compare la ricerca tra i gruppi. */
const GROUP_SEARCH_FROM = 12;

/**
 * Il nome di un gruppo con quelli sopra (`EOC › AETD › Leit`), senza quelli in `skip`: se non c'è
 * posto si stringono quelli sopra, il nome del gruppo resta.
 */
function GroupPath({ group, above }: { group: Group; above: string }) {
  return (
    <span className="group-path">
      {above && <span className="group-path-above">{above + PATH_SEPARATOR.trimEnd()}</span>}
      <span className="group-path-name">{group.name}</span>
    </span>
  );
}

/**
 * La finestra per aggiungere tante persone insieme: si incollano i destinatari di un'email, una
 * colonna di un foglio di calcolo o un nome per riga, e si vede subito chi Granello ha riconosciuto.
 */
function AddPeopleDialog({
  target,
  busy,
  known,
  onClose,
  onAdd,
}: {
  /** La persona in rubrica che corrisponde (per email, nome o altro nome), se c'è. */
  known: (p: ImportedPerson) => Person | undefined;
  /** Il gruppo aperto, in cui entrano anche; `null` per la sola rubrica. */
  target: string | null;
  busy: boolean;
  onClose: () => void;
  onAdd: (list: ImportedPerson[]) => void;
}) {
  const [text, setText] = useState("");
  const area = useRef<HTMLTextAreaElement>(null);
  useEffect(() => area.current?.focus(), []);
  const list = parseList(text);
  const title = target ? t("Aggiungi persone a «{name}»", { name: target }) : t("Aggiungi persone");
  return (
    <div
      className="modal-bg"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Escape") onClose();
      }}
    >
      <form
        className="modal project-dialog add-people"
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onSubmit={(e) => {
          e.preventDefault();
          if (list.length && !busy) onAdd(list);
        }}
      >
        <h3>{title}</h3>
        <label className="field">
          <span>{t("Nomi ed email")}</span>
          <textarea
            ref={area}
            rows={9}
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder={t("Rossi Mario <mario.rossi@example.ch>; Bianchi Paolo <paolo.bianchi@example.ch>")}
          />
          {list.length === 0 ? (
            <small className="muted">
              {t(
                "Incolla i destinatari di un'email (anche tutti su una riga, come li copia Outlook), una colonna di un foglio di calcolo o un nome per riga. Chi è già in rubrica si riconosce dall'email o dal nome.",
              )}
            </small>
          ) : (
            <ul className="add-people-list" aria-label={t("Persone riconosciute")}>
              {list.map((p, i) => {
                const match = known(p);
                return (
                  <li key={i}>
                    <span className="ellipsis">{match?.name ?? p.name}</span>
                    {p.email && <span className="muted small ellipsis">{p.email}</span>}
                    <span className={"add-people-tag" + (match ? "" : " fresh")}>
                      {match ? t("in rubrica") : t("nuova")}
                    </span>
                  </li>
                );
              })}
            </ul>
          )}
        </label>
        <div className="project-buttons">
          <button type="button" className="btn ghost" onClick={onClose}>
            {t("Annulla")}
          </button>
          <button className="btn" disabled={!list.length || busy}>
            {list.length ? t("Aggiungi {n}", { n: list.length }) : t("Aggiungi")}
          </button>
        </div>
      </form>
    </div>
  );
}

/**
 * La pagina Persone: a sinistra i gruppi (team, reparti, clienti, tutta l'azienda) in albero, a
 * destra le persone del gruppo scelto. Pensata per rubriche grandi: righe tutte alte uguali,
 * nome ed email si correggono in riga (Invio salva e passa alla riga sotto), più persone si
 * scelgono con clic, Maiusc + clic, ⌘A o la tastiera e si mettono in un gruppo, si spostano,
 * si uniscono o si tolgono insieme; un elenco incollato nel campo di ricerca entra tutto.
 */
export default function PeopleView({
  groups,
  onGroupsChanged,
  initialGroup,
  toast,
  onOpenPerson,
  onOpenMeeting,
  onOpenGroup,
  onOpenSettings,
}: Props) {
  const [people, setPeople] = useState<Person[] | null>(null);
  const [scope, setScope] = useState<Scope>(initialGroup ?? "all");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: "name", desc: false });
  /** Le persone scelte, per metterle in un gruppo, spostarle, unirle o toglierle. */
  const [picked, setPicked] = useState<ReadonlySet<number>>(new Set());
  /** L'ultima riga scelta: da lì Maiusc + clic sceglie fino alla nuova. */
  const [anchor, setAnchor] = useState<number | null>(null);
  /** La riga dove sono le frecce. */
  const [cursor, setCursor] = useState<number | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  /** La riga che sta scegliendo con chi unirsi, e la scelta. */
  const [merging, setMerging] = useState<{ id: number; into: number | null } | null>(null);
  const [error, setError] = useState<{ id: number; text: string } | null>(null);
  /** Cosa aspetta il secondo clic di conferma: una riga, le persone scelte o il gruppo. */
  const [confirming, setConfirming] = useState<number | "picked" | "group" | null>(null);
  const [importing, setImporting] = useState<ImportedPerson[] | null>(null);
  /** Un elenco incollato, in attesa di conferma. */
  const [pasted, setPasted] = useState<ImportedPerson[] | null>(null);
  /** I gruppi chiusi nell'albero (ricordati su questo Mac) e la ricerca tra i gruppi. */
  const [closed, setClosed] = useState<ReadonlySet<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(CLOSED_KEY) ?? "[]") as string[]);
    } catch {
      return new Set();
    }
  });
  const [groupQuery, setGroupQuery] = useState("");
  const toggleFold = (id: string) =>
    setClosed((now) => {
      const next = new Set(now);
      if (!next.delete(id)) next.add(id);
      try {
        localStorage.setItem(CLOSED_KEY, JSON.stringify([...next]));
      } catch {
        // senza memoria del browser l'albero si riapre alla prossima volta
      }
      return next;
    });
  /** La finestra per incollare tante persone insieme. */
  const [adding, setAdding] = useState(false);
  const [dialog, setDialog] = useState<
    | { mode: "new"; parentId?: string; members?: string[]; name?: string; meetingIds?: string[] }
    | { mode: "edit"; group: Group }
    | null
  >(null);
  const [busy, setBusy] = useState(false);
  /** La persona aperta nella finestra con tutti i suoi dati (ruolo, altri nomi). */
  const [details, setDetails] = useState<Person | null>(null);
  const [dupes, setDupes] = useState<Duplicate[]>([]);
  const [ignored, ignore] = useDismissed("dupe", IGNORED_KEY);
  const [suggestions, setSuggestions] = useState<SuggestedGroup[]>([]);
  /** Le azioni ancora aperte nelle note di ogni gruppo (id → quante). */
  /** Le note e i loro elementi: per il ritmo dei gruppi e la scheda di una persona. */
  const [notes, setNotes] = useState<MeetingSummary[]>([]);
  const [items, setItems] = useState<LibraryItem[]>([]);
  /** Le azioni aperte delle note di ogni gruppo (per nota e testo). */
  const [openActions, setOpenActions] = useState<ReadonlyMap<string, ReadonlySet<string>>>(new Map());
  const [dismissed, dismissKeys] = useDismissed("group", DISMISSED_KEY);
  const table = useRef<HTMLDivElement>(null);
  /** La riga in modifica com'è adesso: chi salva uscendo dalla riga non deve leggerne una vecchia. */
  const editRef = useRef(editing);
  editRef.current = editing;

  const load = () =>
    Promise.all([api.listPeople(), api.possibleDuplicates()])
      .then(([list, pairs]) => {
        setPeople(list);
        setDupes(pairs);
      })
      .catch((e) => toast(errorText(e)));

  /** La rubrica è cambiata (nomi, unioni): le coppie da controllare si ricalcolano. */
  const refreshDupes = () =>
    api
      .possibleDuplicates()
      .then(setDupes)
      .catch(() => {});

  useEffect(() => {
    void load();
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- si carica una volta, all'apertura
  }, []);

  useEffect(() => {
    Promise.all([api.listMeetings(), api.listItems()])
      .then(([meetings, found]) => {
        setNotes(meetings);
        setItems(found);
        const open = new Map<string, Set<string>>();
        const byMeeting = new Map(meetings.map((m) => [m.id, m.groupIds]));
        for (const i of found) {
          if (i.kind !== "action" || i.done) continue;
          for (const g of byMeeting.get(i.meetingId) ?? []) {
            const set = open.get(g) ?? new Set<string>();
            set.add(`${i.meetingId}\u0000${i.text}`);
            open.set(g, set);
          }
        }
        setOpenActions(open);
      })
      .catch(() => {});
  }, []);

  // i gruppi proposti cambiano quando cambiano i gruppi (uno creato non si propone più)
  useEffect(() => {
    api
      .suggestedGroups()
      .then(setSuggestions)
      .catch(() => {});
  }, [groups]);

  const group = groups.find((g) => g.id === scope) ?? null;
  // un gruppo tolto (da qui o dal sync) non resta scelto
  useEffect(() => {
    if (!SPECIAL.includes(scope) && !group) setScope("all");
  }, [scope, group]);
  useEffect(() => {
    setPicked(new Set());
    setConfirming(null);
    setQuery("");
    setPasted(null);
    setEditing(null);
  }, [scope]);

  /** I gruppi di ogni persona, per nome. */
  const groupsOf = useMemo(() => {
    const map = new Map<string, Group[]>();
    for (const g of groups) {
      for (const m of g.members) {
        const key = m.toLowerCase();
        map.set(key, [...(map.get(key) ?? []), g]);
      }
    }
    return map;
  }, [groups]);

  /** Quante persone ha un gruppo contando anche quelli che contiene: «Clienti» non è vuoto. */
  const branchSize = useMemo(() => new Map(groups.map((g) => [g.id, g.allMembers.length])), [groups]);

  /** Le azioni aperte del gruppo aperto, anche quelle delle note dei gruppi dentro. */
  const openHere = useMemo(() => {
    if (!group) return 0;
    const seen = new Set<string>();
    for (const id of projectBranch(group.id, groups)) for (const a of openActions.get(id) ?? []) seen.add(a);
    return seen.size;
  }, [group, groups, openActions]);

  /**
   * Il ritmo del gruppo aperto (con i gruppi dentro): quando si è visto l'ultima volta, ogni quanto
   * di solito, e se è passato molto più del solito.
   */
  const cadence = useMemo(() => {
    if (!group) return null;
    const branch = projectBranch(group.id, groups);
    const dates = notes
      .filter((m) => m.groupIds.some((id) => branch.has(id)))
      .map((m) => m.createdAt)
      .toSorted((a, b) => b - a);
    if (!dates.length) return null;
    const DAY = 86_400_000;
    const gaps = dates
      .slice(0, 8)
      .slice(1)
      .map((d, i) => (dates[i] - d) / DAY)
      .toSorted((a, b) => a - b);
    const usual = gaps.length >= 2 ? Math.max(1, Math.round(gaps[Math.floor(gaps.length / 2)])) : null;
    const since = Math.floor((Date.now() - dates[0]) / DAY);
    return { last: dates[0], usual, late: usual !== null && since > Math.max(7, usual * 2) ? since : null };
  }, [group, groups, notes]);

  /** Il gruppo aperto e quelli che lo contengono (Leit dentro AETD dentro EOC). */
  const around = useMemo(() => new Set(projectPath(group?.id, groups).map((g) => g.id)), [group?.id, groups]);

  /**
   * Calcolati una volta per ogni cambio di gruppi, non per ogni riga a ogni tasto: il nome
   * completo di ogni gruppo, i gruppi sopra da mostrare nelle pastiglie (senza quelli che il
   * gruppo aperto già dice) e le pastiglie di ogni persona.
   */
  const titles = useMemo(() => new Map(groups.map((g) => [g.id, projectTitle(g.id, groups)])), [groups]);
  const above = useMemo(
    () => new Map(groups.map((g) => [g.id, groupLabel(g.parentId ?? "", groups, around)])),
    [groups, around],
  );
  const chipsOf = useMemo(() => {
    const out = new Map<string, Group[]>();
    for (const [name, direct] of groupsOf)
      out.set(
        name,
        innermostGroups(direct, groups).filter((g) => !around.has(g.id)),
      );
    return out;
  }, [groupsOf, groups, around]);

  /** I gruppi da offrire nel menu delle persone scelte, con il nome completo. */
  const options = useMemo(() => groupOptions(groups), [groups]);

  const all = useMemo(() => people ?? [], [people]);
  const inScope = useMemo(() => {
    if (scope === "all") return all;
    if (scope === "none") return all.filter((p) => !groupsOf.has(p.name.toLowerCase()));
    if (scope === "unused") return all.filter((p) => p.meetings === 0);
    if (scope === "dupes" || scope === "suggested") return [];
    // anche chi è nei gruppi dentro: chi è in «Leit» è in «AETD»
    const members = new Set((group?.allMembers ?? []).map((m) => m.toLowerCase()));
    return all.filter((p) => members.has(p.name.toLowerCase()));
  }, [all, scope, group, groupsOf]);

  const q = query.trim().toLowerCase();
  const matches = (p: Person) =>
    !q ||
    p.name.toLowerCase().includes(q) ||
    (p.email ?? "").toLowerCase().includes(q) ||
    p.role.toLowerCase().includes(q) ||
    p.aliases.some((a) => a.toLowerCase().includes(q));

  const shown = useMemo(() => {
    const dir = sort.desc ? -1 : 1;
    const byName = (a: Person, b: Person) => a.name.localeCompare(b.name);
    return inScope.filter(matches).toSorted((a, b) => {
      const d =
        sort.key === "meetings"
          ? a.meetings - b.meetings
          : sort.key === "recent"
            ? (a.lastMeetingAt ?? 0) - (b.lastMeetingAt ?? 0)
            : sort.key === "email"
              ? (a.email ?? "￿").localeCompare(b.email ?? "￿")
              : sort.key === "role"
                ? (a.role || "￿").localeCompare(b.role || "￿")
                : byName(a, b);
      return d * dir || byName(a, b);
    });
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- `matches` dipende solo da `q`
  }, [inScope, q, sort]);

  /** Chi si può aggiungere scrivendo nel campo: persone della rubrica fuori dal gruppo, o un nome nuovo. */
  const addable = useMemo(() => {
    if (!q || scope === "none" || scope === "dupes" || scope === "suggested")
      return { known: [] as Person[], fresh: "" };
    // chi è già in un gruppo dentro c'è già
    const outside = group ? all.filter((p) => !group.allMembers.some((m) => same(m, p.name))) : [];
    const known = outside.filter(matches).slice(0, 5);
    const typed = query.trim().replace(/\s+/g, " ");
    const exists = all.some((p) => same(p.name, typed));
    return { known, fresh: exists || typed.length > 80 ? "" : typed };
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- `matches` dipende solo da `q`
  }, [q, query, scope, group, all]);

  // solo chi si vede: chi la ricerca ha nascosto non viene tolto né spostato senza saperlo
  const chosen = shown.filter((p) => picked.has(p.id));
  const byId = new Map(all.map((p) => [p.id, p]));
  /** Le coppie da controllare, senza quelle scartate e senza chi non c'è più. */
  const pairs = dupes.filter((d) => {
    const [a, b] = [byId.get(d.keep), byId.get(d.drop)];
    return a && b && !ignored.has(pairKey(a.name, b.name));
  });
  const unused = all.filter((p) => p.meetings === 0).length;
  const proposals = suggestions.filter((g) => !dismissed.has(membersKey(g.members)));

  const dismiss = (g: SuggestedGroup) => dismissKeys([membersKey(g.members)]);
  const ignorePair = (a: Person, b: Person) => ignore([pairKey(a.name, b.name)]);
  const noGroup = all.filter((p) => !groupsOf.has(p.name.toLowerCase())).length;

  /** Un gruppo cambiato: si aggiorna nell'elenco di tutti. */
  /**
   * I gruppi di nuovo dal database: cambiare i membri di uno cambia anche quelli che lo
   * contengono (e, togliendo, quelli dentro). Si rilegge l'elenco intero, mai una copia vecchia.
   */
  const reloadGroups = async () => onGroupsChanged(await api.listGroups());

  const changeSort = (key: SortKey) =>
    setSort((now) =>
      now.key === key ? { key, desc: !now.desc } : { key, desc: key === "meetings" || key === "recent" },
    );

  const pick = (id: number, shift: boolean) => {
    const index = shown.findIndex((x) => x.id === id);
    const next = new Set(picked);
    const on = !next.has(id);
    const from = shift && anchor !== null ? shown.findIndex((x) => x.id === anchor) : -1;
    if (from >= 0 && index >= 0) {
      const [a, b] = from < index ? [from, index] : [index, from];
      for (const x of shown.slice(a, b + 1)) {
        if (on) next.add(x.id);
        else next.delete(x.id);
      }
    } else if (on) next.add(id);
    else next.delete(id);
    setPicked(next);
    setAnchor(id);
    setCursor(id);
    setConfirming(null);
  };

  const allPicked = shown.length > 0 && shown.every((p) => picked.has(p.id));
  const pickAll = (on: boolean) => {
    const next = new Set(picked);
    for (const p of shown) {
      if (on) next.add(p.id);
      else next.delete(p.id);
    }
    setPicked(next);
  };

  const changeMembers = async (g: Group, add: string[], remove: string[]) => {
    setBusy(true);
    try {
      const saved = await api.changeGroupMembers(g.id, add, remove);
      await reloadGroups();
      return saved;
    } catch (e) {
      toast(errorText(e));
      return null;
    } finally {
      setBusy(false);
    }
  };

  /**
   * Toglie delle persone da un gruppo (e da quelli dentro) e lo dice, con «Annulla»: annullare
   * le rimette dov'erano, anche nei gruppi dentro, e toglie da `target` chi ci era entrato.
   */
  const leaveWithUndo = async (g: Group, names: string[], text: string, target?: Group) => {
    const branch = projectBranch(g.id, groups);
    const were = groups
      .filter((x) => branch.has(x.id))
      .map((x) => ({ id: x.id, names: names.filter((n) => x.members.some((m) => same(m, n))) }))
      .filter((x) => x.names.length > 0);
    const joined = target ? names.filter((n) => !target.members.some((m) => same(m, n))) : [];
    if ((await changeMembers(g, [], names)) === null) return false;
    if (target && (await changeMembers(target, names, [])) === null) return false;
    toast(text, {
      label: t("Annulla"),
      run: () =>
        void (async () => {
          try {
            if (target && joined.length) await api.changeGroupMembers(target.id, [], joined);
            for (const w of were) await api.changeGroupMembers(w.id, w.names, []);
          } catch (e) {
            toast(errorText(e));
          }
          await reloadGroups();
        })(),
    });
    return true;
  };

  /** Il menu delle persone scelte: aggiungere, spostare o togliere da un gruppo. */
  const groupAction = async (value: string) => {
    if (value === NEW_GROUP) {
      setDialog({ mode: "new", members: chosen.map((p) => p.name) });
      return;
    }
    const names = chosen.map((p) => p.name);
    if (value === REMOVE_FROM) {
      if (!group) return;
      const text =
        names.length === 1
          ? t("1 persona tolta da «{name}»", { name: group.name })
          : t("{n} persone tolte da «{name}»", { n: names.length, name: group.name });
      if (await leaveWithUndo(group, names, text)) setPicked(new Set());
      return;
    }
    const [mode, id] = value.split(":");
    const target = groups.find((x) => x.id === id);
    if (!target) return;
    const fresh = names.filter((n) => !target.members.some((m) => same(m, n)));
    if (mode === "move" && group) {
      // prima si tolgono (da qui e dai gruppi dentro), poi si mettono nell'altro: spostare in un
      // gruppo dentro questo non li fa sparire da tutti e due
      const text =
        names.length === 1
          ? t("1 persona spostata in «{name}»", { name: target.name })
          : t("{n} persone spostate in «{name}»", { n: names.length, name: target.name });
      if (!(await leaveWithUndo(group, names, text, target))) return;
    } else {
      if ((await changeMembers(target, fresh, [])) === null) return;
      toast(added(fresh.length, target.name));
    }
    setPicked(new Set());
  };

  /** Aggiunge al gruppo aperto (o alla rubrica) chi è già in rubrica o un nome nuovo. */
  /** Ritorna se ha funzionato: la finestra che l'ha chiesto si chiude solo allora. */
  const addPeople = async (list: ImportedPerson[]): Promise<boolean> => {
    if (list.length === 0) return false;
    setBusy(true);
    try {
      // chi è già in rubrica si riconosce dall'email, poi da uno dei suoi altri nomi
      list = list.map((p) => {
        const known =
          (p.email ? all.find((x) => x.email && same(x.email, p.email!)) : undefined) ??
          all.find((x) => x.aliases.some((a) => same(a, p.name)));
        return known ? { ...p, name: known.name } : p;
      });
      const fresh = list.filter((p) => !all.some((x) => same(x.name, p.name)));
      // chi è nuovo entra in rubrica (con l'email, se c'è); chi c'è riceve l'email se non l'aveva
      setPeople(await api.addPeople(list.map((p) => ({ ...p, known: !fresh.includes(p) }))));
      if (group) {
        const names = list.map((p) => all.find((x) => same(x.name, p.name))?.name ?? p.name);
        const before = group.members.length;
        const intended = names.filter((n) => !group.members.some((m) => same(m, n))).length;
        const saved = await api.changeGroupMembers(group.id, names, []);
        await reloadGroups();
        const got = saved.members.length - before;
        toast(
          got < intended
            ? t("{n} persone non aggiunte a «{name}»: un gruppo ha al massimo {max} persone.", {
                n: intended - got,
                name: group.name,
                max: MAX_GROUP_MEMBERS,
              })
            : added(got, group.name),
        );
      } else
        toast(fresh.length === 1 ? t("1 persona aggiunta") : t("{n} persone aggiunte", { n: fresh.length }));
      setQuery("");
      setPasted(null);
      void refreshDupes();
      return true;
    } catch (e) {
      toast(errorText(e));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const deleteGroup = async (g: Group) => {
    if (confirming !== "group") {
      setConfirming("group");
      return;
    }
    try {
      onGroupsChanged(await api.deleteGroup(g.id));
      setScope(g.parentId ?? "all");
      toast(t("Gruppo «{name}» eliminato: le note e le persone restano.", { name: g.name }));
    } catch (e) {
      toast(errorText(e));
    }
  };

  /** Salva la riga in modifica se è cambiata; poi apre `next` (un'altra riga) o chiude. */
  const saveEdit = async (next?: Editing | null) => {
    const row = editRef.current;
    if (!row || busy) return;
    const before = all.find((p) => p.id === row.id);
    const name = row.name.trim();
    const email = row.email.trim();
    const role = row.role.trim();
    const changed =
      !!before && (name !== before.name || email !== (before.email ?? "") || role !== before.role);
    if (changed) {
      setBusy(true);
      try {
        setPeople(await api.updatePerson(row.id, name, email || null, { role }));
        // il nome nuovo arriva anche nei gruppi, e le coppie da controllare cambiano
        if (name !== before.name) {
          onGroupsChanged(await api.listGroups());
          void refreshDupes();
        }
      } catch (e) {
        setError({ id: row.id, text: errorText(e) });
        setBusy(false);
        return;
      }
      setBusy(false);
    }
    setError(null);
    setEditing(next ?? null);
    if (next) setCursor(next.id);
    else table.current?.focus();
  };

  const startEdit = (p: Person, field: Editing["field"] = "name") => {
    setMerging(null);
    setError(null);
    setConfirming(null);
    setCursor(p.id);
    setEditing({ id: p.id, name: p.name, email: p.email ?? "", role: p.role, field });
  };

  /** La riga sopra o sotto quella in modifica, pronta da modificare nello stesso campo. */
  const neighbour = (step: 1 | -1, field: Editing["field"]): Editing | null => {
    if (!editing) return null;
    const p = shown[shown.findIndex((x) => x.id === editing.id) + step];
    return p ? { id: p.id, name: p.name, email: p.email ?? "", role: p.role, field } : null;
  };

  const merge = async (from: Person, into: Person) => {
    setBusy(true);
    try {
      setPeople(await api.mergePeople(from.id, into.id));
      onGroupsChanged(await api.listGroups());
      void refreshDupes();
      setMerging(null);
      setPicked(new Set());
      toast(t("{from} unito a {into}", { from: from.name, into: into.name }));
    } catch (e) {
      setError({ id: from.id, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  /** Due persone scelte: si unisce quella con meno note a quella con più note (si può cambiare). */
  const mergePicked = () => {
    const [a, b] = chosen.toSorted((x, y) => x.meetings - y.meetings);
    setEditing(null);
    setMerging({ id: a.id, into: b.id });
  };

  /** Toglie dalla rubrica (e dai gruppi): al primo clic chiede conferma. */
  const remove = async (list: Person[], key: number | "picked") => {
    if (confirming !== key) {
      setConfirming(key);
      return;
    }
    setConfirming(null);
    setBusy(true);
    try {
      for (const p of list) await api.deletePerson(p.id);
      setPicked(new Set());
      toast(
        list.length === 1
          ? t("«{name}» non è più in rubrica: le note non cambiano.", { name: list[0].name })
          : t("{n} persone tolte dalla rubrica: le note non cambiano.", { n: list.length }),
      );
    } catch (e) {
      toast(errorText(e));
    } finally {
      // anche se una non si toglie, l'elenco mostra com'è davvero
      await load().catch(() => {});
      await reloadGroups().catch(() => {});
      setBusy(false);
    }
  };

  const pickVcard = async () => {
    try {
      const found = await api.pickVcard();
      if (found) setImporting(found);
    } catch (e) {
      toast(errorText(e));
    }
  };

  /** Le frecce nell'elenco: ↑↓ si muovono (con Maiusc scelgono), Spazio sceglie, Invio modifica. */
  const onTableKey = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).closest("input, select, button, textarea")) return;
    const at = shown.findIndex((p) => p.id === cursor);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const to = Math.max(0, Math.min(shown.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)));
      const next = shown[to];
      if (!next) return;
      if (e.shiftKey) {
        // come nel Finder: la scelta va dall'ancora alla riga; tornando indietro si accorcia
        const fromAnchor = anchor === null ? -1 : shown.findIndex((p) => p.id === anchor);
        const base = fromAnchor >= 0 ? fromAnchor : Math.max(at, 0);
        if (fromAnchor < 0 && at >= 0) setAnchor(shown[at].id);
        const set = new Set(picked);
        if (at >= 0) set.add(shown[at].id);
        if (at >= 0 && at !== base && Math.abs(to - base) < Math.abs(at - base)) set.delete(shown[at].id);
        else set.add(next.id);
        setPicked(set);
        setConfirming(null);
      }
      setCursor(next.id);
    } else if (e.key === " " && at >= 0) {
      e.preventDefault();
      pick(shown[at].id, e.shiftKey);
    } else if (e.key === "Enter" && at >= 0) {
      e.preventDefault();
      startEdit(shown[at]);
    }
  };

  // la riga delle frecce resta visibile
  useEffect(() => {
    if (cursor === null) return;
    table.current?.querySelector(`[data-person="${cursor}"]`)?.scrollIntoView({ block: "nearest" });
  }, [cursor]);

  const tree = projectTree(groups);
  // con una ricerca: i gruppi che corrispondono e quelli che li contengono, tutti aperti;
  // senza: niente di quello che sta dentro un gruppo chiuso
  const gq = groupQuery.trim().toLowerCase();
  const visibleTree = gq
    ? (() => {
        const keep = new Set(
          groups
            .filter((g) => g.name.toLowerCase().includes(gq))
            .flatMap((g) => projectPath(g.id, groups).map((x) => x.id)),
        );
        return tree.filter(({ project }) => keep.has(project.id));
      })()
    : tree.filter(
        ({ project }) =>
          !projectPath(project.id, groups)
            .slice(0, -1)
            .some((a) => closed.has(a.id)),
      );
  const sortHead = (key: SortKey, label: string, className = "") => (
    <span
      role="columnheader"
      className={className}
      aria-sort={sort.key === key ? (sort.desc ? "descending" : "ascending") : "none"}
    >
      <button className="roster-sort" onClick={() => changeSort(key)}>
        {label}
        {sort.key === key && <span aria-hidden="true">{sort.desc ? " ↓" : " ↑"}</span>}
      </button>
    </span>
  );
  const placeholder = group
    ? t("Cerca o aggiungi a «{name}»", { name: group.name })
    : scope === "all"
      ? t("Cerca o aggiungi una persona")
      : t("Cerca per nome o email");

  return (
    <div
      className="people-page"
      onKeyDown={(e) => {
        // ⌘A fuori dai campi: sceglie tutte le persone in elenco
        const field = (e.target as HTMLElement).closest("input, textarea, select");
        if ((e.metaKey || e.ctrlKey) && e.key === "a" && !field) {
          e.preventDefault();
          pickAll(true);
        } else if (e.key === "Escape" && !field && (picked.size || confirming !== null)) {
          setPicked(new Set());
          setConfirming(null);
        }
      }}
    >
      <div className="lib-top">
        <h1 className="lib-title">{t("Persone")}</h1>
        <span className="muted small people-total">{peopleCount(all.length)}</span>
        <div className="spacer" />
        <button
          className="btn small"
          onClick={() => setAdding(true)}
          title={t("Incolla nomi ed email, anche i destinatari di un'email")}
        >
          {t("+ Aggiungi persone")}
        </button>
        <button
          className="btn small ghost"
          onClick={pickVcard}
          title={t("Aggiungi persone da un file .vcf o da un CSV (nome, email, ruolo, gruppo)")}
        >
          {t("Importa vCard o CSV…")}
        </button>
        <button
          className="btn small ghost"
          onClick={onOpenSettings}
          title={t("Rubrica del Mac e altre impostazioni")}
        >
          {t("Impostazioni")}
        </button>
      </div>

      <div className="people-cols">
        <nav
          className="lib-col people-groups"
          aria-label={t("Gruppi")}
          onKeyDown={(e) => {
            // ←→ chiudono e aprono il ramo, come nel Finder
            const id = (e.target as HTMLElement).dataset.group;
            if (
              id &&
              (e.key === "ArrowLeft" || e.key === "ArrowRight") &&
              groups.some((x) => x.parentId === id)
            ) {
              e.preventDefault();
              if (closed.has(id) === (e.key === "ArrowRight")) toggleFold(id);
              return;
            }
            // ↑↓ da una riga all'altra: nell'albero si entra con un Tab, non uno per gruppo
            if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
            const rows = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button.lib-row")];
            const at = rows.indexOf(e.target as HTMLButtonElement);
            if (at < 0) return;
            e.preventDefault();
            rows[Math.max(0, Math.min(rows.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
          }}
        >
          <button className={"lib-row" + (scope === "all" ? " on" : "")} onClick={() => setScope("all")}>
            <span className="lib-icon">☺</span>
            <span className="lib-label">{t("Tutte le persone")}</span>
            <span className="lib-count">{all.length}</span>
          </button>
          <button className={"lib-row" + (scope === "none" ? " on" : "")} onClick={() => setScope("none")}>
            <span className="lib-icon">○</span>
            <span className="lib-label">{t("Senza gruppo")}</span>
            <span className="lib-count">{noGroup}</span>
          </button>
          <div className="lib-facet-head people-groups-head">{t("Gruppi")}</div>
          {groups.length > GROUP_SEARCH_FROM && (
            <input
              className="search people-group-search"
              type="search"
              value={groupQuery}
              onChange={(e) => setGroupQuery(e.target.value)}
              placeholder={t("Cerca un gruppo")}
              aria-label={t("Cerca un gruppo")}
            />
          )}
          {visibleTree.map(({ project: g, depth }) => {
            const size = branchSize.get(g.id) ?? 0;
            const parent = groups.some((x) => x.parentId === g.id);
            const shut = closed.has(g.id) && !gq;
            return (
              <div
                key={g.id}
                className="people-group-item"
                style={{ "--depth": depth } as React.CSSProperties}
              >
                {parent && (
                  <button
                    className="people-group-fold"
                    tabIndex={-1}
                    aria-expanded={!shut}
                    aria-label={
                      shut ? t("Apri «{name}»", { name: g.name }) : t("Chiudi «{name}»", { name: g.name })
                    }
                    onClick={() => toggleFold(g.id)}
                  >
                    ›
                  </button>
                )}
                <button
                  className={"lib-row people-group-row" + (scope === g.id ? " on" : "")}
                  tabIndex={scope === g.id ? 0 : -1}
                  data-group={g.id}
                  title={`${titles.get(g.id)} · ${peopleCount(size)}${g.description ? `\n${g.description}` : ""}`}
                  onClick={() => setScope(g.id)}
                >
                  <ProjectDot project={g} />
                  <span className="lib-label">{g.name}</span>
                  <span className="lib-count">{size}</span>
                </button>
              </div>
            );
          })}
          {groups.length === 0 && (
            <p className="muted small lib-empty">
              {t(
                "Ancora nessun gruppo. Un gruppo riunisce un team, un reparto, un cliente o tutta l'azienda.",
              )}
            </p>
          )}
          <button className="lib-new" onClick={() => setDialog({ mode: "new" })}>
            {t("+ Nuovo gruppo")}
          </button>
          {(pairs.length > 0 || unused > 0 || proposals.length > 0) && (
            <>
              <div className="lib-facet-head people-groups-head">{t("Da sistemare")}</div>
              {proposals.length > 0 && (
                <button
                  className={"lib-row" + (scope === "suggested" ? " on" : "")}
                  onClick={() => setScope("suggested")}
                  title={t("Persone che si ritrovano spesso, o gli invitati di un evento ricorrente")}
                >
                  <span className="lib-icon">✦</span>
                  <span className="lib-label">{t("Gruppi suggeriti")}</span>
                  <span className="lib-count">{proposals.length}</span>
                </button>
              )}
              {pairs.length > 0 && (
                <button
                  className={"lib-row" + (scope === "dupes" ? " on" : "")}
                  onClick={() => setScope("dupes")}
                  title={t(
                    "Persone che sembrano la stessa: stessa email, stesso nome scritto diversamente o con l'iniziale",
                  )}
                >
                  <span className="lib-icon">⇄</span>
                  <span className="lib-label">{t("Possibili doppioni")}</span>
                  <span className="lib-count">{pairs.length}</span>
                </button>
              )}
              {unused > 0 && (
                <button
                  className={"lib-row" + (scope === "unused" ? " on" : "")}
                  onClick={() => setScope("unused")}
                  title={t("In rubrica ma in nessuna nota: importate, o rimaste da note cancellate")}
                >
                  <span className="lib-icon">∅</span>
                  <span className="lib-label">{t("Senza note")}</span>
                  <span className="lib-count">{unused}</span>
                </button>
              )}
            </>
          )}
        </nav>

        <section className="people-main">
          {group && (
            <header className="people-group-head">
              <div className="people-group-title">
                <ProjectDot project={group} />
                <h2>
                  {projectPath(group.id, groups)
                    .slice(0, -1)
                    .map((up) => (
                      <span key={up.id} className="muted">
                        <button className="link-button" onClick={() => setScope(up.id)}>
                          {up.name}
                        </button>
                        {" › "}
                      </span>
                    ))}
                  {group.name}
                </h2>
                <span className="people-kind" title={kindHint(group.kind)}>
                  {group.kind === "team" ? t("Team") : t("Pubblico")}
                </span>
              </div>
              {group.description && <p className="people-group-desc muted small">{group.description}</p>}
              <div className="people-group-acts">
                {group.meetings > 0 ? (
                  <button
                    className="people-link"
                    onClick={() => onOpenGroup(group.id)}
                    title={t("Apri le note del gruppo nella Libreria")}
                  >
                    {group.meetings === 1 ? t("1 nota →") : t("{n} note →", { n: group.meetings })}
                  </button>
                ) : (
                  <span
                    className="muted"
                    title={t("Nessuna nota con questo gruppo: aggiungilo a una nota, sotto il titolo.")}
                  >
                    {t("Nessuna nota")}
                  </span>
                )}
                {cadence && (
                  <span
                    className={"small people-cadence" + (cadence.late ? " late" : " muted")}
                    title={t(
                      "L'ultima nota del gruppo (o di un gruppo dentro) e ogni quanto si vede di solito",
                    )}
                  >
                    {cadence.late
                      ? t("non vi vedete da {n} settimane", { n: Math.floor(cadence.late / 7) })
                      : t("ultima {when}", { when: dayLabel(cadence.last).toLowerCase() })}
                    {cadence.usual !== null &&
                      (cadence.usual === 1
                        ? t(" · di solito ogni giorno")
                        : t(" · di solito ogni {n} giorni", { n: cadence.usual }))}
                  </span>
                )}
                {openHere > 0 && (
                  <button
                    className="people-link people-actions"
                    onClick={() => onOpenGroup(group.id, true)}
                    title={t("Le azioni delle note del gruppo, nella Libreria")}
                  >
                    {openHere === 1 ? t("1 azione aperta →") : t("{n} azioni aperte →", { n: openHere })}
                  </button>
                )}
                <span className="people-sep" aria-hidden="true" />
                <button className="people-link" onClick={() => setDialog({ mode: "edit", group })}>
                  {t("Modifica…")}
                </button>
                <button
                  className="people-link"
                  onClick={() => setDialog({ mode: "new", parentId: group.id })}
                >
                  {t("+ Gruppo dentro")}
                </button>
                <button
                  className={"people-link" + (confirming === "group" ? " danger" : "")}
                  onClick={() => void deleteGroup(group)}
                  onBlur={() => setConfirming((c) => (c === "group" ? null : c))}
                  title={t("Le note e le persone restano: sparisce solo il gruppo")}
                >
                  {confirming === "group" ? t("Eliminare il gruppo?") : t("Elimina")}
                </button>
              </div>
            </header>
          )}

          {/* la ricerca resta: si può cercare e scegliere insieme; le azioni sotto */}
          {scope !== "dupes" && scope !== "suggested" && (
            <form
              className="roster-tools"
              onSubmit={(e) => {
                e.preventDefault();
                // Invio: aggiunge l'unica proposta, o il nome nuovo scritto
                if (addable.known.length === 1 && !addable.fresh)
                  void addPeople([{ ...addable.known[0], known: true }]);
                else if (addable.fresh && addable.known.length === 0)
                  void addPeople([{ name: addable.fresh, email: null, known: false }]);
              }}
            >
              <input
                className="search"
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onPaste={(e) => {
                  // un elenco di nomi (da un foglio di calcolo o un'email) non si cerca: si aggiunge
                  const list = parseList(e.clipboardData.getData("text"));
                  if (list.length < 2 || scope === "none") return;
                  e.preventDefault();
                  setPasted(list);
                }}
                placeholder={placeholder}
                aria-label={placeholder}
                title={
                  scope === "none"
                    ? undefined
                    : t(
                        "Incolla un elenco (una persona per riga, anche da un foglio di calcolo) per aggiungerle tutte",
                      )
                }
              />
            </form>
          )}
          {scope !== "dupes" && scope !== "suggested" && chosen.length > 0 && (
            <div className="roster-tools people-bulk" role="toolbar" aria-label={t("Persone scelte")}>
              <strong>{peopleCount(chosen.length)}</strong>
              <select
                className="chip select"
                value=""
                disabled={busy}
                aria-label={t("Gruppi delle persone scelte")}
                onChange={(e) => void groupAction(e.target.value)}
              >
                <option value="">{t("Gruppo…")}</option>
                <optgroup label={t("Aggiungi a")}>
                  {options.map((g) => (
                    <option key={g.id} value={`add:${g.id}`}>
                      {g.label}
                    </option>
                  ))}
                  <option value={NEW_GROUP}>{t("Un gruppo nuovo…")}</option>
                </optgroup>
                {group && (
                  <optgroup label={t("Sposta da «{name}» a", { name: group.name })}>
                    {options
                      .filter((g) => g.id !== group.id)
                      .map((g) => (
                        <option key={g.id} value={`move:${g.id}`}>
                          {g.label}
                        </option>
                      ))}
                  </optgroup>
                )}
                {group && <option value={REMOVE_FROM}>{t("Togli da «{name}»", { name: group.name })}</option>}
              </select>
              {chosen.length === 2 && (
                <button
                  className="btn small ghost"
                  disabled={busy}
                  onClick={mergePicked}
                  title={t("Sono la stessa persona, scritta in due modi")}
                >
                  {t("Unisci")}
                </button>
              )}
              <button
                className={"btn small ghost" + (confirming === "picked" ? " danger" : "")}
                disabled={busy}
                onClick={() => void remove(chosen, "picked")}
                onBlur={() => setConfirming((c) => (c === "picked" ? null : c))}
                title={t("Toglie le persone scelte dalla rubrica e dai gruppi: le note non cambiano")}
              >
                {confirming === "picked" ? t("Rimuovere {n}?", { n: chosen.length }) : t("Rimuovi")}
              </button>
              <div className="spacer" />
              <button
                className="btn small ghost people-bulk-x"
                aria-label={t("Annulla la scelta")}
                title={t("Annulla la scelta (Esc)")}
                onClick={() => setPicked(new Set())}
              >
                ×
              </button>
            </div>
          )}

          {pasted && (
            <div className="people-add-strip">
              <span>
                {group
                  ? t("Aggiungere {n} persone a «{name}»?", { n: pasted.length, name: group.name })
                  : t("Aggiungere {n} persone alla rubrica?", { n: pasted.length })}
                <span className="muted small">
                  {" "}
                  {pasted
                    .slice(0, 3)
                    .map((p) => p.name)
                    .join(", ")}
                  {pasted.length > 3 ? "…" : ""}
                </span>
              </span>
              <div className="spacer" />
              <button className="btn small ghost" onClick={() => setPasted(null)}>
                {t("Annulla")}
              </button>
              <button className="btn small" disabled={busy} onClick={() => void addPeople(pasted)}>
                {t("Aggiungi {n}", { n: pasted.length })}
              </button>
            </div>
          )}
          {!pasted && (addable.known.length > 0 || addable.fresh) && (
            <div className="people-add-strip">
              <span className="muted small">
                {group ? t("Aggiungi a «{name}»:", { name: group.name }) : t("Aggiungi:")}
              </span>
              {addable.known.map((p) => (
                <button
                  key={p.id}
                  className="people-chip add"
                  disabled={busy}
                  onClick={() => void addPeople([{ name: p.name, email: p.email, known: true }])}
                >
                  + {p.name}
                </button>
              ))}
              {addable.fresh && (
                <button
                  className="people-chip add fresh"
                  disabled={busy}
                  onClick={() => void addPeople([{ name: addable.fresh, email: null, known: false }])}
                  title={t("Una persona nuova, che entra anche in rubrica")}
                >
                  {t("+ «{name}» (nuova)", { name: addable.fresh })}
                </button>
              )}
            </div>
          )}

          {scope === "suggested" ? (
            <div className="people-dupes">
              <p className="muted small">
                {t(
                  "Persone che si ritrovano spesso nelle note, o gli invitati di un evento ricorrente del calendario.",
                )}
              </p>
              {proposals.map((g) => (
                <div key={membersKey(g.members)} className="people-dupe">
                  <div className="people-dupe-names">
                    <strong>{g.name}</strong>
                    <span className="muted small">
                      {" · "}
                      {g.recurring
                        ? t("evento ricorrente")
                        : g.meetings === 1
                          ? t("insieme in 1 nota")
                          : t("insieme in {n} note", { n: g.meetings })}
                    </span>
                    <div className="muted small">{g.members.join(", ")}</div>
                  </div>
                  <div className="people-dupe-acts">
                    <button
                      className="btn small"
                      onClick={() =>
                        setDialog({ mode: "new", members: g.members, name: g.name, meetingIds: g.meetingIds })
                      }
                      title={
                        g.meetingIds.length
                          ? t("Il gruppo entra anche nelle {n} note in cui si sono ritrovati", {
                              n: g.meetingIds.length,
                            })
                          : undefined
                      }
                    >
                      {t("Crea il gruppo…")}
                    </button>
                    <button className="btn small ghost" onClick={() => dismiss(g)}>
                      {t("Non serve")}
                    </button>
                  </div>
                </div>
              ))}
              {proposals.length === 0 && <p className="muted small">{t("Niente da controllare.")}</p>}
            </div>
          ) : scope === "dupes" ? (
            <div className="people-dupes">
              <p className="muted small">
                {t(
                  "Unendo, le note passano alla persona che resta e il nome tolto diventa uno dei suoi altri nomi.",
                )}
              </p>
              {pairs.map((d) => {
                const [keep, drop] = [byId.get(d.keep)!, byId.get(d.drop)!];
                const why =
                  d.reason === "email"
                    ? t("stessa email")
                    : d.reason === "initial"
                      ? t("nome con l'iniziale")
                      : t("stesso nome, scritto diversamente");
                return (
                  <div key={`${d.keep}-${d.drop}`} className="people-dupe">
                    <div className="people-dupe-names">
                      <strong>{drop.name}</strong>
                      <span className="muted"> → </span>
                      <strong>{keep.name}</strong>
                      <span className="muted small">
                        {" · "}
                        {why}
                        {" · "}
                        {t("{a} e {b} note", { a: drop.meetings, b: keep.meetings })}
                      </span>
                    </div>
                    <div className="people-dupe-acts">
                      <button className="btn small" disabled={busy} onClick={() => void merge(drop, keep)}>
                        {t("Unisci in «{name}»", { name: keep.name })}
                      </button>
                      <button
                        className="btn small ghost"
                        disabled={busy}
                        onClick={() => void merge(keep, drop)}
                        title={t("Tieni «{name}» invece", { name: drop.name })}
                      >
                        {t("Al contrario")}
                      </button>
                      <button className="btn small ghost" onClick={() => ignorePair(keep, drop)}>
                        {t("Sono due persone")}
                      </button>
                    </div>
                  </div>
                );
              })}
              {pairs.length === 0 && <p className="muted small">{t("Niente da controllare.")}</p>}
            </div>
          ) : people === null ? null : all.length === 0 && !q ? (
            <p className="muted small">
              {t(
                "Ancora nessuna persona: si aggiungono da sole con i partecipanti delle note, scrivendo un nome qui sopra o importandole da un file vCard.",
              )}
            </p>
          ) : (
            <div
              ref={table}
              className="roster-table people-roster"
              role="grid"
              aria-multiselectable="true"
              aria-activedescendant={cursor !== null ? `person-row-${cursor}` : undefined}
              aria-label={t("Persone")}
              tabIndex={0}
              onKeyDown={onTableKey}
              onFocus={() => {
                if (cursor === null && shown[0]) setCursor(shown[0].id);
              }}
            >
              <div className="roster-row head" role="row">
                <span role="columnheader" className="roster-check">
                  <input
                    type="checkbox"
                    checked={allPicked}
                    disabled={shown.length === 0}
                    aria-label={t("Scegli tutte le persone in elenco")}
                    onChange={(e) => pickAll(e.target.checked)}
                  />
                </span>
                {sortHead("name", t("Nome"))}
                {sortHead("email", t("Email"), "col-email")}
                {sortHead("role", t("Ruolo"), "col-role")}
                <span role="columnheader" className="col-groups">
                  {group ? t("Altri gruppi") : t("Gruppi")}
                </span>
                {sortHead("meetings", t("Note"), "num")}
                {sortHead("recent", t("Ultima"), "col-last")}
                <span role="columnheader" aria-label={t("Azioni")} />
              </div>
              {shown.map((p) => {
                // i gruppi più interni, con quelli sopra; il gruppo aperto e quelli che lo
                // contengono valgono per tutti e non si ripetono
                const own = chipsOf.get(p.name.toLowerCase()) ?? [];
                const edit = editing?.id === p.id ? editing : null;
                return (
                  <div
                    key={p.id}
                    id={`person-row-${p.id}`}
                    data-person={p.id}
                    className={
                      "roster-group" +
                      (picked.has(p.id) ? " picked" : "") +
                      (cursor === p.id ? " cur" : "") +
                      (edit ? " inline-edit" : "")
                    }
                  >
                    <div
                      className="roster-row"
                      role="row"
                      // un clic sulla riga la sceglie, come la casella; nome e chip hanno il loro clic
                      onClick={(e) => {
                        if (edit || (e.target as HTMLElement).closest("button, input, a")) return;
                        pick(p.id, e.shiftKey);
                      }}
                      onBlur={(e) => {
                        // si esce dalla riga in modifica (non verso la riga dopo): si salva quello che è cambiato
                        if (!edit || e.currentTarget.contains(e.relatedTarget as Node)) return;
                        setTimeout(() => {
                          if (document.activeElement?.closest(".roster-group.inline-edit")) return;
                          if (editRef.current?.id === p.id) void saveEdit();
                        }, 0);
                      }}
                      onKeyDown={(e) => {
                        if (!edit) return;
                        if (e.key === "Escape") {
                          e.preventDefault();
                          e.stopPropagation();
                          setEditing(null);
                          setError(null);
                          table.current?.focus();
                        } else if (e.key === "Enter") {
                          // Invio salva e passa alla riga sotto (Maiusc: sopra), nello stesso campo
                          e.preventDefault();
                          void saveEdit(neighbour(e.shiftKey ? -1 : 1, edit.field));
                        }
                      }}
                    >
                      <span role="gridcell" className="roster-check">
                        <input
                          type="checkbox"
                          checked={picked.has(p.id)}
                          aria-label={t("Scegli {name}", { name: p.name })}
                          // Maiusc + clic: tutte le righe dall'ultima scelta a questa
                          onClick={(e) => pick(p.id, e.shiftKey)}
                          onChange={() => {}}
                        />
                      </span>
                      {edit ? (
                        <>
                          <span role="gridcell">
                            <input
                              className="roster-input"
                              value={edit.name}
                              maxLength={80}
                              autoFocus={edit.field === "name"}
                              onFocus={(e) => {
                                e.currentTarget.select();
                                setEditing({ ...edit, field: "name" });
                              }}
                              aria-label={t("Nome")}
                              onChange={(e) => setEditing({ ...edit, name: e.target.value })}
                            />
                          </span>
                          <span role="gridcell" className="col-email">
                            <input
                              className="roster-input"
                              type="email"
                              value={edit.email}
                              maxLength={120}
                              placeholder={t("Email")}
                              autoFocus={edit.field === "email"}
                              onFocus={(e) => {
                                e.currentTarget.select();
                                setEditing({ ...edit, field: "email" });
                              }}
                              aria-label={t("Email")}
                              onChange={(e) => setEditing({ ...edit, email: e.target.value })}
                            />
                          </span>
                          <span role="gridcell" className="col-role">
                            <input
                              className="roster-input"
                              value={edit.role}
                              maxLength={80}
                              placeholder={t("Ruolo")}
                              autoFocus={edit.field === "role"}
                              onFocus={(e) => {
                                e.currentTarget.select();
                                setEditing({ ...edit, field: "role" });
                              }}
                              aria-label={t("Ruolo")}
                              onChange={(e) => setEditing({ ...edit, role: e.target.value })}
                            />
                          </span>
                        </>
                      ) : (
                        <>
                          <span
                            role="gridcell"
                            tabIndex={-1}
                            className="roster-name"
                            onDoubleClick={() => startEdit(p, "name")}
                            title={
                              p.aliases.length
                                ? `${t("Anche: {names}", { names: p.aliases.join(", ") })}\n${t("Doppio clic per correggere")}`
                                : t("Doppio clic per correggere")
                            }
                          >
                            {p.name}
                            {p.aliases.length > 0 && (
                              <span className="people-aka" aria-hidden="true">
                                {" "}
                                ≈
                              </span>
                            )}
                            {/* pagina stretta: senza la colonna, il ruolo sta accanto al nome */}
                            {p.role && <span className="people-role-inline muted"> · {p.role}</span>}
                          </span>
                          <span
                            role="gridcell"
                            className="muted ellipsis col-email"
                            tabIndex={-1}
                            onDoubleClick={() => startEdit(p, "email")}
                            title={p.email ?? t("Doppio clic per aggiungere l'email")}
                          >
                            {p.email ?? ""}
                          </span>
                          <span
                            role="gridcell"
                            tabIndex={-1}
                            className="muted ellipsis col-role"
                            onDoubleClick={() => startEdit(p, "role")}
                            title={p.role || t("Doppio clic per aggiungere il ruolo")}
                          >
                            {p.role}
                          </span>
                        </>
                      )}
                      <span role="gridcell" className="col-groups people-chips">
                        {own.slice(0, CHIPS).map((g) => (
                          <span key={g.id} className="people-chip" title={titles.get(g.id)}>
                            <button className="people-chip-main" onClick={() => setScope(g.id)}>
                              <ProjectDot project={g} />
                              <GroupPath group={g} above={above.get(g.id) ?? ""} />
                            </button>
                            <button
                              className="people-chip-x"
                              aria-label={t("Togli {person} da «{name}»", { person: p.name, name: g.name })}
                              title={t("Togli da «{name}»", { name: g.name })}
                              disabled={busy}
                              onClick={() =>
                                void leaveWithUndo(
                                  g,
                                  [p.name],
                                  t("1 persona tolta da «{name}»", { name: g.name }),
                                )
                              }
                            >
                              ×
                            </button>
                          </span>
                        ))}
                        {/* «+N» quando non stanno tutti: due chip nella pagina larga, uno in quella stretta */}
                        {[CHIPS - 1, CHIPS].map(
                          (n) =>
                            own.length > n && (
                              <span
                                key={n}
                                className={"people-more" + (n === CHIPS ? " wide" : " narrow")}
                                title={own
                                  .slice(n)
                                  .map((g) => titles.get(g.id))
                                  .join("\n")}
                              >
                                +{own.length - n}
                              </span>
                            ),
                        )}
                      </span>
                      <span role="gridcell" className="muted num">
                        {p.meetings > 0 ? (
                          <button
                            className="people-count"
                            onClick={() => onOpenPerson(p.name)}
                            title={t("Apri le note di {name} nella Libreria", { name: p.name })}
                          >
                            {p.meetings}
                          </button>
                        ) : (
                          "0"
                        )}
                      </span>
                      <span
                        role="gridcell"
                        className="muted col-last"
                        title={p.lastMeetingAt ? dayLabel(p.lastMeetingAt) : undefined}
                      >
                        {p.lastMeetingAt ? lastLabel(p.lastMeetingAt) : "—"}
                      </span>
                      <span role="gridcell" className="roster-acts">
                        {confirming === p.id ? (
                          <button
                            className="lib-act confirm"
                            autoFocus
                            onClick={() => void remove([p], p.id)}
                            onBlur={() => setConfirming((c) => (c === p.id ? null : c))}
                          >
                            {t("Rimuovere?")}
                          </button>
                        ) : (
                          <>
                            <button
                              className="lib-act"
                              onClick={() => setDetails(p)}
                              aria-label={t("Modifica {name}", { name: p.name })}
                              title={t(
                                "Nome, email, ruolo e altri nomi. Nome, email e ruolo si correggono anche con un doppio clic",
                              )}
                            >
                              ✎
                            </button>
                            <button
                              className="lib-act"
                              onClick={() => {
                                setEditing(null);
                                setError(null);
                                setMerging(merging?.id === p.id ? null : { id: p.id, into: null });
                              }}
                              aria-label={t("Unisci {name} a un'altra persona", { name: p.name })}
                              title={t("Unisci a un'altra persona: è la stessa, scritta in due modi")}
                              disabled={all.length < 2}
                            >
                              ⇢
                            </button>
                            <button
                              className="lib-act"
                              aria-label={t("Rimuovi {name}", { name: p.name })}
                              title={t("Toglie {name} dalla rubrica e dai gruppi: le note non cambiano", {
                                name: p.name,
                              })}
                              onClick={() => void remove([p], p.id)}
                            >
                              ×
                            </button>
                          </>
                        )}
                      </span>
                    </div>
                    {error?.id === p.id && <p className="warn small roster-note">{error.text}</p>}
                    {edit && !error && (
                      <p className="muted small roster-note">
                        {t("Invio salva e passa alla riga sotto · Maiusc + Invio sopra · Esc annulla")}
                      </p>
                    )}
                    {merging?.id === p.id && (
                      <MergeRow
                        from={p}
                        people={all}
                        into={merging.into}
                        busy={busy}
                        error=""
                        onChoose={(into) => setMerging({ id: p.id, into })}
                        onMerge={(into) => merge(p, into)}
                        onCancel={() => {
                          setMerging(null);
                          setError(null);
                        }}
                      />
                    )}
                  </div>
                );
              })}
              {shown.length === 0 && (
                <p className="muted small roster-empty">
                  {q
                    ? t("Nessun risultato")
                    : group
                      ? t(
                          "Nessuno in questo gruppo: scrivi un nome qui sopra, incolla un elenco, o scegli più persone in «Tutte le persone».",
                        )
                      : t("Sono tutte in almeno un gruppo.")}
                </p>
              )}
            </div>
          )}
        </section>
      </div>

      {importing && (
        <VcardImport
          found={importing}
          group={group ?? undefined}
          onClose={() => setImporting(null)}
          onImported={(list, n) => {
            setImporting(null);
            setPeople(list);
            void api.listGroups().then(onGroupsChanged);
            void refreshDupes();
            toast(n === 1 ? t("1 persona aggiunta") : t("{n} persone aggiunte", { n }));
          }}
        />
      )}

      {adding && (
        <AddPeopleDialog
          target={group?.name ?? null}
          busy={busy}
          known={(p) =>
            (p.email ? all.find((x) => x.email && same(x.email, p.email!)) : undefined) ??
            all.find((x) => same(x.name, p.name) || x.aliases.some((a) => same(a, p.name)))
          }
          onClose={() => setAdding(false)}
          onAdd={(list) => void addPeople(list).then((ok) => ok && setAdding(false))}
        />
      )}
      {details && (
        <PersonDialog
          person={details}
          groups={groups}
          notes={notes}
          items={items}
          onOpenMeeting={(id) => {
            setDetails(null);
            onOpenMeeting(id);
          }}
          onClose={() => setDetails(null)}
          onOpenGroup={(id) => {
            setDetails(null);
            setScope(id);
          }}
          onLeaveGroup={(g) => {
            void leaveWithUndo(g, [details.name], t("1 persona tolta da «{name}»", { name: g.name }));
          }}
          onSaved={(list) => {
            setDetails(null);
            setPeople(list);
            void api.listGroups().then(onGroupsChanged);
            void refreshDupes();
          }}
        />
      )}

      {dialog && (
        <GroupDialog
          group={dialog.mode === "edit" ? dialog.group : undefined}
          groups={groups}
          parentId={dialog.mode === "new" ? dialog.parentId : undefined}
          members={dialog.mode === "new" ? dialog.members : undefined}
          initialName={dialog.mode === "new" ? dialog.name : undefined}
          onClose={() => setDialog(null)}
          onSaved={(saved, list) => {
            const created = dialog.mode === "new";
            setDialog(null);
            onGroupsChanged(list);
            setScope(saved.id);
            if (created && dialog.members?.length) setPicked(new Set());
            // nato da una proposta: entra anche nelle note in cui quelle persone si sono ritrovate
            if (created && dialog.meetingIds?.length)
              void api
                .addGroupToMeetings(saved.id, dialog.meetingIds)
                .then(onGroupsChanged)
                .catch((e) => toast(errorText(e)));
            void load();
          }}
        />
      )}
    </div>
  );
}
