//! Trascrizione locale con whisper.cpp (whisper-rs). Su macOS usa Metal.

use crate::i18n::tr;
use crate::models::WhisperModelInfo;
use anyhow::{anyhow, Context, Result};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub const SAMPLE_RATE: u32 = 16_000;

/// Il modello per le nuove installazioni. Fuori da macOS whisper.cpp gira sulla CPU, senza
/// Metal: un modello grande non terrebbe il passo con la riunione.
pub const DEFAULT_MODEL: &str = if MAC { "large-v3-turbo-q5_0" } else { "small" };

const MAC: bool = cfg!(target_os = "macos");

/// (nome, MB, descrizione)
const MODELS: &[(&str, u32, (&str, &str))] = &[
    ("base", 142, ("Veloce, qualità base. Utile per provare.", "Fast, basic quality. Good for a first try.")),
    (
        "small",
        466,
        if MAC {
            ("Buon compromesso su Mac Intel.", "A good trade-off on Intel Macs.")
        } else {
            ("Consigliato: buona qualità e abbastanza veloce sulla CPU.", "Recommended: good quality and fast enough on the CPU.")
        },
    ),
    (
        "large-v3-turbo-q5_0",
        547,
        if MAC {
            ("Consigliato su Apple Silicon: quasi qualità large, veloce.", "Recommended on Apple Silicon: near-large quality, fast.")
        } else {
            ("Quasi qualità large, ma lento sulla CPU.", "Near-large quality, but slow on the CPU.")
        },
    ),
    ("large-v3-turbo", 1620, ("Qualità massima turbo, più memoria.", "Best turbo quality, more memory.")),
    ("medium", 1530, ("Alternativa multilingue robusta.", "A solid multilingual alternative.")),
];

pub fn model_catalog(dir: &Path) -> Vec<WhisperModelInfo> {
    MODELS
        .iter()
        .map(|(name, mb, desc)| WhisperModelInfo {
            name: (*name).into(),
            size_mb: *mb,
            downloaded: model_path(dir, name).exists(),
            description: tr(desc.0, desc.1).into(),
        })
        .collect()
}

pub fn is_known_model(name: &str) -> bool {
    MODELS.iter().any(|(n, _, _)| *n == name)
}

pub fn model_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("ggml-{name}.bin"))
}

/// I file ggml di whisper.cpp iniziano con il magic 0x67676d6c (little endian).
pub fn looks_like_ggml(head: &[u8]) -> bool {
    head.starts_with(b"lmgg")
}

pub fn model_url(name: &str) -> String {
    format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{name}.bin")
}

pub struct Transcriber {
    ctx: WhisperContext,
    path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    /// Le parole con i loro tempi, solo con `Transcriber::transcribe_words`.
    pub words: Vec<Word>,
}

/// Una parola con il punto (ms dall'inizio del blocco) in cui whisper la colloca.
#[derive(Debug, Clone)]
pub struct Word {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

impl Transcriber {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Err(tra!(
                "Modello Whisper non trovato ({}). Scaricalo dalle Impostazioni.",
                "Whisper model not found ({}). Download it from Settings.",
                path.display()
            ));
        }
        let mut params = WhisperContextParameters::default();
        params.use_gpu(true);
        let ctx = WhisperContext::new_with_params(
            path.to_str().context("percorso modello non valido")?,
            params,
        )
        .map_err(|e| tra!("caricamento modello whisper: {e:?}", "loading the whisper model: {e:?}"))?;
        Ok(Self { ctx, path: path.to_path_buf() })
    }

    /// `samples`: mono f32 a 16 kHz. `language`: "it", "en", ..., oppure "auto".
    pub fn transcribe(&self, samples: &[f32], language: &str, prompt: &str) -> Result<Vec<Segment>> {
        self.run(samples, language, prompt, false)
    }

    /// Come `transcribe`, ma ogni segmento porta anche le sue parole con i tempi.
    pub fn transcribe_words(&self, samples: &[f32], language: &str, prompt: &str) -> Result<Vec<Segment>> {
        self.run(samples, language, prompt, true)
    }

    fn run(&self, samples: &[f32], language: &str, prompt: &str, timed_words: bool) -> Result<Vec<Segment>> {
        let mut state = self
            .ctx
            .create_state()
            .map_err(|e| anyhow!("whisper state: {e:?}"))?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        params.set_n_threads(threads as i32);
        params.set_language(Some(if language.is_empty() { "auto" } else { language }));
        params.set_translate(false);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_token_timestamps(timed_words);
        if !prompt.is_empty() {
            params.set_initial_prompt(prompt);
        }

        // whisper.cpp vuole almeno ~1s di audio
        let mut buf;
        let input = if samples.len() < SAMPLE_RATE as usize + SAMPLE_RATE as usize / 10 {
            buf = samples.to_vec();
            buf.resize(SAMPLE_RATE as usize + SAMPLE_RATE as usize / 10, 0.0);
            &buf[..]
        } else {
            samples
        };

        state
            .full(params, input)
            .map_err(|e| anyhow!("whisper full: {e:?}"))?;
        let n = state
            .full_n_segments()
            .map_err(|e| anyhow!("whisper segments: {e:?}"))?;
        let mut out = Vec::new();
        for i in 0..n {
            let text = match state.full_get_segment_text_lossy(i) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let raw = clean_text(&text);
            let text = strip_echo(&raw, prompt);
            if text.is_empty() || is_hallucination(&text) {
                continue;
            }
            let t0 = state.full_get_segment_t0(i).unwrap_or(0) * 10;
            let t1 = state.full_get_segment_t1(i).unwrap_or(0) * 10;
            let words = if timed_words { fit_words(segment_words(&state, i), &raw, &text) } else { Vec::new() };
            out.push(Segment { start_ms: t0, end_ms: t1, text, words });
        }
        // la stessa eco può arrivare un segmento alla volta: due o più di fila si tolgono
        let echo: Vec<bool> = out.iter().map(|s| is_echo(&s.text, &prompt_words(prompt))).collect();
        let mut i = 0;
        out.retain(|_| {
            let alone = !(i > 0 && echo[i - 1]) && !echo.get(i + 1).copied().unwrap_or(false);
            let keep = !echo[i] || alone;
            i += 1;
            keep
        });
        Ok(out)
    }
}

/// Le parole di un segmento: i token di whisper sono pezzi di parola, e una parola nuova
/// comincia con uno spazio. I token speciali ("[_BEG_]", "<|it|>") non sono testo.
fn segment_words(state: &whisper_rs::WhisperState, segment: i32) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let n = state.full_n_tokens(segment).unwrap_or(0);
    for j in 0..n {
        let Ok(text) = state.full_get_token_text_lossy(segment, j) else { continue };
        if text.starts_with("[_") || text.starts_with("<|") || text.is_empty() {
            continue;
        }
        let Ok(data) = state.full_get_token_data(segment, j) else { continue };
        let (t0, t1) = (data.t0 * 10, data.t1 * 10);
        match words.last_mut() {
            Some(w) if !text.starts_with(' ') => {
                w.text.push_str(&text);
                w.end_ms = t1.max(w.end_ms);
            }
            _ => words.push(Word { start_ms: t0, end_ms: t1, text: text.trim().to_string() }),
        }
    }
    words.retain(|w| !w.text.is_empty());
    words
}

/// Le parole con il testo del segmento com'è dopo la pulizia: i token decodificati uno per uno
/// possono spezzare una lettera accentata («�»), e l'eco tolta dal testo non deve tornare quando
/// il segmento si divide tra chi parlava. `raw`: il testo di whisper; `text`: quello pulito.
/// Se le parole non si ritrovano nel testo non ce ne sono: il segmento resta intero.
fn fit_words(mut words: Vec<Word>, raw: &str, text: &str) -> Vec<Word> {
    let raw: Vec<&str> = raw.split_whitespace().collect();
    if words.len() != raw.len() {
        return if raw.join(" ") == text { words } else { Vec::new() };
    }
    for (w, r) in words.iter_mut().zip(&raw) {
        w.text = r.to_string();
    }
    // il testo pulito è il testo di whisper senza qualche parola (e con la punteggiatura toccata)
    let mut kept = Vec::new();
    let mut rest = words.into_iter();
    for token in text.split_whitespace() {
        let Some(mut w) = rest.by_ref().find(|w| self::words(&w.text) == self::words(token)) else {
            return Vec::new();
        };
        w.text = token.to_string();
        kept.push(w);
    }
    kept
}

/// Mantiene in memoria un solo modello caricato.
#[derive(Default)]
pub struct TranscriberCache {
    inner: Mutex<Option<std::sync::Arc<Transcriber>>>,
}

impl TranscriberCache {
    pub fn get(&self, path: &Path) -> Result<std::sync::Arc<Transcriber>> {
        let mut guard = self.inner.lock();
        if let Some(t) = guard.as_ref() {
            if t.path == path {
                return Ok(t.clone());
            }
        }
        *guard = None; // libera il modello precedente prima di caricarne uno nuovo
        let t = std::sync::Arc::new(Transcriber::load(path)?);
        *guard = Some(t.clone());
        Ok(t)
    }
}

impl TranscriberCache {
    /// Scarica il modello dalla memoria (verrà ricaricato alla prossima registrazione).
    pub fn clear(&self) {
        *self.inner.lock() = None;
    }
}

fn clean_text(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn prompt_words(prompt: &str) -> std::collections::HashSet<String> {
    words(prompt).into_iter().collect()
}

/// Una frase brevissima fatta solo di parole del prompt iniziale (un nome, di solito).
fn is_echo(sentence: &str, prompt: &std::collections::HashSet<String>) -> bool {
    let w = words(sentence);
    !w.is_empty() && w.len() <= 3 && w.iter().all(|x| prompt.contains(x))
}

/// Toglie l'eco del prompt iniziale: su rumore e pause whisper ripete le ultime parole
/// che gli sono state suggerite ("David. David. David."). Una frase sola resta, perché
/// può essere qualcuno che chiama davvero quella persona; due o più di fila no.
fn strip_echo(text: &str, prompt: &str) -> String {
    let prompt = prompt_words(prompt);
    if prompt.is_empty() {
        return text.to_string();
    }
    // frasi: fino alla parola che finisce con un punto
    let mut sentences: Vec<String> = Vec::new();
    let mut open = false;
    for token in text.split_whitespace() {
        if open {
            let last = sentences.last_mut().unwrap();
            last.push(' ');
            last.push_str(token);
        } else {
            sentences.push(token.to_string());
        }
        open = !token.ends_with(['.', '!', '?', '…']);
    }
    let echo: Vec<bool> = sentences.iter().map(|s| is_echo(s, &prompt)).collect();
    let mut out: Vec<String> = Vec::new();
    for (i, sentence) in sentences.iter().enumerate() {
        let in_run = echo[i] && ((i > 0 && echo[i - 1]) || echo.get(i + 1).copied().unwrap_or(false));
        if !in_run {
            out.push(sentence.clone());
            continue;
        }
        // l'eco comincia spesso in coda alla frase prima: "…il nuovo grafico, David. David. David."
        let starts_run = i == 0 || !echo[i - 1];
        if let (true, Some(prev)) = (starts_run, out.last_mut()) {
            if let Some((head, tail)) = prev.rsplit_once(", ") {
                if words(tail) == words(sentence) {
                    *prev = format!("{head}.");
                }
            }
        }
    }
    out.join(" ")
}

/// Frasi che whisper "allucina" sul silenzio o sul rumore (note soprattutto in italiano).
pub fn is_hallucination(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    let t = t.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace());
    if t.is_empty() {
        return true;
    }
    // [Musica], (applausi), *rumore* ...
    let s = text.trim();
    if (s.starts_with('[') && s.ends_with(']'))
        || (s.starts_with('(') && s.ends_with(')'))
        || (s.starts_with('*') && s.ends_with('*'))
        || s.starts_with('♪')
    {
        return true;
    }
    const KNOWN: &[&str] = &[
        "sottotitoli a cura di qtss",
        "sottotitoli creati dalla comunità amara.org",
        "sottotitoli e revisione a cura di qtss",
        "grazie per la visione",
        "grazie per l'attenzione e alla prossima",
        "iscriviti al canale",
        "thank you for watching",
        "thanks for watching",
        "subtitles by the amara.org community",
        "untertitel im auftrag des zdf",
        "untertitelung des zdf",
        "sous-titres réalisés para la communauté d'amara.org",
        "sous-titrage st' 501",
    ];
    KNOWN.iter().any(|k| t.contains(k))
}

/// Ricampionamento a 16 kHz con media a finestra (fa anche da filtro passa-basso grezzo).
pub fn resample_to_16k(input: &[f32], from_rate: u32) -> Vec<f32> {
    if from_rate == SAMPLE_RATE || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from_rate as f64 / SAMPLE_RATE as f64;
    let out_len = (input.len() as f64 / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let start = i as f64 * ratio;
        let end = start + ratio;
        if ratio >= 1.0 {
            let a = start.floor() as usize;
            let b = (end.ceil() as usize).min(input.len());
            let slice = &input[a..b.max(a + 1).min(input.len())];
            out.push(slice.iter().sum::<f32>() / slice.len() as f32);
        } else {
            // upsampling: interpolazione lineare
            let a = start.floor() as usize;
            let frac = (start - a as f64) as f32;
            let x0 = input[a.min(input.len() - 1)];
            let x1 = input[(a + 1).min(input.len() - 1)];
            out.push(x0 + (x1 - x0) * frac);
        }
    }
    out
}

pub fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hallucinations() {
        assert!(is_hallucination("Sottotitoli a cura di QTSS"));
        assert!(is_hallucination(" [Musica] "));
        assert!(is_hallucination("..."));
        assert!(!is_hallucination("Il deploy è previsto per giovedì."));
    }

    #[test]
    fn words_follow_the_cleaned_text() {
        let w = |t: &str, at: i64| Word { start_ms: at, end_ms: at + 100, text: t.into() };
        let texts = |words: &[Word]| words.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
        // l'eco tolta non torna, la virgola diventata punto segue il testo
        let words = vec![w("il", 0), w("grafico,", 100), w("David.", 200), w("David.", 300), w("Poi", 400)];
        let fitted = fit_words(words, "il grafico, David. David. Poi", "il grafico. Poi");
        assert_eq!(texts(&fitted), ["il", "grafico.", "Poi"]);
        assert_eq!(fitted[2].start_ms, 400);
        // una lettera spezzata tra due token prende il testo decodificato tutto insieme
        let fitted = fit_words(vec![w("\u{FFFD}\u{FFFD}tefan", 0), w("ciao", 100)], "Ştefan ciao", "Ştefan ciao");
        assert_eq!(texts(&fitted), ["Ştefan", "ciao"]);
        // parole che non si ritrovano: il segmento resta intero
        assert!(fit_words(vec![w("altro", 0)], "ciao a tutti", "ciao").is_empty());
    }

    #[test]
    fn prompt_echo_is_removed_but_a_single_call_stays() {
        let prompt = "Partecipanti: David Nussio, Marco Bianchi. Grafico di cura.";
        assert_eq!(
            strip_echo("non l'ha fatto, probabilmente ancora... David. David. David. Che abbiamo ipotizzato.", prompt),
            "non l'ha fatto, probabilmente ancora... Che abbiamo ipotizzato."
        );
        assert_eq!(
            strip_echo("Ma se iniziassimo subito il nuovo grafico, David. David. David. L'area ha bozzato.", prompt),
            "Ma se iniziassimo subito il nuovo grafico. L'area ha bozzato."
        );
        assert_eq!(strip_echo("David. David.", prompt), "");
        assert_eq!(strip_echo("David Nussio. Marco Bianchi.", prompt), "");
        // chiamare qualcuno una volta è una frase vera
        assert_eq!(strip_echo("David. Dopo ve lo faccio vedere.", prompt), "David. Dopo ve lo faccio vedere.");
        // ripetizioni che non vengono dal prompt non si toccano
        assert_eq!(strip_echo("No. No. No.", prompt), "No. No. No.");
        assert_eq!(strip_echo("No. No.", ""), "No. No.");
        assert!(looks_like_ggml(b"lmgg\x01\x00"));
        assert!(!looks_like_ggml(b"<!DOCTYPE html>"));
        assert!(!looks_like_ggml(b"lm"));
    }

    #[test]
    fn resample_lengths() {
        let input = vec![0.5f32; 48_000];
        let out = resample_to_16k(&input, 48_000);
        assert_eq!(out.len(), 16_000);
        assert!((out[100] - 0.5).abs() < 1e-6);
        let up = resample_to_16k(&vec![0.1f32; 8_000], 8_000);
        assert_eq!(up.len(), 16_000);
        let odd = resample_to_16k(&vec![0.2f32; 44_100], 44_100);
        assert!((odd.len() as i64 - 16_000).abs() <= 1);
    }
}
