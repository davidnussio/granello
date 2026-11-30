// Crea la conversazione di prova per il banco del cambio di chi parla (src-tauri/src/speaker_bench.rs):
// tre voci italiane di macOS (`say`), turni corti, medi e lunghi, pause tra 0,1 e 0,8 s.
//
//   node scripts/speaker-bench-audio.mjs /tmp/bench
//
// Scrive nella cartella indicata conv.f32 (mono float32 little endian a 48 kHz, come un microfono)
// e truth.tsv (inizio_ms, fine_ms, voce, testo di ogni turno, dal primo all'ultimo punto udibile).
// Servono `say` (macOS) e `ffmpeg`.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const RATE = 48_000;

// voce, testo, pausa dopo il turno (s)
const TURNS = [
  ["Alice", "Buongiorno a tutti, cominciamo con il punto sul rinnovo del contratto con Nord.", 0.5],
  [
    "Reed",
    "Sì. Ieri ho parlato con il loro responsabile acquisti e mi ha confermato che la direzione ha approvato i due anni.",
    0.3,
  ],
  ["Alice", "Ottimo. E sul prezzo?", 0.4],
  [
    "Reed",
    "Otto per cento in più sul primo anno, poi resta fermo. Hanno chiesto però che l'integrazione con il loro gestionale sia pronta entro marzo, altrimenti vogliono uno sconto.",
    0.15,
  ],
  ["Flo", "Marzo è stretto. Il team mobile ha già due rilasci in quel periodo.", 0.6],
  ["Alice", "Quanto ci serve davvero per l'integrazione?", 0.25],
  [
    "Flo",
    "Direi sei settimane, se il loro tecnico risponde in fretta. Il problema è che l'ultima volta abbiamo aspettato dieci giorni per avere le credenziali di prova, e non possiamo permettercelo di nuovo.",
    0.8,
  ],
  ["Reed", "Posso chiedere io le credenziali questa settimana.", 0.1],
  ["Alice", "Va bene. Allora tu chiedi le credenziali, e Flo prepara una stima scritta entro venerdì.", 0.35],
  ["Flo", "D'accordo.", 0.5],
  [
    "Reed",
    "Un'ultima cosa: vogliono anche la formazione per due persone del loro supporto. Gliela possiamo fare a distanza, due mezze giornate, senza costi aggiuntivi se firmano entro fine mese.",
    0.2,
  ],
  ["Alice", "Mi sembra ragionevole. Mettiamolo nella proposta.", 0.45],
  ["Flo", "Allora io scrivo la stima, tu le credenziali, e Alice manda la proposta lunedì.", 0.3],
  ["Alice", "Perfetto, grazie a tutti.", 0],
];

/** Primo e ultimo campione dove l'audio supera la soglia, a finestre da 10 ms. */
function voiced(samples, threshold = 0.01, win = 480) {
  let first = -1;
  let last = samples.length;
  for (let i = 0; i + win < samples.length; i += win) {
    let sum = 0;
    for (let j = i; j < i + win; j++) sum += samples[j] * samples[j];
    if (Math.sqrt(sum / win) > threshold) {
      if (first < 0) first = i;
      last = i + win;
    }
  }
  return [Math.max(first, 0), last];
}

const dir = process.argv[2];
if (!dir) {
  console.error("uso: node scripts/speaker-bench-audio.mjs <cartella>");
  process.exit(1);
}
const tmp = join(dir, "tmp");
mkdirSync(tmp, { recursive: true });

const parts = [];
const truth = [];
let length = 0;
TURNS.forEach(([voice, text, gap], n) => {
  const aiff = join(tmp, `t${n}.aiff`);
  const raw = join(tmp, `t${n}.f32`);
  execFileSync("say", ["-v", voice, "-o", aiff, text]);
  execFileSync("ffmpeg", [
    "-y",
    "-loglevel",
    "error",
    "-i",
    aiff,
    "-f",
    "f32le",
    "-ac",
    "1",
    "-ar",
    `${RATE}`,
    raw,
  ]);
  const bytes = readFileSync(raw);
  const all = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.length / 4);
  const [a, b] = voiced(all);
  // solo la voce: le pause le decide la tabella
  const speech = all.slice(a, b);
  truth.push([
    Math.floor((length * 1000) / RATE),
    Math.floor(((length + speech.length) * 1000) / RATE),
    voice,
    text,
  ]);
  parts.push(speech, new Float32Array(Math.round(gap * RATE)));
  length += speech.length + Math.round(gap * RATE);
});
// un secondo di silenzio in coda, come a fine riunione
parts.push(new Float32Array(RATE));

const out = new Float32Array(parts.reduce((n, p) => n + p.length, 0));
let at = 0;
for (const p of parts) {
  out.set(p, at);
  at += p.length;
}
writeFileSync(join(dir, "conv.f32"), Buffer.from(out.buffer));
writeFileSync(join(dir, "truth.tsv"), truth.map((row) => row.join("\t")).join("\n") + "\n");
console.log(`${(out.length / RATE).toFixed(1)} s, ${truth.length} turni in ${dir}`);
