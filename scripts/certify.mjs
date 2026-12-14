// Certificazione: controlli sulla configurazione di rilascio che ogni versione deve passare.
// L'elenco completo dei requisiti, con i test Rust che li coprono, è in CERTIFICATION.md.
// Esce con codice 1 se un controllo fallisce.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const read = (p) => readFileSync(p, "utf8");
const json = (p) => JSON.parse(read(p));
const results = [];

/** Un requisito: `check` ritorna i problemi trovati (vuoto = superato). */
function req(id, title, check) {
  let problems;
  try {
    problems = check();
  } catch (e) {
    problems = [String(e?.message ?? e)];
  }
  results.push({ id, title, problems });
}

function files(dir, test) {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name);
    return statSync(p).isDirectory() ? files(p, test) : test(p) ? [p] : [];
  });
}

/** Gli argomenti di una macro Rust da `start` (subito dopo la parentesi aperta) alla chiusa. */
function macroArgs(src, start) {
  let depth = 1;
  for (let i = start; i < src.length; i++) {
    const c = src[i];
    if (c === '"') {
      for (i++; i < src.length && src[i] !== '"'; i++) if (src[i] === "\\") i++;
    } else if (c === "(") depth++;
    else if (c === ")" && --depth === 0) return src.slice(start, i);
  }
  return src.slice(start);
}

/** Le chiavi di un plist semplice (dict piatto) con il loro valore. */
function plist(path) {
  const out = {};
  for (const m of read(path).matchAll(
    /<key>([^<]+)<\/key>\s*<(string|true|false)\s*\/?>(?:([^<]*)<\/string>)?/g,
  )) {
    out[m[1]] = m[2] === "string" ? m[3].trim() : m[2] === "true";
  }
  return out;
}

const tauri = json("src-tauri/tauri.conf.json");
const pkg = json("package.json");
const cargo = read("src-tauri/Cargo.toml");

// ---------------- identità e rilascio ----------------

req("C-REL-01", "L'identificatore resta ch.dambox.granello", () =>
  tauri.identifier === "ch.dambox.granello" ? [] : [`identifier è "${tauri.identifier}"`],
);

req("C-REL-02", "La versione è la stessa in package.json, Cargo.toml, Cargo.lock e tauri.conf.json", () => {
  const versions = {
    "package.json": pkg.version,
    "tauri.conf.json": tauri.version,
    "Cargo.toml": cargo.match(/^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m)?.[1],
    "Cargo.lock": read("src-tauri/Cargo.lock").match(/name = "granello"\nversion = "([^"]+)"/)?.[1],
  };
  const distinct = new Set(Object.values(versions));
  return distinct.size === 1 && !distinct.has(undefined)
    ? []
    : [
        Object.entries(versions)
          .map(([f, v]) => `${f}: ${v}`)
          .join(", "),
      ];
});

req("C-REL-03", "Gli aggiornamenti sono firmati e arrivano dalle release di GitHub", () => {
  const updater = tauri.plugins?.updater ?? {};
  const problems = [];
  const key = Buffer.from(updater.pubkey ?? "", "base64").toString();
  if (!key.includes("minisign public key")) problems.push("manca la chiave pubblica dell'updater");
  const endpoints = updater.endpoints ?? [];
  if (endpoints.length === 0) problems.push("nessun endpoint per gli aggiornamenti");
  for (const e of endpoints) {
    if (!e.startsWith("https://github.com/davidnussio/granello/releases/"))
      problems.push(`endpoint inatteso: ${e}`);
  }
  return problems;
});

req("C-REL-04", "La CI crea solo bozze di release: la pubblicazione la decide David", () => {
  const workflow = read(".github/workflows/release.yml");
  return /^\s*draft:\s*true\b/m.test(workflow) ? [] : ["release.yml non crea la release come bozza"];
});

req("C-REL-05", "Nessun segreto nei file del repository", () => {
  const patterns = [
    [/untrusted comment: [a-z]+ encrypted secret key/, "chiave privata dell'updater"],
    [/-----BEGIN [A-Z ]*PRIVATE KEY-----/, "chiave privata PEM"],
    [/sk-ant-[A-Za-z0-9_-]{20,}/, "API key di Anthropic"],
    [/\bsk-(?:proj-)?[A-Za-z0-9]{32,}/, "API key in stile OpenAI"],
    [/TAURI_SIGNING_PRIVATE_KEY\s*[:=]\s*["']?[A-Za-z0-9+/=]{40,}/, "chiave di firma in chiaro"],
  ];
  const tracked = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);
  const problems = [];
  for (const f of tracked) {
    if (f === "scripts/certify.mjs" || !existsSync(f) || statSync(f).size > 2_000_000) continue;
    const buf = readFileSync(f);
    if (buf.includes(0)) continue; // binario
    const text = buf.toString("utf8");
    for (const [re, what] of patterns) if (re.test(text)) problems.push(`${f}: ${what}`);
  }
  return problems;
});

req("C-REL-06", "I rilasci sono firmati con Developer ID e notarizzati da Apple", () => {
  const problems = [];
  const mac = tauri.bundle?.macOS ?? {};
  if (mac.hardenedRuntime === false) problems.push("hardenedRuntime è spento in tauri.conf.json");
  if (!mac.entitlements) problems.push("mancano le entitlement in tauri.conf.json");
  const workflow = read(".github/workflows/release.yml");
  for (const [needle, what] of [
    ["Developer ID Application: dambox Sagl (CLFTJ6F63K)", "l'identità Developer ID"],
    ["APPLE_CERTIFICATE:", "il certificato passato a Tauri"],
    ["APPLE_API_KEY:", "la chiave API per la notarizzazione"],
    ["notarytool submit", "la notarizzazione del DMG"],
    ["stapler validate", "il controllo stapler del DMG"],
    ["spctl --assess --type open", "il controllo Gatekeeper del DMG"],
    ["non ha l'hardened runtime", "il controllo dell'hardened runtime"],
  ]) {
    if (!workflow.includes(needle)) problems.push(`release.yml non ha ${what}`);
  }
  const quarantine = /xattr[^\n]*com\.apple\.quarantine|"com\.apple\.quarantine"/;
  for (const f of [
    "scripts/homebrew-cask.sh",
    "README.md",
    "README.it.md",
    ...files("docs/src/content/docs", (p) => /\.mdx?$/.test(p)),
  ]) {
    if (quarantine.test(read(f))) problems.push(`${f} toglie ancora la quarantena`);
  }
  return problems;
});

// ---------------- macOS e sandbox ----------------

req("C-MAC-01", "Il Mac spiega perché chiede microfono, audio della call e rubrica", () => {
  const info = plist("src-tauri/Info.plist");
  return ["NSMicrophoneUsageDescription", "NSAudioCaptureUsageDescription", "NSContactsUsageDescription"]
    .filter((k) => typeof info[k] !== "string" || info[k].length < 20)
    .map((k) => `${k} manca o è troppo corta`);
});

req("C-MAC-02", "La versione minima di macOS è quella promessa nella documentazione", () => {
  const min = tauri.bundle?.macOS?.minimumSystemVersion;
  const major = min?.split(".")[0];
  const problems = [];
  if (!major) return ["minimumSystemVersion non impostata"];
  for (const [doc, phrase] of [
    ["docs/src/content/docs/start/install.md", `macOS ${major} or later`],
    ["docs/src/content/docs/it/start/install.md", `macOS ${major} o successivo`],
  ]) {
    if (!read(doc).includes(phrase)) problems.push(`${doc} non dice "${phrase}"`);
  }
  return problems;
});

req("C-SEC-01", "L'app chiede solo i permessi che usa (entitlement)", () => {
  const expected = [
    "com.apple.security.device.audio-input",
    "com.apple.security.network.client",
    "com.apple.security.personal-information.addressbook",
  ];
  const actual = Object.entries(plist("src-tauri/entitlements.plist"))
    .filter(([, v]) => v === true)
    .map(([k]) => k);
  const extra = actual.filter((k) => !expected.includes(k));
  const missing = expected.filter((k) => !actual.includes(k));
  return [...extra.map((k) => `entitlement non previsto: ${k}`), ...missing.map((k) => `manca ${k}`)];
});

req("C-SEC-02", "L'interfaccia ha solo i permessi Tauri previsti", () => {
  const expected = [
    "core:default",
    "core:window:allow-start-dragging",
    "notification:default",
    "opener:default",
  ];
  const problems = [];
  for (const f of files("src-tauri/capabilities", (p) => p.endsWith(".json"))) {
    for (const perm of json(f).permissions ?? []) {
      const id = typeof perm === "string" ? perm : perm.identifier;
      if (!expected.includes(id)) problems.push(`${f}: permesso non previsto ${id}`);
    }
  }
  return problems;
});

req("C-SEC-03", "La CSP non permette script esterni né connessioni dirette dall'interfaccia", () => {
  const csp = tauri.app?.security?.csp ?? "";
  const directives = Object.fromEntries(
    csp
      .split(";")
      .map((d) => d.trim().split(/\s+/))
      .filter((d) => d[0])
      .map(([name, ...values]) => [name, values]),
  );
  const problems = [];
  if (!csp) return ["CSP assente"];
  if (csp.includes("'unsafe-eval'")) problems.push("'unsafe-eval' nella CSP");
  const scripts = directives["script-src"] ?? directives["default-src"] ?? [];
  if (scripts.some((s) => s !== "'self'")) problems.push(`script ammessi da: ${scripts.join(" ")}`);
  // tutta la rete passa dal backend Rust, che applica le regole di privacy
  const connect = directives["connect-src"] ?? [];
  if (connect.some((c) => !["ipc:", "http://ipc.localhost"].includes(c))) {
    problems.push(`connect-src ammette: ${connect.join(" ")}`);
  }
  return problems;
});

// ---------------- privacy ----------------

req("C-PRIV-03", "Nessun log formatta note, trascrizioni, titoli, chiavi o indirizzi", () => {
  const forbidden =
    /\b(notes?|notes_md|enhanced_md|transcript|segments?|text|title|content|body|api_key|key|secret|token|url|ics|question|answer|prompt|instruction|attendees)\b/;
  const problems = [];
  for (const f of files("src-tauri/src", (p) => p.endsWith(".rs"))) {
    const src = read(f);
    for (const m of src.matchAll(/\blog::(?:trace|debug|info|warn|error)!\(/g)) {
      const call = macroArgs(src, m.index + m[0].length);
      // i segnaposto nel testo ({nome}) e gli argomenti dopo il testo
      const literal = call.match(/^\s*"((?:[^"\\]|\\.)*)"/);
      const placeholders = literal ? [...literal[1].matchAll(/\{([a-z_][a-z0-9_.]*)/g)].map((p) => p[1]) : [];
      const args = literal ? call.slice(literal[0].length) : call;
      const hit = [...placeholders, args].find((part) =>
        forbidden.test(part.replace(/"(?:[^"\\]|\\.)*"/g, "")),
      );
      if (hit !== undefined) {
        const line = src.slice(0, m.index).split("\n").length;
        problems.push(`${relative(".", f)}:${line}: ${(m[0] + call).replace(/\s+/g, " ").slice(0, 120)})`);
      }
    }
  }
  return problems;
});

req("C-PRIV-09", "La rubrica del Mac si legge solo se l'utente l'ha attivata", () => {
  const problems = [];
  const sources = files("src-tauri/src", (p) => p.endsWith(".rs") && !p.endsWith("contacts.rs"));
  for (const f of sources) {
    const src = read(f);
    const line = (i) => src.slice(0, i).split("\n").length;
    for (const m of src.matchAll(/contacts::(search|email_for)\(/g)) {
      // si legge solo nei comandi, dopo il controllo dell'impostazione (contacts_enabled) o nel
      // pulsante "Completa le email", che controlla il permesso di macOS
      const before = src.slice(0, m.index);
      const fn = before.slice(before.lastIndexOf("\npub ") + 1);
      const guarded = /contacts_enabled\(/.test(fn) || /^pub async fn fill_emails_from_contacts\b/.test(fn);
      if (!f.endsWith("commands.rs") || !guarded) {
        problems.push(`${f}:${line(m.index)}: rubrica letta senza il controllo dell'impostazione`);
      }
    }
  }
  return problems;
});

req("C-PRIV-08", "L'audio va a Gladia solo quando l'utente sceglie Affina online", () => {
  const problems = [];
  const sources = files(
    "src",
    (p) => /\.tsx?$/.test(p) && !p.includes("/i18n/") && !p.endsWith("preview.tsx"),
  );
  for (const f of sources) {
    const src = read(f);
    const line = (i) => src.slice(0, i).split("\n").length;
    // il comando si chiama solo dalla funzione `refine` del meeting
    for (const m of src.matchAll(/api\.refineTranscript\(/g)) {
      const before = src.slice(Math.max(0, m.index - 400), m.index);
      if (!f.endsWith("MeetingView.tsx") || !/const refine = async \(\) => \{[^}]*$/.test(before)) {
        problems.push(`${f}:${line(m.index)}: refineTranscript chiamato fuori da refine()`);
      }
    }
    // e `refine` parte solo da un'azione dell'utente: un pulsante o l'azione di un toast
    for (const m of src.matchAll(/refineRef\.current\(\)/g)) {
      const before = src.slice(Math.max(0, m.index - 20), m.index);
      if (!/(run|onClick)[:=]\s*\{?\(\)\s*=>\s*$/.test(before)) {
        problems.push(`${f}:${line(m.index)}: l'affinamento parte senza un clic`);
      }
    }
  }
  return problems;
});

// ---------------- assistenti AI (MCP) ----------------

req(
  "C-MCP-02",
  "Il server MCP legge in sola lettura, scrive solo con i suoi tre strumenti e parte prima dell'app",
  () => {
    const problems = [];
    // i test creano i dati con una connessione normale: si guarda solo il codice del server
    const server = read("src-tauri/src/mcp.rs").split("#[cfg(test)]")[0];
    if (/\bDb::open\(|Connection::open|open_in_memory/.test(server))
      problems.push("mcp.rs: un database aperto senza open_read_only o open_for_assistant");
    if (!/Db::open_read_only\(/.test(server)) problems.push("mcp.rs: open_read_only non è usato");
    if (/\bstd::fs::(write|remove|create|rename|copy)|File::create|OpenOptions/.test(server))
      problems.push("mcp.rs: il server scrive file su disco");
    // si scrive solo da `Opened::writer`, che controlla l'impostazione
    if ((server.match(/Db::open_for_assistant\(/g) ?? []).length !== 1)
      problems.push("mcp.rs: open_for_assistant va usato solo in Opened::writer");
    const writer = server.match(/fn writer\([\s\S]*?\n    \}\n/)?.[0] ?? "";
    if (!/if !self\.write \{\s*return Err\(write_off\(\)\);/.test(writer))
      problems.push("mcp.rs: Opened::writer deve rifiutare se la scrittura è spenta");
    if (
      /delete_|set_privacy|set_review|redact|replace_segments|add_segment|save_settings|set_setting/.test(
        server,
      )
    )
      problems.push("mcp.rs: il server cancella o tocca trascrizioni, privacy o impostazioni");
    const db = read("src-tauri/src/db.rs");
    const readOnly = db.match(/pub fn open_read_only[\s\S]*?\n    \}\n/)?.[0] ?? "";
    if (
      !/SQLITE_OPEN_READ_ONLY/.test(readOnly) ||
      /migrate\(|repair\(|sync::install|seed_templates/.test(readOnly)
    )
      problems.push("db.rs: open_read_only deve aprire in sola lettura, senza migrazioni né trigger");
    const forAssistant = db.match(/pub fn open_for_assistant[\s\S]*?\n    \}\n/)?.[0] ?? "";
    if (
      !forAssistant ||
      /SQLITE_OPEN_CREATE|migrate\(|repair\(|sync::install|seed_templates/.test(forAssistant)
    )
      problems.push("db.rs: open_for_assistant non crea, non migra e non installa trigger");
    const main = read("src-tauri/src/main.rs");
    const [mcp, app] = [main.indexOf("granello_lib::run_mcp("), main.indexOf("granello_lib::run()")];
    if (mcp < 0 || app < 0 || mcp > app) problems.push("main.rs: `mcp` deve partire prima dell'app");
    return problems;
  },
);

// ---------------- documentazione ----------------

/** Le pagine di una cartella della documentazione, senza estensione. */
const pages = (dir) =>
  files(dir, (p) => /\.mdx?$/.test(p)).map((p) => relative(dir, p).replace(/\.mdx?$/, ""));

req(
  "C-DATA-01",
  "Se il database non si apre (per esempio è di una versione più recente) l'app lo dice ed esce",
  () => {
    const lib = read("src-tauri/src/lib.rs");
    const setup = lib.match(/\.setup\(\|app\| \{([\s\S]*?)\n        \}\)/);
    if (!setup) return ["lib.rs: setup non trovato"];
    const problems = [];
    if (!/startup_failed\(/.test(setup[1]))
      problems.push("lib.rs: un errore del setup non passa da startup_failed");
    if (/\?;/.test(setup[1]))
      problems.push("lib.rs: il setup propaga un errore con ?, che chiude l'app senza messaggio");
    if (!/fn startup_failed[\s\S]*?\.dialog\(\)/.test(lib))
      problems.push("lib.rs: startup_failed non mostra una finestra");
    return problems;
  },
);

req("C-DOC-01", "Ogni pagina della documentazione esiste in inglese e in italiano", () => {
  const root = "docs/src/content/docs";
  const en = pages(root).filter((p) => !p.startsWith("it/"));
  const it = pages(join(root, "it"));
  return [
    ...en.filter((p) => !it.includes(p)).map((p) => `manca la versione italiana di ${p}`),
    ...it.filter((p) => !en.includes(p)).map((p) => `manca la versione inglese di ${p}`),
  ];
});

// ---------------- esito ----------------

let failed = 0;
for (const { id, title, problems } of results) {
  if (problems.length === 0) {
    console.log(`✓ ${id}  ${title}`);
  } else {
    failed++;
    console.log(`✗ ${id}  ${title}`);
    for (const p of problems) console.log(`    ${p}`);
  }
}
console.log(
  failed === 0
    ? `\nCertificazione: ${results.length} controlli superati. I test Rust: cargo test certification`
    : `\nCertificazione: ${failed} controlli su ${results.length} non superati.`,
);
process.exit(failed === 0 ? 0 : 1);
