import type { ImportedPerson, Person } from "./types";

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/**
 * Chi è in rubrica una persona incollata o importata, come nel backend (`canonical_one`): prima
 * dall'email; poi dal nome, ma non se la persona in rubrica ha un'altra email (è un omonimo, che
 * diventa «Marco Rossi (2)», da rinominare); poi da un altro nome, solo se è di una persona sola.
 * Ritorna la persona trovata (se c'è) e il nome con cui la nuova entra.
 */
export function resolvePerson(p: ImportedPerson, all: Person[]): { person?: Person; name: string } {
  const email = p.email?.trim();
  const byEmail = email ? all.find((x) => x.email && same(x.email, email)) : undefined;
  if (byEmail) return { person: byEmail, name: byEmail.name };
  const byName = all.find((x) => same(x.name, p.name));
  if (byName) {
    if (email && byName.email && !same(byName.email, email)) {
      let n = 2;
      while (all.some((x) => same(x.name, `${p.name} (${n})`))) n++;
      return { name: `${p.name} (${n})` };
    }
    return { person: byName, name: byName.name };
  }
  const byAlias = all.filter((x) => x.aliases.some((a) => same(a, p.name)));
  if (byAlias.length === 1) return { person: byAlias[0], name: byAlias[0].name };
  return { name: p.name };
}

/**
 * `resolvePerson` per una lista intera, come fa il backend all'import: chi viene prima nella
 * lista conta per chi viene dopo. Due omonimi nuovi con email diverse diventano «(2)» e «(3)»,
 * e chi riceve un'email la ha anche per le righe successive.
 */
export function resolvePeople(list: ImportedPerson[], all: Person[]): { person?: Person; name: string }[] {
  const known = all.map((x) => ({ ...x }));
  const original = new Map(known.map((copy, i) => [copy, all[i]]));
  return list.map((p) => {
    const { person, name } = resolvePerson(p, known);
    const email = p.email?.trim() || null;
    if (person) {
      if (!person.email && email) person.email = email;
    } else if (!known.some((x) => same(x.name, name))) {
      known.push({ id: -1, name, email, role: "", aliases: [], meetings: 0, lastMeetingAt: null });
    }
    // chi è entrato con una riga di prima è comunque nuovo
    return { person: person && original.get(person), name };
  });
}
