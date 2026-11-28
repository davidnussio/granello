import type { Group, Project } from "./types";

/** Quello che serve per stare in un albero: progetti e gruppi di persone. */
interface Node {
  id: string;
  parentId: string | null;
  name: string;
  archived?: boolean;
}
import { locale } from "./i18n";

/** Come si scrive un progetto dentro un altro: `dambox › bizcard`. */
export const PATH_SEPARATOR = " › ";

const byName = (a: string, b: string) => a.localeCompare(b, locale(), { sensitivity: "base" });

/** Il progetto con quelli sopra, dal primo livello. Un genitore che non c'è chiude il percorso. */
export function projectPath<T extends Node>(id: string | null | undefined, projects: T[]): T[] {
  const byId = new Map(projects.map((p) => [p.id, p]));
  const out: T[] = [];
  const seen = new Set<string>();
  let p = id ? byId.get(id) : undefined;
  while (p && !seen.has(p.id)) {
    seen.add(p.id);
    out.unshift(p);
    p = p.parentId ? byId.get(p.parentId) : undefined;
  }
  return out;
}

/** Il nome completo di un progetto: `dambox › bizcard`. */
export const projectTitle = (id: string | null | undefined, projects: Node[]) =>
  projectPath(id, projects)
    .map((p) => p.name)
    .join(PATH_SEPARATOR);

/** Un progetto è archiviato se lo è lui o uno di quelli che lo contengono. */
export const archivedIn = (id: string, projects: Project[]) =>
  projectPath(id, projects).some((p) => p.archived);

/** I progetti nell'ordine dell'albero (ognuno seguito dai suoi), con la loro profondità. */
export function projectTree<T extends Node>(projects: T[]): { project: T; depth: number }[] {
  const ids = new Set(projects.map((p) => p.id));
  const kids = new Map<string | null, T[]>();
  for (const p of projects) {
    // un genitore che non c'è (cancellato, o non ancora arrivato dal sync) vale come nessuno
    const parent = p.parentId && ids.has(p.parentId) && p.parentId !== p.id ? p.parentId : null;
    kids.set(parent, [...(kids.get(parent) ?? []), p]);
  }
  const out: { project: T; depth: number }[] = [];
  const seen = new Set<string>();
  const walk = (parent: string | null, depth: number) => {
    const list = (kids.get(parent) ?? []).toSorted(
      (a, b) => Number(!!a.archived) - Number(!!b.archived) || byName(a.name, b.name),
    );
    for (const p of list) {
      if (seen.has(p.id)) continue;
      seen.add(p.id);
      out.push({ project: p, depth });
      walk(p.id, depth + 1);
    }
  };
  walk(null, 0);
  // un giro (che solo un sync andato storto lascerebbe) non sparisce: in fondo, al primo livello
  for (const p of projects) if (!seen.has(p.id)) out.push({ project: p, depth: 0 });
  return out;
}

/** Il progetto e tutti quelli che contiene, a ogni livello. */
export function projectBranch(id: string, projects: Node[]): Set<string> {
  const out = new Set([id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const p of projects) {
      if (p.parentId && out.has(p.parentId) && !out.has(p.id)) {
        out.add(p.id);
        grew = true;
      }
    }
  }
  return out;
}

/**
 * I progetti da offrire in un menu: nell'ordine dell'albero e con il nome completo, senza gli
 * archiviati (salvo `keep`, quello già scelto).
 */
export const projectOptions = (projects: Project[], keep?: string | null) =>
  projectTree(projects)
    .filter(({ project }) => project.id === keep || !archivedIn(project.id, projects))
    .map(({ project }) => ({ id: project.id, label: projectTitle(project.id, projects) }));

/**
 * I gruppi di una persona, dati quelli in cui è stata messa: chi è in «Leit» è anche in «AETD» e
 * in «EOC» che lo contengono, quindi restano solo i più interni (`EOC › AETD › Leit` li dice tutti).
 */
export function innermostGroups(direct: Group[], groups: Group[]): Group[] {
  const above = new Set(
    direct.flatMap((g) =>
      projectPath(g.id, groups)
        .slice(0, -1)
        .map((a) => a.id),
    ),
  );
  return direct.filter((g) => !above.has(g.id));
}

/** Il nome di un gruppo con quelli sopra, senza quelli già detti (`skip`): `AETD › Leit`. */
export const groupLabel = (id: string, groups: Group[], skip: Set<string> = new Set()) =>
  projectPath(id, groups)
    .filter((g) => !skip.has(g.id))
    .map((g) => g.name)
    .join(PATH_SEPARATOR);

/** I gruppi da offrire in un menu: nell'ordine dell'albero e con il nome completo. */
export const groupOptions = (groups: Group[]) =>
  projectTree(groups).map(({ project }) => ({ id: project.id, label: projectTitle(project.id, groups) }));

/** I livelli di un tag scritto con `/`: `progetto/bizcard` → `progetto`, `progetto/bizcard`. */
export function tagLevels(tag: string): string[] {
  const parts = tag.split("/").filter(Boolean);
  return parts.map((_, i) => parts.slice(0, i + 1).join("/"));
}
