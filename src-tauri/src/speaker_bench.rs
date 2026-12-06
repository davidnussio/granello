//! Banco di prova del cambio di chi parla: una conversazione con turni noti passa dal chunker
//! dal vivo e da whisper, e un clic simulato indica ogni nuovo parlante con un certo ritardo.
//! Misura quante parole vanno alla persona sbagliata e quanto passa dal clic al testo visibile.
//!
//! La conversazione si crea con `node scripts/speaker-bench-audio.mjs <cartella>` (voci di
//! macOS): `conv.f32` (mono float32 a 48 kHz) e `truth.tsv` (inizio_ms, fine_ms, voce, testo).
//! Whisper va misurato in release, come gira nell'app:
//!
//! GRANELLO_BENCH=cartella GRANELLO_MODEL=ggml-….bin CARGO_PROFILE_RELEASE_LTO=false \
//!   cargo test --release --lib speaker_switch -- --ignored --nocapture
//!
//! Misure del 30.11.2026 (large-v3-turbo-q5_0, 90 s, 13 cambi di voce): con l'attribuzione per
//! segmento e il cambio da 700 ms prima del clic, a 1–2 s di reazione andava al nome sbagliato
//! il 44–55% delle parole; dall'inizio della voce e per parola il 5–13%. Tagliare il blocco al
//! clic guadagna 1–2 s ma i blocchi corti fanno perdere o ripetere parole. Il ritardo del testo
//! (7–9 s di mediana, fino a 20) viene dai blocchi da 6–20 s, non da whisper (0,8 s a blocco).

use crate::audio::{Chunk, Chunker};
use crate::transcribe::{Segment, Transcriber};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const RATE: u32 = 48_000;
/// Il ciclo dal vivo legge l'audio ogni 200 ms.
const TICK_MS: i64 = 200;
/// `Session::set_speaker` fa valere il cambio da 700 ms prima del clic.
const BACKOFF_MS: i64 = 700;

struct Turn {
    start: i64,
    end: i64,
    who: String,
}

struct Click {
    /// Quando arriva il clic, sull'orologio dell'audio.
    at: i64,
    /// Da dove vale il cambio.
    from: i64,
    who: String,
}

#[derive(Clone, Copy)]
struct Variant {
    name: &'static str,
    /// Al clic il blocco in corso si chiude nel punto del cambio.
    cut: bool,
    /// Ogni parola va a chi parlava al suo inizio, non tutto il segmento a chi parlava all'inizio del segmento.
    words: bool,
    /// Il cambio vale dalla fine dell'ultima pausa prima del clic, non da 700 ms prima.
    onset: bool,
    /// Durata minima di un blocco (s).
    min_secs: f32,
}

/// Una parola trascritta: dove sta nel meeting, quando diventa visibile e a chi va.
struct Placed {
    mid: i64,
    visible: i64,
    who: String,
}

struct Report {
    words: usize,
    wrong: usize,
    /// Per ogni cambio: dal clic alla prima parola del nuovo turno visibile con il nome giusto.
    to_right_name: Vec<Option<i64>>,
    /// Per ogni cambio: dall'inizio del turno alla sua prima parola visibile, con qualsiasi nome.
    to_text: Vec<Option<i64>>,
    chunks: Vec<(i64, i64)>,
    whisper_ms: Vec<i64>,
}

type Cache = HashMap<(i64, usize), (Vec<Segment>, i64)>;

fn load(dir: &Path) -> (Vec<f32>, Vec<Turn>) {
    let bytes = std::fs::read(dir.join("conv.f32")).expect("conv.f32");
    let (frames, _) = bytes.as_chunks::<4>();
    let audio = frames.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let turns = std::fs::read_to_string(dir.join("truth.tsv"))
        .expect("truth.tsv")
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Turn { start: f[0].parse().unwrap(), end: f[1].parse().unwrap(), who: f[2].to_string() }
        })
        .collect();
    (audio, turns)
}

/// Il turno a cui appartiene un punto: quello che lo contiene, o il più vicino.
fn turn_at(turns: &[Turn], ms: i64) -> usize {
    let distance = |t: &Turn| {
        if ms < t.start {
            t.start - ms
        } else if ms > t.end {
            ms - t.end
        } else {
            0
        }
    };
    (0..turns.len()).min_by_key(|&i| distance(&turns[i])).unwrap()
}

/// Chi era indicato per il punto `ms`, contando solo i clic arrivati entro `now`.
fn who_at(clicks: &[Click], ms: i64, now: i64) -> &str {
    clicks.iter().rev().find(|c| c.at <= now && c.from <= ms).map(|c| c.who.as_str()).unwrap_or("?")
}

fn run(model: &Transcriber, audio: &[f32], turns: &[Turn], v: Variant, reaction: i64, cache: &mut Cache) -> Report {
    // il primo parlante è già indicato prima di cominciare; poi un clic per ogni cambio di voce
    let mut clicks = vec![Click { at: 0, from: -BACKOFF_MS, who: turns[0].who.clone() }];
    for w in turns.windows(2).filter(|w| w[0].who != w[1].who) {
        let at = w[1].start + reaction;
        clicks.push(Click { at, from: at - BACKOFF_MS, who: w[1].who.clone() });
    }

    // l'audio arriva a blocchetti da 200 ms, come dal dispositivo
    let shared = Arc::new(Mutex::new(Vec::new()));
    let mut chunker = Chunker::new("me", RATE, shared.clone(), 0).with_min_secs(v.min_secs);
    let tick = (RATE as i64 * TICK_MS / 1000) as usize;
    let mut emitted: Vec<(i64, Chunk)> = Vec::new();
    let mut applied = 0;
    let mut pos = 0;
    while pos < audio.len() {
        let end = (pos + tick).min(audio.len());
        shared.lock().extend_from_slice(&audio[pos..end]);
        pos = end;
        let now = pos as i64 * 1000 / RATE as i64;
        while applied < clicks.len() && clicks[applied].at <= now {
            if v.onset && applied > 0 {
                let at = clicks[applied].at;
                clicks[applied].from = chunker.speech_onset(at, 2500);
            }
            if v.cut {
                if let Some(c) = chunker.cut_at(clicks[applied].from) {
                    emitted.push((now, c));
                }
            }
            applied += 1;
        }
        if let (_, Some(c)) = chunker.poll(pos == audio.len()) {
            emitted.push((now, c));
        }
    }

    // un solo thread di trascrizione: un blocco aspetta che finisca il precedente
    let prompt = crate::vocabulary::whisper_prompt(&["David", "Alice", "Reed", "Flo"], &[], "Rinnovo contratto Nord");
    let mut free = 0;
    let mut placed = Vec::new();
    let mut report = Report { words: 0, wrong: 0, to_right_name: vec![], to_text: vec![], chunks: vec![], whisper_ms: vec![] };
    for (ready, chunk) in &emitted {
        let (segs, took) = cache.entry((chunk.start_ms, chunk.samples.len())).or_insert_with(|| {
            let started = Instant::now();
            let segs = model.transcribe_words(&chunk.samples, "it", &prompt).unwrap();
            (segs, started.elapsed().as_millis() as i64)
        });
        let start = free.max(*ready);
        let done = start + *took;
        free = done;
        report.whisper_ms.push(*took);
        report.chunks.push((chunk.start_ms, chunk.start_ms + chunk.samples.len() as i64 * 1000 / 16_000));
        for s in segs {
            let seg_who = who_at(&clicks, chunk.start_ms + s.start_ms, done).to_string();
            for w in &s.words {
                let who = if v.words { who_at(&clicks, chunk.start_ms + w.start_ms, done).to_string() } else { seg_who.clone() };
                placed.push(Placed { mid: chunk.start_ms + (w.start_ms + w.end_ms) / 2, visible: done, who });
            }
        }
    }

    for p in &placed {
        report.words += 1;
        if turns[turn_at(turns, p.mid)].who != p.who {
            report.wrong += 1;
        }
    }
    for (i, t) in turns.iter().enumerate().skip(1).filter(|(i, t)| turns[i - 1].who != t.who) {
        let click = t.start + reaction;
        let mine: Vec<&Placed> = placed.iter().filter(|p| turn_at(turns, p.mid) == i).collect();
        report.to_text.push(mine.iter().map(|p| p.visible - t.start).min());
        report.to_right_name.push(mine.iter().filter(|p| p.who == t.who).map(|p| p.visible - click).min());
    }
    report
}

fn median(mut v: Vec<i64>) -> i64 {
    v.sort();
    v[v.len() / 2]
}

#[test]
#[ignore]
fn speaker_switch() {
    let dir = std::env::var("GRANELLO_BENCH").expect("GRANELLO_BENCH");
    let model = std::env::var("GRANELLO_MODEL").expect("GRANELLO_MODEL");
    let (audio, turns) = load(Path::new(&dir));
    let model = Transcriber::load(Path::new(&model)).unwrap();
    let changes = turns.windows(2).filter(|w| w[0].who != w[1].who).count();
    println!("{:.1} s di audio, {} turni, {changes} cambi di voce", audio.len() as f64 / RATE as f64, turns.len());

    let base = Variant { name: "attuale", cut: false, words: false, onset: false, min_secs: 6.0 };
    let variants = [
        base,
        Variant { name: "per parola", words: true, ..base },
        Variant { name: "pausa+par.", words: true, onset: true, ..base },
        Variant { name: "pausa+taglio+par", cut: true, words: true, onset: true, ..base },
        Variant { name: "idem, min 4 s", cut: true, words: true, onset: true, min_secs: 4.0 },
        Variant { name: "idem, min 3 s", cut: true, words: true, onset: true, min_secs: 3.0 },
    ];
    let mut cache = Cache::new();
    println!(
        "\n{:<16} {:>8} {:>13} {:>22} {:>14} {:>9} {:>12}",
        "variante", "reazione", "parole errate", "clic → nome giusto", "turno → testo", "blocchi", "whisper/bl."
    );
    for v in variants {
        for reaction in [0, 500, 1000, 1500, 2000] {
            let r = run(&model, &audio, &turns, v, reaction, &mut cache);
            let right: Vec<i64> = r.to_right_name.iter().flatten().copied().collect();
            let never = r.to_right_name.iter().filter(|x| x.is_none()).count();
            let text: Vec<i64> = r.to_text.iter().flatten().copied().collect();
            println!(
                "{:<16} {:>6} ms {:>5}/{:<4} {:>3.0}% {:>7} med {:>6} max {:>2} mai {:>6} ms med {:>9} {:>9} ms",
                v.name,
                reaction,
                r.wrong,
                r.words,
                r.wrong as f64 * 100.0 / r.words as f64,
                median(right.clone()),
                right.iter().max().unwrap(),
                never,
                median(text),
                r.chunks.len(),
                median(r.whisper_ms.clone()),
            );
            if reaction == 1000 && v.cut {
                let lens: Vec<String> = r.chunks.iter().map(|(a, b)| format!("{:.1}", (b - a) as f64 / 1000.0)).collect();
                println!("    blocchi (s): {}", lens.join(" "));
            }
        }
    }
}
