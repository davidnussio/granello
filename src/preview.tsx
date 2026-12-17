// Anteprima dell'interfaccia nel browser, senza backend Tauri: i comandi rispondono
// con i meeting di esempio generati dal database vero (`pnpm preview`, vedi
// src-tauri/src/preview.rs). Serve per provare le modifiche all'interfaccia e per le
// schermate della vetrina. Non entra nella build dell'app.
//
// Parametri: ?lang=it|en, ?rec (il primo meeting è in registrazione), ?moment=before|series|none|
// live|after (la scheda «Adesso» della Home in quel momento della giornata)
import { mockConvertFileSrc, mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

interface Fixtures {
  settings: Record<string, unknown>;
  meetings: unknown[];
  details: Record<string, unknown>;
  tags: unknown[];
  people: unknown[];
  projects: unknown[];
  groups: unknown[];
  suggestedGroups: {
    name: string;
    members: string[];
    meetings: number;
    recurring: boolean;
    meetingIds: string[];
  }[];
  items: unknown[];
  templates: unknown[];
  demoCount: number;
  whisperModels: { name: string; downloaded: boolean }[];
}

const params = new URLSearchParams(location.search);
const lang = params.get("lang") === "en" ? "en" : "it";

const response = await fetch(`/preview/fixtures/${lang}.json`);
if (!response.ok) {
  document.body.textContent = "Dati dell'anteprima mancanti: lancia `pnpm preview`.";
  throw new Error("fixtures");
}
const data = (await response.json()) as Fixtures;

// per le schermate (?shots) i meeting di esempio non mostrano il tag #faker
const strip = (tags: string[]) => tags.filter((tag) => tag !== "faker");
if (params.has("shots")) {
  for (const m of data.meetings as { tags: string[] }[]) m.tags = strip(m.tags);
  for (const d of Object.values(data.details) as { meeting: { tags: string[] } }[]) {
    d.meeting.tags = strip(d.meeting.tags);
  }
  data.tags = (data.tags as { name: string }[]).filter((t) => t.name !== "faker");
}

// ?crowd: righe di partecipanti lunghe. Nella prima nota un team di 40 persone (due assenti) e
// tre esterni, nella seconda 30 partecipanti senza gruppo. Nomi inventati, solo in anteprima.
if (params.has("crowd")) {
  const first = ["Aldo", "Bruna", "Carlo", "Dora", "Ezio", "Flavia", "Gino", "Ilaria"];
  const last = ["Testa", "Ronchi", "Fumagalli", "Bassi", "Cattaneo", "Lurati", "Pedrazzi"];
  const names = last.flatMap((l) => first.map((f) => `${f} ${l}`));
  const team = names.slice(0, 40);
  data.groups.push({
    id: "azienda/sviluppo",
    name: lang === "en" ? "Engineering" : "Sviluppo",
    color: "",
    description: "",
    parentId: "azienda",
    kind: "team",
    members: team,
    emails: [],
    meetings: 0,
    lastMeetingAt: null,
  });
  const set = (index: number, attendees: string[], groupIds: string[]) => {
    const id = (data.meetings as { id: string }[])[index].id;
    const detail = data.details[id] as { meeting: { attendees: string[]; groupIds: string[] } };
    detail.meeting.attendees = attendees;
    detail.meeting.groupIds = groupIds;
    data.meetings = (data.meetings as { id: string }[]).map((m) =>
      m.id === id ? { ...m, attendees, groupIds } : m,
    );
  };
  set(0, [...team.slice(2), "Marco Bianchi", "Paolo Greco", "Elena Rossi"], ["azienda/sviluppo"]);
  set(1, names.slice(26, 56), []);
}

// il modello consigliato risulta scaricato, così la Home non segnala passi mancanti
const whisperModels = data.whisperModels.map((m, i) => ({ ...m, downloaded: i === 0 || m.downloaded }));
if (whisperModels.length) data.settings.whisperModel = whisperModels[0].name;

// due eventi inventati in calendario per oggi
// per le schermate gli eventi sono domani: la Home li mostra a qualunque ora si scatti
const hour = (h: number) => {
  const d = new Date();
  if (params.has("shots") || params.has("moment")) d.setDate(d.getDate() + 1);
  d.setHours(h, 0, 0, 0);
  return d.getTime();
};
const events =
  lang === "it"
    ? [
        { title: "Revisione del preventivo", attendees: ["Giulia Ferri", "Marco Bianchi"], h: 15 },
        { title: "Allineamento settimanale", attendees: ["Elena Rossi"], h: 17 },
      ]
    : [
        { title: "Quote review", attendees: ["Giulia Ferri", "Marco Bianchi"], h: 15 },
        { title: "Weekly sync", attendees: ["Elena Rossi"], h: 17 },
      ];

// ?moment: una riunione vicina, in corso o appena finita, e una serie quotidiana senza note
const moment = params.get("moment");
const dismissed = new Set<string>();
// le azioni di Elena compaiono nella Home come «Per te»
if (moment) data.settings.userName = "Elena Rossi";
const noteById = (id: string) =>
  (data.meetings as { id: string; title: string; createdAt: number }[]).find((m) => m.id === id)!;
function momentEvents() {
  if (!moment) return [];
  const it = lang === "it";
  const minute = 60_000;
  const now = Math.floor(Date.now() / minute) * minute;
  const [start, length] = { live: [-12, 60], after: [-64, 60] }[moment] ?? [30, 60];
  const [title, from, reason] = {
    series: [noteById("demo-one-on-one").title, "demo-one-on-one", "series"],
    none: [it ? "Assemblea di quartiere" : "Neighbourhood assembly", null, null],
  }[moment] ?? [it ? "Firma con Nord" : "Signing with Nord", "demo-rinnovo", "word"];
  const related = from && moment !== "after" ? noteById(from) : null;
  const base = { attendees: [] as string[], location: null, calendarId: "lavoro", meetingId: null };
  return [
    {
      ...base,
      id: "momento",
      title,
      start: now + start * minute,
      end: now + (start + length) * minute,
      meetingId: moment === "after" ? "demo-chiusura" : null,
      related: related &&
        !dismissed.has("momento") && {
          meetingId: related.id,
          title: related.title,
          createdAt: related.createdAt,
          reason,
          word: reason === "word" ? "Nord" : null,
          dismissKey: "momento",
        },
    },
    ...[1, 2, 3, 4].map((n) => ({
      ...base,
      id: `standup-${n}`,
      title: it ? "Standup del team" : "Team standup",
      start: new Date(new Date(now + n * 86_400_000).setHours(9, 0, 0, 0)).getTime(),
      end: new Date(new Date(now + n * 86_400_000).setHours(9, 15, 0, 0)).getTime(),
      quiet: true,
    })),
  ];
}

// registrazioni inventate (senza audio vero) per i primi due meeting: tre e una
const titled = data.meetings as { id: string; title: string; createdAt: number }[];
let recordings = [
  { of: 0, after: 0, durationMs: 129_000, bytes: 820_000, trimmed: true },
  { of: 0, after: 14, durationMs: 20_000, bytes: 130_000, trimmed: false },
  { of: 0, after: 16, durationMs: 12_000, bytes: 90_000, trimmed: false },
  { of: 1, after: 0, durationMs: 2_520_000, bytes: 15_400_000, trimmed: false },
]
  .filter((r) => titled[r.of])
  .map((r, i) => ({
    id: i + 1,
    meetingId: titled[r.of].id,
    meetingTitle: titled[r.of].title,
    path: `/anteprima/registrazione-${i + 1}.m4a`,
    startedAt: titled[r.of].createdAt + r.after * 60_000,
    durationMs: r.durationMs,
    bytes: r.bytes,
    trimmed: r.trimmed,
  }))
  .toReversed();
// una forma d'onda finta ma sempre uguale per la stessa registrazione
const fakeWave = (id: number) =>
  Array.from({ length: 160 }, (_, i) => {
    const speech = Math.sin(i / (5 + id)) * Math.sin(i / 2.3 + id) * Math.sin(i * 1.7 + id * 3);
    return Math.round(Math.abs(speech) ** 0.6 * 255 * (Math.sin(i / 23 + id) > -0.6 ? 1 : 0.05));
  });

// file inventati per Libreria → File: allegati dei primi meeting e file arrivati da un import
const day = 86_400_000;
let files = [
  { of: 0, name: lang === "it" ? "preventivo-v2.pdf" : "quote-v2.pdf", bytes: 248_000 },
  { of: 1, name: lang === "it" ? "schema-architettura.png" : "architecture-sketch.png", bytes: 412_000 },
  { of: 2, name: "roadmap.xlsx", bytes: 61_000 },
  {
    of: -1,
    name: lang === "it" ? "contratto-quadro-2024.pdf" : "framework-contract-2024.pdf",
    bytes: 1_300_000,
  },
  { of: -1, name: lang === "it" ? "verbale-assemblea.docx" : "general-meeting-minutes.docx", bytes: 38_000 },
]
  .filter((f) => f.of < 0 || titled[f.of])
  .map((f, i) => ({
    id: f.of < 0 ? `sciolto-${i}` : `${titled[f.of].id}:attachments/f${i}`,
    path: `attachments/f${i}.${f.name.split(".").pop()}`,
    name: f.name,
    bytes: f.bytes,
    meetingId: f.of < 0 ? null : titled[f.of].id,
    meetingTitle: f.of < 0 ? null : titled[f.of].title,
    folder: f.of < 0 ? (lang === "it" ? "Archivio" : "Archive") : null,
    at: f.of < 0 ? Date.now() - 3 * day : titled[f.of].createdAt,
    missing: false,
  }));
const importSummary = {
  obsidian: true,
  notes: 42,
  attachments: 17,
  loose: 2,
  projects:
    lang === "it"
      ? ["Clienti", "Clienti › Nord", "Personale", "Team"]
      : ["Clients", "Clients › Nord", "Personal", "Team"],
  already: 0,
  changed: [],
  missingLinks: 3,
  skipped: [
    {
      path: "Templates/",
      reason: lang === "it" ? "cartella dei template di Obsidian" : "Obsidian templates folder",
    },
    {
      path: lang === "it" ? "Mappe/progetto.canvas" : "Maps/project.canvas",
      reason: lang === "it" ? "canvas di Obsidian" : "Obsidian canvas",
    },
  ],
};
let imports: unknown[] = [];

// nell'anteprima c'è solo il vault principale; quelli aggiunti si perdono ricaricando
let vaults = [
  {
    id: "main",
    name: lang === "it" ? "Principale" : "Main",
    path: "/Users/anteprima/Library/Application Support/ch.dambox.granello",
    minPrivacy: "open",
    main: true,
    active: true,
    available: true,
    hiddenCalendars: [] as string[],
    heldBy: null as string | null,
  },
];

let sync = {
  available: true,
  blocked: null,
  dir: null as string | null,
  lastSync: null as number | null,
  devices: 0,
  pending: 0,
  conflicts: 0,
  error: null,
  peers: [] as unknown[],
  journal: [] as unknown[],
};
// ?sync: un sync già attivo, con qualche operazione nel registro
if (params.has("sync")) {
  // il sync si vede solo con le anteprime per sviluppatori accese
  data.settings.developerPreviews = true;
  const now = Date.now();
  const at = (min: number) => now - min * 60_000;
  const it = lang === "it";
  sync = {
    ...sync,
    dir: "/Users/esempio/Library/Mobile Documents/com~apple~CloudDocs/Granello",
    lastSync: now,
    devices: 2,
    peers: [
      { device: "9e3fa293a425", me: true, lastWrite: at(2), files: 130, read: 130, waiting: null },
      {
        device: "25a1f08b2f17",
        me: false,
        lastWrite: at(60 * 26),
        files: 3261,
        read: 3258,
        waiting: params.get("sync") === "attesa" ? { seq: 3259, why: "manca", since: at(95) } : null,
      },
    ],
    journal: [
      {
        at: at(0),
        kind: "received",
        device: "25a1f08b2f17",
        entity: "meeting",
        label: it ? "Standup del lunedì" : "Monday standup",
        fields: ["notes_md"],
        outcome: "applied",
      },
      {
        at: at(1),
        kind: "file-received",
        device: null,
        entity: "file",
        label: "b75810ae389d49f58690ead48e9b9777.png",
        fields: [],
        outcome: "ok",
      },
      {
        at: at(2),
        kind: "sent",
        device: null,
        entity: "group",
        label: "Team Mobile",
        fields: ["members"],
        outcome: "changed",
      },
      {
        at: at(3),
        kind: "received",
        device: "25a1f08b2f17",
        entity: "chat",
        label: "global",
        fields: [],
        outcome: "new",
      },
      {
        at: at(4),
        kind: "orphan",
        device: null,
        entity: "meeting",
        label: it ? "Retro di novembre" : "November retro",
        fields: [],
        outcome: "removed",
      },
      {
        at: at(5),
        kind: "received",
        device: "25a1f08b2f17",
        entity: "person",
        label: "Elena Rossi",
        fields: ["role"],
        outcome: "older",
      },
      {
        at: at(8),
        kind: "received",
        device: "25a1f08b2f17",
        entity: "meeting",
        label: it ? "Rinnovo contratto Nord 2027" : "Nord contract renewal 2027",
        fields: ["title"],
        outcome: "already",
      },
    ],
  };
}

interface PreviewPerson {
  id: number;
  name: string;
  email: string | null;
  role: string;
  aliases: string[];
  meetings: number;
  lastMeetingAt: number | null;
}

/** Come in backend: minuscolo, senza accenti né punteggiatura, parole in ordine. */
const nameKey = (name: string) =>
  name
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim()
    .split(" ")
    .toSorted()
    .join(" ");

/** «E. Rossi» e «Elena Rossi». */
function initialOf(short: string, long: string) {
  const s = nameKey(short).split(" ");
  const l = nameKey(long).split(" ");
  if (s.length !== 2 || l.length !== 2) return false;
  const [initial, surname] = s[0].length === 1 ? [s[0], s[1]] : s[1].length === 1 ? [s[1], s[0]] : ["", ""];
  return (
    !!initial &&
    surname.length > 1 &&
    l.includes(surname) &&
    l.some((w) => w !== surname && w.startsWith(initial))
  );
}

/** Altri nomi puliti, senza doppioni e senza il nome stesso. */
const cleanAliases = (list: string[], name: string) => [
  ...new Map(
    list
      .map((a) => a.trim())
      .filter((a) => a && a.toLowerCase() !== name.toLowerCase())
      .map((a) => [a.toLowerCase(), a]),
  ).values(),
];
const people = () => data.people as PreviewPerson[];

interface PreviewGroup {
  id: string;
  name: string;
  color: string;
  description: string;
  parentId: string | null;
  kind: "team" | "audience";
  members: string[];
  emails: string[];
  meetings: number;
  lastMeetingAt: number | null;
}
const groups = () => data.groups as PreviewGroup[];
/** Se il gruppo `id` sta dentro `parent`, a qualunque livello. */
const projectIn = (id: string, parent: string): boolean => {
  const g = groups().find((x) => x.id === id);
  return !!g?.parentId && (g.parentId === parent || projectIn(g.parentId, parent));
};
/** I gruppi come li dà il backend: con tutti i membri, anche quelli dei gruppi dentro. */
const withAll = () =>
  groups().map((g) => {
    const branch = new Set([g.id]);
    for (let grew = true; grew;) {
      grew = false;
      for (const x of groups())
        if (x.parentId && branch.has(x.parentId) && !branch.has(x.id)) {
          branch.add(x.id);
          grew = true;
        }
    }
    const all: string[] = [];
    for (const x of groups().filter((y) => branch.has(y.id)))
      for (const m of x.members) if (!all.some((a) => a.toLowerCase() === m.toLowerCase())) all.push(m);
    return { ...g, allMembers: all };
  });
const groupOut = (id: string) => withAll().find((g) => g.id === id);
/** Un insieme di persone, per confrontarlo con un altro. */
const key = (list: string[]) =>
  list
    .map((m) => m.toLowerCase())
    .toSorted()
    .join("\u0000");
const byName = (x: { name: string }, y: { name: string }) => x.name.localeCompare(y.name);

/** Un nome cambiato (o tolto, `to` = null) nella rubrica arriva tra i membri dei gruppi. */
function renameMember(from: string, to: string | null) {
  for (const g of groups()) {
    const list = g.members.flatMap((x) => (x.toLowerCase() === from.toLowerCase() ? (to ? [to] : []) : [x]));
    g.members = [...new Set(list)];
  }
}

/** Le persone che entrano in un gruppo entrano anche in rubrica. */
function addPeopleNamed(names: string[]) {
  for (const name of names) {
    if (people().some((p) => p.name.toLowerCase() === name.toLowerCase())) continue;
    const id = Math.max(0, ...people().map((p) => p.id)) + 1;
    data.people = [
      ...people(),
      { id, name, email: null, role: "", aliases: [], meetings: 0, lastMeetingAt: null },
    ].toSorted(byName);
  }
}

/** Le note che usano un gruppo, contate di nuovo dopo una modifica. */
function recountGroups() {
  const metas = data.meetings as { groupIds: string[]; createdAt: number }[];
  data.groups = groups().map((g) => {
    const used = metas.filter((m) => m.groupIds.includes(g.id));
    return {
      ...g,
      meetings: used.length,
      lastMeetingAt: used.length ? Math.max(...used.map((m) => m.createdAt)) : null,
    };
  });
}
let contactsAccess = "notDetermined";

/** Un nome cambiato nella rubrica arriva tra i partecipanti dei meeting. */
function renameAttendee(from: string, to: string) {
  const fix = (m: { attendees: string[] }) => {
    m.attendees = [...new Set(m.attendees.map((x) => (x.toLowerCase() === from.toLowerCase() ? to : x)))];
  };
  (data.meetings as { attendees: string[] }[]).forEach(fix);
  for (const d of Object.values(data.details) as { meeting: { attendees: string[] } }[]) fix(d.meeting);
  data.meetings = [...data.meetings];
}

// Le note AI si generano per finta: il testo arriva a pezzi in qualche secondo, per provare
// l'interfaccia durante la generazione (per esempio aprire un'altra nota e tornare)
const cancelled = new Set<string>();
async function fakeEnhance(meetingId: string, streamId: string) {
  const text =
    lang === "it"
      ? "## Riassunto\n\nNote generate per finta nell'anteprima.\n\n## Prossimi passi\n\n- [ ] Verificare l'interfaccia"
      : "## Summary\n\nNotes generated for show in the preview.\n\n## Next steps\n\n- [ ] Check the interface";
  const words = text.split(/(?<= )/);
  for (const word of words) {
    await new Promise((resolve) => setTimeout(resolve, 6000 / words.length));
    if (cancelled.delete(streamId)) throw lang === "it" ? "Generazione interrotta" : "Generation stopped";
    await emit("llm-delta", { streamId, delta: word });
  }
  (data.details[meetingId] as { meeting: { enhancedMd: string | null } }).meeting.enhancedMd = text;
  return text;
}

// L'assistente di scrittura per finta: una tabella se la si chiede, altrimenti il testo
// incollato torna come elenco ordinato. Basta per provare il registro, l'inserimento e «Annulla».
// le conversazioni dell'assistente, in memoria come nell'app (scope = id della nota)
const chats = new Map<
  string,
  { id: number; scope: string; role: string; content: string; createdAt: number }[]
>();
let chatId = 1;
function addChat(scope: string, role: string, content: string) {
  const list = chats.get(scope) ?? [];
  list.push({ id: chatId++, scope, role, content, createdAt: Date.now() });
  chats.set(scope, list);
}

async function fakeWrite(
  request: { meetingId: string; instruction: string; selection: string | null },
  streamId: string,
) {
  const ask = request.instruction;
  let text: string;
  let action = request.selection ? "replace" : "insert";
  const table = ask.match(/(\d+)\s*(?:righe|rows).*?(\d+)\s*(?:colonne|columns)(?:.*?:\s*(.+))?/i);
  if (table) {
    const rows = Number(table[1]);
    const cols = Number(table[2]);
    const titles = (table[3] ?? "").split(/,\s*/).filter(Boolean);
    const head = Array.from({ length: cols }, (_, i) => titles[i]?.trim() || `${i + 1}`);
    text = [
      `| ${head.join(" | ")} |`,
      `| ${head.map(() => "---").join(" | ")} |`,
      ...Array.from({ length: rows }, () => `| ${head.map(() => " ").join(" | ")} |`),
    ].join("\n");
  } else if (
    /\?\s*$|^(come|perché|quanto|cosa|chi|scrivi una email|how|why|what|who|write a follow)/i.test(ask)
  ) {
    action = "reply";
    text =
      lang === "it"
        ? "**8 persone × 1,5 h × CHF 65 ≈ CHF 780.** Nell'anteprima rispondo sempre così."
        : "**8 people × 1.5 h × CHF 65 ≈ CHF 780.** In the preview I always answer like this.";
  } else {
    const lines = (request.selection ?? ask)
      .split(/[\n.;]+/)
      .map((l) => l.trim())
      .filter(Boolean);
    text = `### ${lang === "it" ? "Appunti" : "Notes"}\n\n${lines
      .map((l) => `- ${l[0].toUpperCase()}${l.slice(1)}`)
      .join("\n")}`;
  }
  const chunks = `[[${action.toUpperCase()}]]\n${text}`.split(/(?<=[ \n])/);
  for (const chunk of chunks) {
    await new Promise((resolve) => setTimeout(resolve, 2500 / chunks.length));
    if (cancelled.delete(streamId)) throw lang === "it" ? "Generazione annullata" : "Generation cancelled";
    await emit("llm-delta", { streamId, delta: chunk });
  }
  addChat(request.meetingId, "user", ask);
  addChat(request.meetingId, "assistant", action === "reply" ? text : `[[${action.toUpperCase()}]]\n${text}`);
  return { action, text };
}

// la chat su tutte le note per finta: la risposta arriva a pezzi come quella vera, sempre la
// stessa, con un titolo in cima per provare «Salva come nota»
async function fakeChat(scope: string, question: string, streamId: string) {
  const text =
    lang === "it"
      ? "# Temi ricorrenti negli standup\n\n- **Rilascio**: le date tornano in quasi ogni incontro.\n- **Test**: chi li scrive resta da decidere.\n\nNell'anteprima rispondo sempre così."
      : "# Recurring topics in the standups\n\n- **Release**: the dates come back in almost every meeting.\n- **Tests**: who writes them is still open.\n\nIn the preview I always answer like this.";
  addChat(scope, "user", question);
  const chunks = text.split(/(?<=[ \n])/);
  for (const chunk of chunks) {
    await new Promise((resolve) => setTimeout(resolve, 1500 / chunks.length));
    if (cancelled.delete(streamId)) throw lang === "it" ? "Generazione annullata" : "Generation cancelled";
    await emit("llm-delta", { streamId, delta: chunk });
  }
  addChat(scope, "assistant", text);
  return chats.get(scope)?.at(-1);
}

// una risposta salvata diventa una nota in memoria: compare nella barra laterale e si apre
function saveChatAnswer(id: number) {
  const answer = chats.get("global")?.find((m) => m.id === id && m.role === "assistant");
  if (!answer) throw lang === "it" ? "Questa risposta non c'è più" : "This answer no longer exists";
  const [first, ...rest] = answer.content.split("\n");
  const heading = /^#{1,6} (.+)/.exec(first);
  const title = heading ? heading[1].trim() : lang === "it" ? "Risposta della chat" : "Chat answer";
  const now = Date.now();
  const meeting = {
    id: `anteprima-chat-${id}-${now}`,
    title,
    createdAt: now,
    startedAt: null,
    endedAt: null,
    calendarEventId: null,
    attendees: [],
    groupIds: [],
    tags: [],
    projectId: null,
    pinnedAt: null,
    templateId: null,
    notesMd: (heading ? rest.join("\n") : answer.content).trim(),
    enhancedMd: null,
    privacy: "open",
    updatedAt: now,
  };
  data.meetings.unshift({ ...meeting, hasEnhanced: false, snippet: null });
  data.details[meeting.id] = { meeting, segments: [] };
  return meeting;
}

// la dettatura per finta: a ogni richiesta una frase in più, come se si parlasse
const spoken =
  lang === "it"
    ? [
        "Il cliente conferma il rinnovo per due anni.",
        "Serve il contratto entro venerdì.",
        "Marco prepara la bozza.",
      ]
    : ["The client confirms the two-year renewal.", "We need the contract by Friday.", "Marco drafts it."];
let spokenAt = 0;
let takes = 0;

const cloud = { connected: false, cancel: () => {} };
const cloudStatus = () => ({
  providerId: "granello-cloud",
  connected: cloud.connected,
  email: cloud.connected ? "anna@example.com" : "",
  credits: cloud.connected ? 960 : 0,
  defaults: cloud.connected
    ? { notes: "anthropic/claude-haiku-5.5", chat: "anthropic/claude-haiku-5.5" }
    : null,
});

const images = new Map<string, string>();
function addImage(ext: string, url: string, name: string) {
  const path = `attachments/anteprima${Date.now()}.${ext}`;
  images.set(path, url);
  return { path, name, size: url.length };
}
/** Uno schermo finto: una slide in una finestra, con numeri inventati. */
function fakeScreen() {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [2560, 1440];
  const ctx = canvas.getContext("2d")!;
  const box = (color: string, x: number, y: number, w: number, h: number) => {
    ctx.fillStyle = color;
    ctx.fillRect(x, y, w, h);
  };
  box("#34506b", 0, 0, 2560, 1440);
  box("#ffffff", 320, 180, 1920, 1080);
  ctx.fillStyle = "#222222";
  ctx.font = "bold 84px sans-serif";
  ctx.fillText(lang === "en" ? "Nord contract: 2027 plan" : "Contratto Nord: piano 2027", 440, 360);
  ctx.font = "52px sans-serif";
  const lines = lang === "en" ? ["Renewal in March", "Price +4%"] : ["Rinnovo a marzo", "Prezzo +4%"];
  lines.forEach((line, i) => ctx.fillText(line, 440, 520 + i * 110));
  [300, 420, 380, 520].forEach((h, i) => box("#3f7fbf", 1400 + i * 180, 1140 - h, 120, h));
  return canvas.toDataURL("image/png");
}

const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
  enhance_notes: (a) => fakeEnhance(a.meetingId as string, a.streamId as string),
  dictation_start: () => {
    spokenAt = 0;
    takes = 0;
    return null;
  },
  // una frase ogni due richieste: tra una e l'altra si sta ancora parlando
  dictation_take: () => (++takes % 2 === 0 && spokenAt < spoken.length - 1 ? spoken[spokenAt++] : ""),
  dictation_stop: (a) => (a.discard ? "" : (spoken[spokenAt++] ?? "")),
  write_notes: (a) =>
    fakeWrite(
      a.request as { meetingId: string; instruction: string; selection: string | null },
      a.streamId as string,
    ),
  chat: (a) => fakeChat(a.scope as string, a.question as string, a.streamId as string),
  save_chat_answer: (a) => saveChatAnswer(a.id as number),
  clear_chat: (a) => {
    chats.delete(a.scope as string);
    return null;
  },
  cancel_stream: (a) => {
    cancelled.add(a.streamId as string);
    return null;
  },
  // la ricerca dell'anteprima guarda solo titolo e tag, ma filtra davvero. Come quella vera
  // mette prima i più pertinenti (qui: chi ha la parola nel titolo), non i più recenti
  list_meetings: (a) => {
    const q = String(a.query ?? "")
      .trim()
      .toLowerCase();
    if (!q) return data.meetings;
    const inTitle = (m: { title: string }) => m.title.toLowerCase().includes(q);
    return (data.meetings as { title: string; tags: string[] }[])
      .filter((m) => inTitle(m) || m.tags.some((tag) => tag.includes(q)))
      .toSorted((x, y) => Number(inTitle(y)) - Number(inTitle(x)))
      .map((m) => ({ ...m, snippet: `«${m.title}»` }));
  },
  // le immagini della nota vivono in memoria; la schermata è una slide inventata
  // con ?displays=1 uno schermo solo, quindi nessun menu
  list_displays: () =>
    [lang === "en" ? "Built-in Display" : "Schermo integrato", "Monitor 27″"]
      .slice(0, Number(params.get("displays") ?? 2))
      .map((name, i) => ({ key: `anteprima-${i}`, name })),
  capture_screenshot: () => addImage("png", fakeScreen(), lang === "en" ? "Screenshot" : "Schermata"),
  save_attachment: (a) => {
    const jpeg = String(a.name).endsWith(".jpg");
    return addImage(
      jpeg ? "jpg" : "png",
      `data:image/${jpeg ? "jpeg" : "png"};base64,${a.data as string}`,
      a.name as string,
    );
  },
  read_attachment: (a) => images.get(a.path as string) ?? Promise.reject(new Error("missing")),
  discard_attachment: (a) => images.delete(a.path as string),
  get_meeting: (a) => data.details[a.id as string],
  list_tags: () => data.tags,
  list_people: () => data.people,
  list_projects: () => data.projects,
  // i gruppi si scrivono davvero, in memoria, come i progetti
  list_groups: () => withAll(),
  save_group: (a) => {
    const name = String(a.name).trim();
    if (groups().some((g) => g.id !== a.id && g.name.toLowerCase() === name.toLowerCase()))
      throw new Error(`Esiste già un gruppo con il nome «${name}». Scegline un altro.`);
    const before = groups().find((g) => g.id === a.id);
    const saved: PreviewGroup = {
      id: (a.id as string) || `anteprima-gruppo-${Date.now()}`,
      name,
      color: String(a.color ?? ""),
      description: String(a.description ?? ""),
      parentId: (a.parentId as string | null) || null,
      kind: a.kind === "audience" ? "audience" : "team",
      members: a.members as string[],
      emails: (a.emails as string[] | undefined) ?? before?.emails ?? [],
      meetings: before?.meetings ?? 0,
      lastMeetingAt: before?.lastMeetingAt ?? null,
    };
    addPeopleNamed(saved.members);
    data.groups = [...groups().filter((g) => g.id !== saved.id), saved].toSorted(byName);
    return groupOut(saved.id);
  },
  change_group_members: (a) => {
    const g = groups().find((x) => x.id === a.id)!;
    const remove = (a.remove as string[]).map((x) => x.toLowerCase());
    const kept = g.members.filter((m) => !remove.includes(m.toLowerCase()));
    const add = (a.add as string[]).filter((n) => !kept.some((m) => m.toLowerCase() === n.toLowerCase()));
    addPeopleNamed(add);
    const saved = { ...g, members: [...kept, ...add] };
    data.groups = groups().map((x) => (x.id === g.id ? saved : x));
    // come il backend: chi esce da un gruppo esce anche da quelli dentro
    if (remove.length) {
      const inner = new Set(
        withAll()
          .filter((x) => x.id !== g.id && projectIn(x.id, g.id))
          .map((x) => x.id),
      );
      data.groups = groups().map((x) =>
        inner.has(x.id) ? { ...x, members: x.members.filter((m) => !remove.includes(m.toLowerCase())) } : x,
      );
    }
    return groupOut(g.id);
  },
  delete_group: (a) => {
    const gone = groups().find((g) => g.id === a.id);
    data.groups = groups()
      .filter((g) => g.id !== a.id)
      .map((g) => (g.parentId === a.id ? { ...g, parentId: gone?.parentId ?? null } : g));
    const clear = (m: { groupIds: string[] }) => {
      m.groupIds = m.groupIds.filter((id) => id !== a.id);
    };
    (data.meetings as { groupIds: string[] }[]).forEach(clear);
    for (const d of Object.values(data.details) as { meeting: { groupIds: string[] } }[]) clear(d.meeting);
    data.meetings = [...data.meetings];
    return withAll();
  },
  // partecipanti, gruppi e tag di una nota cambiano davvero, in memoria
  update_meeting_meta: (a) => {
    const detail = data.details[a.id as string] as {
      meeting: { id: string; attendees: string[]; groupIds: string[]; tags: string[] };
    };
    const m = detail.meeting;
    if (a.attendees) {
      m.attendees = a.attendees as string[];
      addPeopleNamed(m.attendees);
    }
    if (a.groupIds) m.groupIds = a.groupIds as string[];
    if (a.tags) m.tags = a.tags as string[];
    data.meetings = (data.meetings as { id: string }[]).map((x) =>
      x.id === m.id ? { ...x, attendees: m.attendees, groupIds: m.groupIds, tags: m.tags } : x,
    );
    recountGroups();
    return m;
  },
  list_items: () => data.items,
  set_action_done: (a) => {
    data.items = (data.items as { id: string }[]).map((i) => (i.id === a.id ? { ...i, done: a.done } : i));
    return null;
  },
  print_window: () => window.print(),
  // l'unica scrittura che l'anteprima esegue davvero: serve a provare i tag su più meeting
  tag_meetings: (a) => {
    const ids = a.ids as string[];
    const retag = (m: { id: string; tags: string[] }) => {
      if (!ids.includes(m.id)) return;
      const kept = m.tags.filter((tag) => !(a.remove as string[]).includes(tag));
      m.tags = [...kept, ...(a.add as string[]).filter((tag) => !kept.includes(tag))];
    };
    (data.meetings as { id: string; tags: string[] }[]).forEach(retag);
    for (const d of Object.values(data.details) as { meeting: { id: string; tags: string[] } }[])
      retag(d.meeting);
    data.meetings = [...data.meetings];
    return null;
  },
  // anche i progetti si scrivono davvero, in memoria: serve a provare la finestra e gli spostamenti
  save_project: (a) => {
    const all = data.projects as { id: string; name: string; archived: boolean; parentId: string | null }[];
    const name = String(a.name).trim();
    if (all.some((p) => p.id !== a.id && p.name.toLowerCase() === name.toLowerCase()))
      throw new Error(`Esiste già un progetto con il nome «${name}». Scegline un altro.`);
    const saved = {
      id: (a.id as string) || `anteprima-${Date.now()}`,
      name,
      color: a.color,
      description: a.description,
      archived: all.find((p) => p.id === a.id)?.archived ?? false,
      parentId: (a.parentId as string | null) ?? null,
    };
    data.projects = [...all.filter((p) => p.id !== saved.id), saved].toSorted((x, y) =>
      x.name.localeCompare(y.name),
    );
    return saved;
  },
  archive_project: (a) => {
    data.projects = (data.projects as { id: string }[]).map((p) =>
      p.id === a.id ? { ...p, archived: a.archived } : p,
    );
    return data.projects;
  },
  delete_project: (a) => {
    const all = data.projects as { id: string; parentId: string | null }[];
    const gone = all.find((p) => p.id === a.id);
    // i sotto-progetti salgono di un livello
    data.projects = all
      .filter((p) => p.id !== a.id)
      .map((p) => (p.parentId === a.id ? { ...p, parentId: gone?.parentId ?? null } : p));
    const clear = (m: { projectId: string | null }) => {
      if (m.projectId === a.id) m.projectId = null;
    };
    (data.meetings as { projectId: string | null }[]).forEach(clear);
    for (const d of Object.values(data.details) as { meeting: { projectId: string | null } }[])
      clear(d.meeting);
    data.meetings = [...data.meetings];
    return data.projects;
  },
  set_meetings_project: (a) => {
    const ids = a.ids as string[];
    const move = (m: { id: string; projectId: string | null }) => {
      if (ids.includes(m.id)) m.projectId = (a.projectId as string | null) ?? null;
    };
    (data.meetings as { id: string; projectId: string | null }[]).forEach(move);
    for (const d of Object.values(data.details) as { meeting: { id: string; projectId: string | null } }[])
      move(d.meeting);
    data.meetings = [...data.meetings];
    return null;
  },
  set_meetings_pinned: (a) => {
    const ids = a.ids as string[];
    const now = Date.now();
    const pin = (m: { id: string; pinnedAt: number | null }) => {
      if (!ids.includes(m.id)) return;
      if (!a.pinned) m.pinnedAt = null;
      else m.pinnedAt ??= now + ids.indexOf(m.id);
    };
    (data.meetings as { id: string; pinnedAt: number | null }[]).forEach(pin);
    for (const d of Object.values(data.details) as { meeting: { id: string; pinnedAt: number | null } }[])
      pin(d.meeting);
    data.meetings = [...data.meetings];
    return null;
  },
  // trascrizione: correzioni e parlanti cambiano davvero, così si provano dalla barra della selezione
  correct_transcript: (a) => {
    const segs = segmentsOf(a.meetingId as string);
    const wrong = (a.wrong as string).trim().replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const re = new RegExp(`(?<![\\p{L}\\p{N}])${wrong}(?![\\p{L}\\p{N}])`, "giu");
    for (const seg of segs) seg.text = seg.text.replace(re, a.right as string);
    if (a.remember) {
      const vocabulary = (data.settings.vocabulary as string[] | undefined) ?? [];
      data.settings = { ...data.settings, vocabulary: [...vocabulary, a.right as string] };
    }
    return [...segs];
  },
  assign_speaker: (a) => {
    const segs = segmentsOf(a.meetingId as string);
    for (const seg of segs) if ((a.ids as number[]).includes(seg.id)) seg.source = a.name as string;
    return [...segs];
  },
  save_settings: (a) => {
    data.settings = a.settings as Record<string, unknown>;
    return data.settings;
  },
  // rubrica: nomi e unioni cambiano davvero, così la pagina Persone si prova tutta
  delete_person: (a) => {
    const gone = people().find((p) => p.id === a.id);
    if (gone) renameMember(gone.name, null);
    data.people = people().filter((p) => p.id !== a.id);
    return null;
  },
  update_person: (a) => {
    const p = people().find((x) => x.id === a.id)!;
    const name = String(a.name).trim();
    if (people().some((x) => x.id !== p.id && x.name.toLowerCase() === name.toLowerCase()))
      throw new Error(`In rubrica c'è già «${name}»: per tenerne una sola usa Unisci.`);
    renameAttendee(p.name, name);
    renameMember(p.name, name);
    // il nome vecchio diventa uno degli altri nomi, come in backend
    const aliases = (a.aliases as string[] | undefined) ?? p.aliases ?? [];
    p.aliases = cleanAliases(p.name !== name ? [...aliases, p.name] : aliases, name);
    if (typeof a.role === "string") p.role = a.role.trim();
    p.name = name;
    p.email = (a.email as string | null) || null;
    return people();
  },
  merge_people: (a) => {
    const from = people().find((x) => x.id === a.from)!;
    const into = people().find((x) => x.id === a.into)!;
    renameAttendee(from.name, into.name);
    renameMember(from.name, into.name);
    into.meetings += from.meetings;
    into.email ??= from.email;
    into.role ||= from.role;
    into.aliases = cleanAliases([...(into.aliases ?? []), ...(from.aliases ?? []), from.name], into.name);
    into.lastMeetingAt = Math.max(into.lastMeetingAt ?? 0, from.lastMeetingAt ?? 0) || null;
    data.people = people().filter((x) => x.id !== from.id);
    return people();
  },
  contacts_access: () => contactsAccess,
  request_contacts_access: () => (contactsAccess = "authorized"),
  export_people: () => null,
  list_dismissals: () => [],
  dismiss: (a) => {
    for (const k of a.keys as string[]) dismissed.add(k);
    return null;
  },
  pick_vcard: () =>
    [
      ["Francesca Neri", "francesca.neri@example.ch"],
      ["Giorgio Testa", "giorgio@example.ch"],
      ["Elena Rossi", "elena.rossi@example.ch"],
      ["Studio Fontana", null],
    ].map(([name, email]) => ({
      name,
      email,
      known: people().some((p) => p.name.toLowerCase() === String(name).toLowerCase()),
    })),
  add_people: (a) => {
    for (const p of a.people as { name: string; email: string | null; role?: string; groups?: string[] }[]) {
      const known = people().find((x) => x.name.toLowerCase() === p.name.toLowerCase());
      if (known) {
        known.email ??= p.email;
        known.role ||= p.role ?? "";
      } else
        people().push({
          id: Date.now() + people().length,
          name: p.name,
          email: p.email,
          role: p.role ?? "",
          aliases: [],
          meetings: 0,
          lastMeetingAt: null,
        });
      // i gruppi della colonna Gruppo: si crea solo l'ultimo livello, che basta a provare la pagina
      for (const path of p.groups ?? []) {
        const leaf = path
          .split(/[/›>]/)
          .map((x) => x.trim())
          .filter(Boolean)
          .at(-1);
        if (!leaf) continue;
        let g = groups().find((x) => x.name.toLowerCase() === leaf.toLowerCase());
        if (!g) {
          g = {
            id: `anteprima-gruppo-${Date.now()}-${leaf}`,
            name: leaf,
            color: "",
            description: "",
            parentId: null,
            kind: "team",
            members: [],
            emails: [],
            meetings: 0,
            lastMeetingAt: null,
          };
          data.groups = [...groups(), g].toSorted(byName);
        }
        if (!g.members.some((m) => m.toLowerCase() === p.name.toLowerCase()))
          g.members = [...g.members, p.name];
      }
    }
    data.people = people().toSorted((x, y) => x.name.localeCompare(y.name));
    return people();
  },
  add_group_to_meetings: (a) => {
    const ids = a.meetingIds as string[];
    const add = (m: { id: string; groupIds: string[] }) => {
      if (ids.includes(m.id) && !m.groupIds.includes(a.id as string))
        m.groupIds = [...m.groupIds, a.id as string];
    };
    (data.meetings as { id: string; groupIds: string[] }[]).forEach(add);
    for (const d of Object.values(data.details) as { meeting: { id: string; groupIds: string[] } }[])
      add(d.meeting);
    data.meetings = [...data.meetings];
    recountGroups();
    return withAll();
  },
  // i gruppi proposti dal database vero; uno diventato un gruppo non si propone più
  suggested_groups: () => {
    const taken = new Set(groups().map((g) => key(g.members)));
    return data.suggestedGroups.filter((s) => !taken.has(key(s.members)));
  },
  // le coppie che sembrano la stessa persona, con le regole del backend
  possible_duplicates: () => {
    const list = people();
    const out: { keep: number; drop: number; reason: string }[] = [];
    list.forEach((a, i) =>
      list.slice(i + 1).forEach((b) => {
        const reason =
          a.email && b.email && a.email.toLowerCase() === b.email.toLowerCase()
            ? "email"
            : nameKey(a.name) === nameKey(b.name)
              ? "name"
              : initialOf(a.name, b.name) || initialOf(b.name, a.name)
                ? "initial"
                : null;
        if (!reason) return;
        const [keep, drop] = b.meetings > a.meetings ? [b, a] : [a, b];
        out.push({ keep: keep.id, drop: drop.id, reason });
      }),
    );
    return out;
  },
  fill_emails_from_contacts: () => {
    const missing = people().filter((p) => !p.email);
    for (const p of missing) p.email = `${p.name.toLowerCase().replace(/\s+/g, ".")}@example.ch`;
    data.people = [...people()];
    return missing.length;
  },
  // i vault vivono in memoria: serve a provare la sezione delle impostazioni e il selettore
  list_vaults: () => vaults,
  // la seconda cartella è di un vault aperto su un altro computer, per provare quello stato
  pick_vault_dir: () => (vaults.length > 1 ? "/Volumes/Condiviso/Granello" : "/Volumes/Cifrato/Granello"),
  create_vault: (a) => {
    const name = String(a.name).trim();
    if (vaults.some((v) => v.path === a.path))
      throw new Error("Quella cartella è già un vault. Scegline un'altra.");
    vaults = [
      ...vaults,
      {
        id: `anteprima-${Date.now()}`,
        name,
        path: a.path as string,
        minPrivacy: a.minPrivacy as string,
        main: false,
        active: false,
        available: true,
        hiddenCalendars: [],
        heldBy: String(a.path).includes("Condiviso") ? "Portatile di Anna" : null,
      },
    ];
    return vaults;
  },
  update_vault: (a) => {
    vaults = vaults.map((v) =>
      v.id === a.id
        ? { ...v, name: v.main ? v.name : String(a.name), minPrivacy: a.minPrivacy as string }
        : v,
    );
    return vaults;
  },
  remove_vault: (a) => {
    vaults = vaults.filter((v) => v.id !== a.id);
    return vaults;
  },
  show_calendar_in_vault: (a) => {
    const vault = (a.vault as string | null) ?? vaults.find((v) => v.active)?.id;
    vaults = vaults.map((v) =>
      v.id === vault
        ? {
            ...v,
            hiddenCalendars: [
              ...v.hiddenCalendars.filter((c) => c !== a.calendar),
              ...(a.shown ? [] : [a.calendar as string]),
            ],
          }
        : v,
    );
    return vaults;
  },
  open_vault: (a) => {
    const held = vaults.find((v) => v.id === a.id)?.heldBy;
    if (held && !a.force)
      throw new Error(
        `Questo vault risulta aperto su «${held}». Chiudi Granello su quel computer e riprova.`,
      );
    vaults = vaults.map((v) => ({
      ...v,
      active: v.id === a.id,
      heldBy: v.id === a.id ? null : v.heldBy,
    }));
    return vaults;
  },
  // il sync vive in memoria: serve a vedere la sezione nelle impostazioni
  sync_status: () => ({ ...sync, available: Boolean(data.settings.developerPreviews) }),
  pick_sync_dir: () => "/Users/anteprima/Library/Mobile Documents/com~apple~CloudDocs/Granello",
  enable_sync: (a) => {
    sync = { ...sync, dir: a.dir as string, lastSync: Date.now(), devices: 1 };
    return sync;
  },
  disable_sync: () => {
    sync = { ...sync, dir: null, lastSync: null, devices: 0 };
    return sync;
  },
  sync_now: () => {
    sync = { ...sync, lastSync: Date.now() };
    return sync;
  },
  list_templates: () => data.templates,
  // i template si possono salvare davvero, in memoria: serve a provare le note di partenza
  save_template: (a) => {
    const tpl = a.template as { id: string; builtin: boolean };
    const saved = { ...tpl, id: tpl.id && !tpl.builtin ? tpl.id : `anteprima-${Date.now()}`, builtin: false };
    data.templates = [...(data.templates as { id: string }[]).filter((x) => x.id !== saved.id), saved];
    return saved;
  },
  // proposta finta dell'AI per «Genera palette» in Aspetto
  draft_theme: async () => {
    await new Promise((resolve) => setTimeout(resolve, 450));
    return {
      name: lang === "it" ? "Bosco" : "Forest",
      colors: {
        bg: "#17221c",
        panel: "#1c2b22",
        card: "#24332b",
        line: "#44564b",
        text: "#edf3ec",
        muted: "#afbdaf",
        accent: "#49805d",
        "on-accent": "#ffffff",
        "on-rec": "#000000",
        "accent-soft": "#314839",
        ai: "#c3b5db",
        rec: "#ef807b",
      },
    };
  },
  // proposta finta dell'AI per il campo "Configura con l'AI" dei template
  draft_template: async () => {
    await new Promise((resolve) => setTimeout(resolve, 900));
    return lang === "it"
      ? {
          name: "Retro di sprint",
          description: "Retrospettiva a fine sprint con il team",
          instructions:
            "Usa queste sezioni:\n### Cosa è andato bene\n### Cosa migliorare\n### Azioni\nNelle azioni indica responsabile e scadenza quando sono dette. Salta le sezioni vuote.",
          notesMd:
            "## Cosa è andato bene\n\n- \n\n## Cosa migliorare\n\n- \n\n## Azioni\n\n- [ ] Chi: cosa, entro quando",
        }
      : {
          name: "Sprint retro",
          description: "End-of-sprint retrospective with the team",
          instructions:
            "Use these sections:\n### What went well\n### What to improve\n### Action items\nFor action items, give owner and due date when stated. Skip empty sections.",
          notesMd:
            "## What went well\n\n- \n\n## What to improve\n\n- \n\n## Action items\n\n- [ ] Who: what, by when",
        };
  },
  get_settings: () => data.settings,
  set_demo_card_hidden: (a) => {
    data.settings = { ...(data.settings as object), hideDemoCard: a.hidden };
  },
  demo_status: () => data.demoCount,
  list_whisper_models: () => whisperModels,
  ai_ready: () => true,
  // Granello Cloud: il collegamento riesce dopo due secondi, senza aprire il browser
  cloud_connect: async () => {
    await new Promise((resolve, reject) => {
      const timer = setTimeout(resolve, 2000);
      cloud.cancel = () => {
        clearTimeout(timer);
        reject(lang === "it" ? "Collegamento annullato" : "Connection cancelled");
      };
    });
    cloud.connected = true;
    const s = data.settings as { providers: { id: string }[] };
    if (!s.providers.some((p) => p.id === "granello-cloud")) {
      const baseUrl = "https://ai.dambox.ch/api/granello/v1";
      const added = {
        id: "granello-cloud",
        name: "Granello Cloud",
        kind: "openai",
        baseUrl,
        contextTokens: null,
      };
      data.settings = { ...s, providers: [...s.providers, added] };
    }
    return cloudStatus();
  },
  cloud_api_url: () => "https://ai.dambox.ch/api/granello/v1",
  cloud_connect_cancel: () => cloud.cancel(),
  cloud_status: () => cloudStatus(),
  cloud_disconnect: () => {
    cloud.connected = false;
    return true;
  },
  has_api_key: () => true,
  app_info: () => ({
    version: "preview",
    dataDir: "~/Library/Application Support/ch.dambox.granello",
    logDir: "",
    exe: "/Applications/Granello.app/Contents/MacOS/granello",
  }),
  system_time_format: () => ({ hour12: false, locale: lang === "it" ? "it-CH" : "en-GB" }),
  // ?rec: il primo meeting risulta in registrazione, per vedere la barra con i suoi comandi
  recording_status: () => ({
    meetingId: params.has("rec") ? (data.meetings as { id: string }[])[0].id : null,
    recording: params.has("rec"),
    importing: false,
    pendingChunks: 0,
  }),
  // il minuto della registrazione simulata: momenti e citazioni dal menu "/" lo prendono da qui
  recording_position: () => (params.has("rec") ? 125_000 : null),
  recordings_info: () => ({ dir: "", defaultDir: "", ffmpeg: true }),
  list_files: () => files,
  delete_file: (a) => {
    files = files.filter((f) => f.id !== a.id);
    return null;
  },
  pick_import_dir: () => "/Users/anteprima/Documents/Obsidian/Vault",
  scan_obsidian: async () => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return importSummary;
  },
  import_obsidian: (a) => {
    const rec = {
      id: `import-${Date.now()}`,
      source: "obsidian",
      root: a.dir,
      createdAt: Date.now(),
      notes: importSummary.notes,
      files: importSummary.loose,
      report: importSummary,
    };
    imports = [rec, ...imports];
    return rec;
  },
  list_imports: () => imports,
  undo_import: (a) => {
    imports = imports.filter((i) => (i as { id: string }).id !== a.id);
    return importSummary.notes;
  },
  list_recordings: (a) => recordings.filter((r) => !a.meetingId || r.meetingId === a.meetingId),
  recording_waveform: (a) => fakeWave(a.id as number),
  delete_recording: (a) => {
    recordings = recordings.filter((r) => r.id !== a.id);
    return null;
  },
  trim_recording: (a) => {
    recordings = recordings.map((r) =>
      r.id === a.id
        ? { ...r, trimmed: true, durationMs: Math.round(r.durationMs * 0.8), bytes: r.bytes - 1 }
        : r,
    );
    return recordings;
  },
  merge_recordings: (a) => {
    const parts = recordings.filter((r) => r.meetingId === a.meetingId).toReversed();
    const merged = {
      ...parts[0],
      durationMs: parts.reduce((ms, r) => ms + r.durationMs, 0),
      bytes: parts.reduce((n, r) => n + r.bytes, 0),
      trimmed: parts.some((r) => r.trimmed),
    };
    recordings = recordings.filter((r) => r.meetingId !== a.meetingId || r.id === merged.id);
    recordings = recordings.map((r) => (r.id === merged.id ? merged : r));
    return null;
  },
  list_audio_devices: () => ["MacBook Pro Microphone"],
  get_chat: (a) => chats.get(a.scope as string) ?? [],
  kept_audio: () => false,
  // due eventi inventati per provare le proposte dei gruppi: un invito alla mailing list
  // dell'azienda e uno con tanti invitati
  calendar_match: (a) => {
    const base = {
      location: null,
      meetingId: a.meetingId,
      calendarId: "lavoro",
      start: Date.now(),
      end: Date.now() + 3600_000,
    };
    if (a.meetingId === "demo-offsite")
      return {
        ...base,
        id: "anteprima-offsite",
        title: "Offsite",
        attendees: ["Elena Rossi"],
        emails: ["elena@example.ch", "tutti@example.ch"],
      };
    if (a.meetingId === "demo-budget")
      return {
        ...base,
        id: "anteprima-convention",
        title: lang === "it" ? "Convention di primavera" : "Spring convention",
        attendees: Array.from({ length: 20 }, (_, i) => `${lang === "it" ? "Ospite" : "Guest"} ${i + 1}`),
        emails: [],
      };
    return null;
  },
  // le proposte dei partecipanti cercano nella rubrica, come quelle vere (senza calendario né Mac)
  suggest_people: (a) => {
    const q = String(a.query ?? "")
      .trim()
      .toLowerCase();
    return people()
      .filter((p) => !q || p.name.toLowerCase().includes(q))
      .slice(0, 8)
      .map((p) => ({ name: p.name, email: p.email, source: "people" }));
  },
  upcoming_events: () => {
    // la scelta del vault aperto vale anche qui
    const shown = !vaults.find((v) => v.active)?.hiddenCalendars.includes("lavoro");
    return {
      calendars: [
        { id: "lavoro", name: lang === "it" ? "Lavoro" : "Work", enabled: true, shown, error: null },
      ],
      events: shown ? allEvents().toSorted((a, b) => a.start - b.start) : [],
    };
  },
};

// note create da un evento del calendario e registrazioni programmate: in memoria, come i gruppi
const eventNotes = new Map<string, string>();
let scheduled: { meetingId: string; eventId: string; startAt: number }[] = [];
function allEvents() {
  return [
    ...momentEvents(),
    ...events.map((e, i) => ({
      id: `evento-${i}`,
      title: e.title,
      start: hour(e.h),
      end: hour(e.h + 1),
      attendees: e.attendees,
      location: null,
      meetingId: null as string | null,
      calendarId: "lavoro",
    })),
  ].map((e) => ({ ...e, meetingId: e.meetingId ?? eventNotes.get(e.id) ?? null }));
}
Object.assign(handlers, {
  create_meeting: (a: Record<string, unknown>) => {
    const id = `anteprima-nota-${Date.now()}`;
    const first = data.details[(data.meetings as { id: string }[])[0].id] as { meeting: object };
    const now = Date.now();
    const meeting = {
      ...first.meeting,
      id,
      title: a.title ?? "",
      createdAt: now,
      updatedAt: now,
      startedAt: null,
      endedAt: null,
      calendarEventId: a.calendarEventId ?? null,
      attendees: a.attendees ?? [],
      tags: [],
      groupIds: [],
      notesMd: "",
      enhancedMd: null,
      privacy: "open",
    };
    data.details[id] = { ...first, meeting, segments: [] };
    data.meetings = [{ ...meeting, snippet: null, hasEnhanced: false }, ...data.meetings];
    if (a.calendarEventId) eventNotes.set(a.calendarEventId as string, id);
    return meeting;
  },
  scheduled_recordings: () => scheduled,
  schedule_recording: (a: Record<string, unknown>) => {
    const ev = allEvents().find((e) => e.meetingId === a.meetingId)!;
    const entry = { meetingId: a.meetingId as string, eventId: ev.id, startAt: ev.start };
    scheduled = [...scheduled.filter((x) => x.meetingId !== entry.meetingId), entry];
    void emit("scheduled-recordings-changed", null);
    return entry;
  },
  unschedule_recording: (a: Record<string, unknown>) => {
    scheduled = scheduled.filter((x) => x.meetingId !== a.meetingId);
    void emit("scheduled-recordings-changed", null);
    return null;
  },
});

function segmentsOf(meetingId: string) {
  return (data.details[meetingId] as { segments: { id: number; source: string; text: string }[] }).segments;
}

mockWindows("main");
mockConvertFileSrc("macos");
mockIPC(
  (cmd, payload) => {
    const handler = handlers[cmd];
    if (handler) return handler((payload ?? {}) as Record<string, unknown>);
    // tutto il resto (scritture, AI, registrazione) non fa nulla nell'anteprima
    console.debug("anteprima: comando ignorato", cmd);
    return null;
  },
  { shouldMockEvents: true },
);

await import("./main");
