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
