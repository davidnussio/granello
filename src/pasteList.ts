import type { ImportedPerson } from "./types";

/** Un indirizzo email dentro un testo. */
const EMAIL_IN = /[^\s<>()[\],;"']+@[^\s<>()[\],;"']+\.[^\s<>()[\],;"']+/g;
/** Un destinatario come lo copia un programma di posta: `Nome <email>` o `"Rossi, Mario" <email>`. */
const RECIPIENT = /(?:"([^"]*)"|([^<>;,"]*?))\s*<([^<>\s]+@[^<>\s]+)>/g;
/** Le intestazioni di colonna di un foglio di calcolo: una prima riga così non è una persona. */
const HEADER =
  /^(nome|cognome|name|first name|last name|surname|full name|nome completo|e-?mail|email address|indirizzo( email)?|ruolo|role|gruppo|group)$/i;

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Il nome dalla parte prima della @: «marco.bianchi» → «Marco Bianchi». */
const fromEmail = (email: string) =>
  email
    .split("@")[0]
    .split(/[._-]+/)
    .filter(Boolean)
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
    .join(" ");

/**
 * Le persone di un elenco incollato:
 * - i destinatari di un'email come li copiano Outlook, Mail o Gmail, anche tutti su una riga
 *   (`Rossi Mario <mario.rossi@…>; Bianchi Paolo <…>`, separati da `;` o `,`);
 * - le righe di un foglio di calcolo (nome ed email in colonne), senza la riga di intestazione;
 * - un nome per riga, anche con l'email accanto (`Mario Rossi mario@…`, `Mario Rossi (mario@…)`);
 * - solo indirizzi, uno dopo l'altro: il nome viene dalla parte prima della @.
 *
 * «Rossi, Mario» senza email resta un nome solo.
 */
export function parseList(text: string): ImportedPerson[] {
  const out: ImportedPerson[] = [];
  const add = (raw: string, email: string | null) => {
    let name = raw
      .replace(/[()[\]<>]/g, " ")
      .replace(/^[\s,;"']+|[\s,;"']+$/g, "")
      .replace(/\s+/g, " ")
      .trim();
    if (!name && email) name = fromEmail(email);
    name = name.slice(0, 80);
    if (!name) return;
    // lo stesso nome con un'altra email è un omonimo, non un doppione
    const twin = out.find((p) => same(p.name, name) && (!p.email || !email || same(p.email, email)));
    if (!twin) out.push({ name, email, known: false });
    else if (!twin.email && email) twin.email = email;
  };
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  lines.forEach((line, index) => {
    const cells = line
      .split(/\t|;|,/)
      .map((c) => c.trim())
      .filter(Boolean);
    if (index === 0 && cells.length > 0 && cells.every((c) => HEADER.test(c))) return;
    // una riga di un foglio di calcolo: le colonne sono separate da tabulazioni
    if (line.includes("\t")) {
      const email = cells.map((c) => c.match(EMAIL_IN)?.[0]).find(Boolean) ?? null;
      add(cells.find((c) => !c.includes("@")) ?? "", email);
      return;
    }
    const recipients = [...line.matchAll(RECIPIENT)];
    if (recipients.length) {
      for (const [, quoted, plain, email] of recipients) add(quoted ?? plain ?? "", email.trim());
      // e gli indirizzi senza nome in mezzo agli altri
      for (const email of line.replace(RECIPIENT, ";").match(EMAIL_IN) ?? []) add("", email);
      return;
    }
    const emails = line.match(EMAIL_IN) ?? [];
    if (emails.length === 0) {
      // solo nomi: si separano al punto e virgola, la virgola resta («Rossi, Mario»)
      for (const part of line.split(";")) add(part, null);
      return;
    }
    if (emails.length === 1) {
      add(line.replace(emails[0], " "), emails[0]);
      return;
    }
    // più indirizzi su una riga: uno per pezzo, con il nome che c'è nello stesso pezzo
    const pieces = line.split(/[;,]/);
    if (pieces.every((p) => (p.match(EMAIL_IN) ?? []).length <= 1)) {
      for (const piece of pieces) {
        const email = piece.match(EMAIL_IN)?.[0] ?? null;
        if (email) add(piece.replace(email, " "), email);
        else if (piece.trim()) add(piece, null);
      }
    } else for (const email of emails) add("", email);
  });
  return out;
}
