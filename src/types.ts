import type { SettingsSection } from "./components/SettingsNav";
export interface Meeting {
  id: string;
  title: string;
  createdAt: number;
  startedAt: number | null;
  endedAt: number | null;
  calendarEventId: string | null;
  attendees: string[];
  /** I gruppi presenti (id), oltre alle persone una per una. */
  groupIds: string[];
  tags: string[];
  /** Il progetto in cui sta, se ne ha uno. */
  projectId: string | null;
  /** Quando è stato fissato in cima alla barra laterale; null se non è fissato. */
  pinnedAt: number | null;
  templateId: string | null;
  notesMd: string;
  enhancedMd: string | null;
  privacy: Privacy;
  /** Ultima modifica di titolo, note, note AI, partecipanti o tag. */
  updatedAt: number;
}

/**
 * Quanto di un meeting può uscire da questo Mac: "open" segue le impostazioni, "audio" tiene
 * l'audio in locale, "hardened" non fa uscire niente (solo modelli locali).
 */
export type Privacy = "open" | "audio" | "hardened";

/**
 * Un vault: una cartella con il suo database, i suoi allegati e le sue registrazioni. Se ne
 * apre uno alla volta, e l'app mostra i meeting di quello aperto.
 */
export interface Vault {
  id: string;
  name: string;
  path: string;
  /** I meeting del vault non scendono sotto questo livello di privacy. */
  minPrivacy: Privacy;
  /** Il vault principale: c'è sempre, non si rinomina e non si toglie. */
  main: boolean;
  /** È quello aperto. */
  active: boolean;
  /** La sua cartella è raggiungibile (un disco esterno può non essere collegato). */
  available: boolean;
  /** I calendari (configurati una volta nelle impostazioni) che questo vault non mostra. */
  hiddenCalendars: string[];
  /** Il nome del computer che lo ha aperto, se è un altro: qui non si apre finché non lo chiude. */
  heldBy: string | null;
}

/**
 * Il sync del vault aperto attraverso una cartella (fase 0: anteprima per sviluppatori).
 */
export interface SyncStatus {
  /** Il sync c'è: build di sviluppo, oppure anteprime per sviluppatori accese. */
  available: boolean;
  /** Perché il vault aperto non si può sincronizzare, se non si può. */
  blocked: string | null;
  /** La cartella di sync, se è attivo. */
  dir: string | null;
  lastSync: number | null;
  /** I dispositivi che hanno scritto nella cartella, questo compreso. */
  devices: number;
  /** Modifiche di questo Mac non ancora scritte nella cartella. */
  pending: number;
  /** Versioni di note tenute da parte dopo una modifica fatta in contemporanea su due Mac. */
  conflicts: number;
  error: string | null;
  /** Ogni Mac che ha scritto nella cartella: questo per primo. */
  peers: SyncPeer[];
  /** Le ultime operazioni, dalla più recente. */
  journal: SyncEvent[];
}

/** Un Mac nella cartella di sync: quando ha scritto l'ultima volta e fin dove lo si è letto. */
export interface SyncPeer {
  device: string;
  /** Questo Mac. */
  me: boolean;
  /** Quando ha scritto il suo ultimo file. */
  lastWrite: number | null;
  /** Il numero del suo ultimo file nella cartella. */
  files: number;
  /** Fin dove questo Mac lo ha letto. */
  read: number;
  /** Un suo file che non si riesce ancora a leggere, e da quando. */
  waiting: { seq: number; why: string; since: number } | null;
}

/** Una voce del registro del sync. */
export interface SyncEvent {
  at: number;
  /** "orphan": una riga tolta da questo Mac perché veniva da un file del log riscritto. */
  kind: "sent" | "received" | "file-sent" | "file-received" | "error" | "orphan";
  /** Il dispositivo da cui arriva una modifica ricevuta. */
  device: string | null;
  /** "meeting", "segment", "person", "group", "project", "chat", "file". */
  entity: string;
  /** Il titolo della nota, il nome della persona o del gruppo, il nome del file, l'errore. */
  label: string;
  fields: string[];
  /** Com'è andata: "new", "applied", "changed", "conflict", "deleted", "already", "older", "missing", "unknown", "ok", "error", "removed", "private", "clock"… */
  outcome: string;
}

/** Una parte di trascrizione: un segmento intero, oppure i suoi caratteri da `start` a `end`. */
export interface TranscriptPart {
  id: number;
  start?: number;
  end?: number;
}

export interface MeetingSummary {
  id: string;
  title: string;
  createdAt: number;
  hasEnhanced: boolean;
  attendees: string[];
  /** I gruppi presenti (id). */
  groupIds: string[];
  tags: string[];
  projectId: string | null;
  /** Quando è stato fissato; null se non è fissato. */
  pinnedAt: number | null;
  /** Ultima modifica di titolo, note, note AI, partecipanti o tag. */
  updatedAt: number;
  snippet: string | null;
}

export interface Person {
  id: number;
  name: string;
  email: string | null;
  /** Il ruolo («Product owner»); vuoto se non si sa. */
  role: string;
  /** Altri modi in cui compare: soprannomi, come la scrive il calendario, i nomi uniti a lei. */
  aliases: string[];
  meetings: number;
  /** Quando è stato creato l'ultimo meeting a cui ha partecipato. */
  lastMeetingAt: number | null;
}

/**
 * Come entra un gruppo in una nota: "team" porta con sé i membri come partecipanti, uno per
 * uno; "audience" (tutta l'azienda, un reparto) resta un solo chip.
 */
export type GroupKind = "team" | "audience";

/** Un gruppo di persone, dentro un altro gruppo o di primo livello. */
export interface Group {
  id: string;
  name: string;
  /** Uno dei colori dei progetti; vuoto = quello predefinito. */
  color: string;
  description: string;
  parentId: string | null;
  kind: GroupKind;
  /** I nomi dei membri messi in questo gruppo, come in rubrica. */
  members: string[];
  /** Tutti i membri, anche quelli dei gruppi dentro (chi è in «Leit» è anche in «AETD»). */
  allMembers: string[];
  /** Gli indirizzi del gruppo (la mailing list): un invito del calendario a uno di questi è un invito al gruppo. */
  emails: string[];
  /** In quante note compare, lui o un gruppo dentro. */
  meetings: number;
  lastMeetingAt: number | null;
}

/** Fino a quanti membri un gruppo nuovo è un team (oltre, un pubblico). */
/** Quante persone può avere un gruppo (come nel backend). */
export const MAX_GROUP_MEMBERS = 2000;
/** Quanti partecipanti può avere una nota (come `MAX_ATTENDEES` nel backend). */
export const MAX_ATTENDEES = 100;
export const TEAM_SIZE = 15;

/** Una persona letta da un file vCard; `known` se è già in rubrica. */
export interface ImportedPerson {
  name: string;
  email: string | null;
  known: boolean;
  /** Da un CSV: il ruolo, se c'è la colonna. */
  role?: string;
  /** Da un CSV: i gruppi in cui entra (`Azienda/Sviluppo` è un gruppo dentro un altro). */
  groups?: string[];
}

/** Quanto si può leggere della rubrica del Mac. */
export type ContactsAccess =
  | "unsupported"
  | "notDetermined"
  | "denied"
  | "restricted"
  | "authorized"
  | "limited";

export interface PersonSuggestion {
  name: string;
  email: string | null;
  /** L'altro nome con cui è stata trovata («E. Rossi»), se non è il suo. */
  alias?: string | null;
  source: "people" | "calendar" | "contacts";
}

export interface TagCount {
  name: string;
  count: number;
}

export interface TranscriptSegment {
  id: number;
  meetingId: string;
  /**
   * "me" = microfono, "them" = audio di sistema, "file" = file audio caricato. Dopo
   * l'affinamento online è il nome del parlante ("Parlante 1", poi quello che gli si dà).
   */
  source: string;
  startMs: number;
  endMs: number;
  text: string;
  /** Segnato "da verificare": finché lo è, il meeting non va a modelli non locali. */
  review?: boolean;
}

export interface MeetingDetail {
  meeting: Meeting;
  segments: TranscriptSegment[];
}

export interface Template {
  id: string;
  name: string;
  description: string;
  instructions: string;
  builtin: boolean;
  /** Le note da cui parte un meeting con questo template (Markdown); vuote se non ne ha. */
  notesMd: string;
}

/** Ciò che l'AI propone per un template descritto a parole. */
export interface TemplateDraft {
  name: string;
  description: string;
  instructions: string;
  notesMd: string;
}

export interface ChatMessage {
  id: number;
  scope: string;
  role: "user" | "assistant";
  content: string;
  createdAt: number;
}

/** Cosa fare con il testo dell'assistente di scrittura delle note. */
export type WriteAction = "insert" | "replace" | "reply";

export interface WriteRequest {
  meetingId: string;
  instruction: string;
  /** Le note come sono ora nell'editor. */
  notes: string;
  selection: string | null;
  /** La trascrizione (e con lei le note AI) va al modello solo se è attiva. */
  transcript: boolean;
}

export interface Provider {
  id: string;
  name: string;
  kind: "anthropic" | "openai";
  baseUrl: string;
  contextTokens: number | null;
}

/** Granello Cloud visto da questo computer. `defaults`: i modelli che il servizio propone. */
export interface CloudStatus {
  providerId: string;
  connected: boolean;
  email: string;
  credits: number;
  defaults: { notes: string; chat: string } | null;
}

export interface ModelRef {
  providerId: string;
  model: string;
}

export interface Settings {
  userName: string;
  /** "system" | "it" | "en" */
  uiLanguage: string;
  providers: Provider[];
  notesModel: ModelRef;
  chatModel: ModelRef;
  language: string;
  whisperModel: string;
  micDevice: string | null;
  systemDevice: string | null;
  calendars: Calendar[];
  notifyBeforeMin: number;
  /** A fine riunione l'audio viene caricato su Gladia per una trascrizione con i parlanti. */
  onlineTranscription: boolean;
  /** Formato dell'ora: "system" segue macOS, "24" oppure "12" (AM/PM). */
  timeFormat: string;
  /** Salva l'audio di ogni registrazione, per riascoltarlo. */
  saveRecordings: boolean;
  /** Cartella delle registrazioni; null = quella predefinita. */
  recordingsDir: string | null;
  /** Alla fine toglie dalla registrazione le pause senza audio (serve ffmpeg). */
  trimSilence: boolean;
  /** La scheda dei dati di esempio nella Home è stata chiusa: restano in Impostazioni. */
  hideDemoCard: boolean;
  /** Propone i nomi della rubrica del Mac tra i partecipanti. Spento di default. */
  contactsSuggestions: boolean;
  /** Mostra anche nelle build pubblicate le funzioni in anteprima (per ora il sync). */
  developerPreviews: boolean;
  /** Lascia leggere le note agli assistenti AI collegati con `granello mcp`. Spento di default. */
  mcpEnabled: boolean;
  /** Con l'accesso acceso, lascia anche creare note, aggiungere testo e aggiornare le azioni. Spento di default. */
  mcpWriteEnabled: boolean;
  /** Parole che la trascrizione deve scrivere così: nomi di prodotti, sigle. */
  vocabulary: string[];
}

/** Una registrazione salvata: l'audio di una sessione di registrazione di un meeting. */
export interface Recording {
  id: number;
  meetingId: string;
  meetingTitle: string;
  path: string;
  startedAt: number;
  durationMs: number;
  bytes: number;
  /** Le pause sono state tolte: i minuti non corrispondono più alla trascrizione. */
  trimmed: boolean;
}

/** Un file della Libreria che non è una registrazione: un allegato di una nota o un file senza nota. */
export interface LibraryFile {
  id: string;
  /** `attachments/…`, come nelle note. */
  path: string;
  name: string;
  bytes: number;
  meetingId: string | null;
  meetingTitle: string | null;
  /** La cartella da cui veniva un file senza nota. */
  folder: string | null;
  at: number;
  /** Il file non c'è più nella cartella degli allegati. */
  missing: boolean;
}

/** Un file o una nota lasciati fuori da un import, con il perché. */
export interface ImportSkipped {
  path: string;
  reason: string;
}

/** Cosa importerebbe (o ha importato) una cartella Obsidian. */
export interface ImportSummary {
  obsidian: boolean;
  notes: number;
  attachments: number;
  loose: number;
  projects: string[];
  already: number;
  changed: string[];
  missingLinks: number;
  skipped: ImportSkipped[];
}

/** Un import fatto, che si può annullare. */
export interface ImportRecord {
  id: string;
  source: string;
  root: string;
  createdAt: number;
  /** Note e file senza nota che ne restano. */
  notes: number;
  files: number;
  report: ImportSummary | null;
}

/** Dove finiscono le registrazioni e se su questo Mac c'è ffmpeg. */
export interface RecordingsInfo {
  dir: string;
  defaultDir: string;
  ffmpeg: boolean;
}

/** Un calendario configurato. L'indirizzo iCal è un segreto. */
export interface Calendar {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
}

/** Stato di un calendario per la home, senza l'indirizzo. */
export interface CalendarInfo {
  id: string;
  name: string;
  /** Attivo nelle impostazioni: spento, non compare in nessun vault. */
  enabled: boolean;
  /** Il vault aperto lo mostra. */
  shown: boolean;
  error: string | null;
}

export interface CalendarOverview {
  calendars: CalendarInfo[];
  events: CalendarEvent[];
}

export interface CalendarEvent {
  id: string;
  title: string;
  start: number;
  end: number;
  attendees: string[];
  /** Gli indirizzi di tutti gli invitati, minuscoli, comprese le mailing list. */
  emails?: string[];
  location: string | null;
  meetingId: string | null;
  calendarId: string;
  /** Di una serie dove di solito non si prendono note: la home lo mostra in piccolo. */
  quiet?: boolean;
  /** La nota da rileggere prima di questo evento. Solo per quelli in corso o vicini. */
  related?: RelatedNote | null;
}

/** Una nota che c'entra con un evento, e perché. */
export interface RelatedNote {
  meetingId: string;
  title: string;
  createdAt: number;
  reason: "series" | "title" | "word";
  /** La parola in comune tra i due titoli, solo per `word`. */
  word: string | null;
  /** La chiave con cui si scarta il collegamento (tipo `event`). */
  dismissKey: string;
}

/** Un gruppo da proporre: persone che si ritrovano spesso, o gli invitati di un evento ricorrente. */
export interface SuggestedGroup {
  name: string;
  members: string[];
  /** In quante note si sono ritrovate (0 per un evento del calendario). */
  meetings: number;
  recurring: boolean;
  /** Le note in cui si sono ritrovate: creato il gruppo, ci entra anche lui. */
  meetingIds: string[];
}

/** Due persone che sembrano la stessa. */
export interface Duplicate {
  /** Quella da tenere (con più note). */
  keep: number;
  drop: number;
  /** "email", "name" (lo stesso nome scritto diversamente) o "initial" («E. Rossi»). */
  reason: "email" | "name" | "initial";
}

export interface WhisperModelInfo {
  name: string;
  sizeMb: number;
  downloaded: boolean;
  description: string;
}

/** Una registrazione che parte da sola all'inizio della riunione. */
export interface ScheduledRecording {
  meetingId: string;
  eventId: string;
  startAt: number;
}

export interface RecordingStatus {
  meetingId: string | null;
  recording: boolean;
  /** la sessione in corso trascrive un file caricato, non l'audio live */
  importing: boolean;
  pendingChunks: number;
}

/** Un progetto: raccoglie i meeting che gli appartengono. Un meeting sta in uno al massimo. */
export interface Project {
  id: string;
  name: string;
  /** Uno dei colori di `PROJECT_COLORS`; vuoto = il colore predefinito. */
  color: string;
  description: string;
  archived: boolean;
  /** Il progetto che lo contiene; null = di primo livello. */
  parentId: string | null;
}

/** Un elemento che la Libreria mostra attraverso i meeting, letto dalle note. */
export type ItemKind = "decision" | "action" | "quote";

export interface LibraryItem {
  /** Stabile finché il testo resta quello: `<id del meeting>.<impronta>`. */
  id: string;
  meetingId: string;
  kind: ItemKind;
  /** Nelle note dell'utente o nelle note AI. */
  source: "notes" | "ai";
  /** Markdown in linea, così com'è nella nota. */
  text: string;
  /** Solo per le azioni: la voce è spuntata. */
  done: boolean;
  /** Solo per le citazioni: chi l'ha detta e a che minuto (ms). */
  who: string | null;
  ms: number | null;
}

export type View =
  | { kind: "meeting"; id: string }
  | { kind: "chat" }
  | { kind: "library"; person?: string; group?: string; all?: boolean; items?: boolean }
  | { kind: "people"; group?: string }
  | { kind: "settings"; section?: SettingsSection }
  | { kind: "home" };
