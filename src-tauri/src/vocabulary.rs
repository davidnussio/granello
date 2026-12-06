//! Il vocabolario: parole che la trascrizione deve scrivere in un modo preciso, come i nomi
//! dei prodotti e le sigle. Whisper le riceve nel testo iniziale, che lo aiuta ma non lo
//! obbliga; dopo, ogni parola trascritta che coincide con una del vocabolario (senza badare a
//! maiuscole, spazi e trattini) viene riscritta nella forma giusta.

use std::collections::{HashMap, HashSet};

/// Quante parole tiene il vocabolario al massimo.
pub const MAX_TERMS: usize = 300;
/// Una voce più lunga non è una parola: è una frase, e non serve qui.
pub const MAX_CHARS: usize = 60;
/// Quanto testo iniziale dare a whisper. Ne legge al più 224 token e, se è più lungo, tiene la
/// fine: 600 caratteri ci stanno con margine anche con nomi stranieri, che costano più token.
const PROMPT_CHARS: usize = 600;
/// Una parola può arrivare spezzata fino a quattro pezzi ("E O C nurse").
const MAX_PIECES: usize = 4;

/// La forma con cui si confrontano le parole: solo lettere e cifre, minuscole.
fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Il vocabolario come si salva: spazi ripuliti, niente doppioni (anche scritti diversi), niente
/// voci vuote o troppo lunghe, al massimo `MAX_TERMS` voci.
pub fn clean(list: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for term in list {
        let term = term.split_whitespace().collect::<Vec<_>>().join(" ");
        if term.is_empty() || term.chars().count() > MAX_CHARS {
            continue;
        }
        let k = key(&term);
        if k.is_empty() || !seen.insert(k) {
            continue;
        }
        out.push(term);
        if out.len() == MAX_TERMS {
            break;
        }
    }
    out
}

/// Aggiunge una parola al vocabolario: se c'era già, scritta in un altro modo, vale la forma
/// nuova. `None` se il vocabolario è pieno.
pub fn add(list: &[String], term: &str) -> Option<Vec<String>> {
    let k = key(term);
    let mut out: Vec<String> = list.iter().filter(|t| key(t) != k).cloned().collect();
    if out.len() >= MAX_TERMS {
        return None;
    }
    out.push(term.to_string());
    Some(clean(&out))
}

/// Un pezzo di testo: una parola (lettere e cifre di fila) o ciò che sta tra due parole.
fn pieces(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut word = None;
    for (i, c) in text.char_indices() {
        let w = c.is_alphanumeric();
        if word != Some(w) {
            if i > start {
                out.push((word.unwrap_or(false), &text[start..i]));
            }
            start = i;
            word = Some(w);
        }
    }
    if start < text.len() {
        out.push((word.unwrap_or(false), &text[start..]));
    }
    out
}

/// Tra due pezzi della stessa parola ci può stare uno spazio, un trattino, un punto o una
/// barra ("doc vault", "eoc-nurse", "node.js"), non un punto seguito da spazio: lì finisce una frase.
fn joins(sep: &str) -> bool {
    matches!(sep, " " | "  " | "-" | " - " | "_" | "." | "/")
}

/// Riscrive nel testo le parole del vocabolario nella loro forma giusta: "Eocnurse", "eoc nurse"
/// ed "eoc-nurse" diventano "EOCnurse". Il resto del testo non cambia.
pub fn fix(text: &str, terms: &[String]) -> String {
    let by_key: HashMap<String, &str> = terms.iter().map(|t| (key(t), t.as_str())).filter(|(k, _)| !k.is_empty()).collect();
    if by_key.is_empty() {
        return text.to_string();
    }
    let parts = pieces(text);
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < parts.len() {
        let (is_word, piece) = parts[i];
        if !is_word {
            out.push_str(piece);
            i += 1;
            continue;
        }
        // la parola più lunga che si trova vince: "eoc nurse" è EOCnurse prima che EOC
        let mut found = None;
        let mut joined = String::new();
        let mut end = i;
        for n in 1..=MAX_PIECES {
            if n > 1 {
                // il pezzo successivo deve essere un separatore ammesso seguito da una parola
                let (Some(&(false, sep)), Some(&(true, _))) = (parts.get(end + 1), parts.get(end + 2)) else {
                    break;
                };
                if !joins(sep) {
                    break;
                }
                end += 2;
            }
            joined.push_str(&key(parts[end].1));
            // unire pezzi corti trova parole che non c'entrano: servono almeno quattro lettere
            if n > 1 && joined.chars().count() < 4 {
                continue;
            }
            if let Some(term) = by_key.get(&joined) {
                found = Some((end, *term));
            }
        }
        match found {
            Some((last, term)) => {
                out.push_str(term);
                i = last + 1;
            }
            None => {
                out.push_str(piece);
                i += 1;
            }
        }
    }
    out
}

/// Il testo iniziale per whisper: chi partecipa, le parole del vocabolario e il titolo.
/// Il titolo va per ultimo: su rumore e pause whisper ripete la fine del prompt, e un nome da
/// solo in coda finiva nella trascrizione ("David. David. David."). Whisper tiene la fine di un
/// prompt troppo lungo, quindi vocabolario e titolo stanno in coda e i nomi che non ci stanno
/// restano fuori, a partire dagli ultimi.
pub fn whisper_prompt(names: &[&str], terms: &[String], title: &str) -> String {
    let mut tail = String::new();
    let mut listed: Vec<&str> = Vec::new();
    for term in terms {
        // metà dello spazio al più per il vocabolario: i nomi servono altrettanto
        if listed.iter().map(|t| t.len() + 2).sum::<usize>() + term.len() > PROMPT_CHARS / 2 {
            break;
        }
        listed.push(term);
    }
    if !listed.is_empty() {
        tail.push_str(&format!("Termini: {}. ", listed.join(", ")));
    }
    if !title.is_empty() {
        tail.push_str(&format!("{title}."));
    }
    let mut kept: Vec<&str> = Vec::new();
    for name in names {
        let head = format!("Partecipanti: {}, {name}. ", kept.join(", "));
        if head.len() + tail.len() > PROMPT_CHARS {
            break;
        }
        kept.push(name);
    }
    let head = if kept.is_empty() { String::new() } else { format!("Partecipanti: {}. ", kept.join(", ")) };
    format!("{head}{tail}").trim_end().to_string()
}

/// Sostituisce `wrong` con `right` dove compare come parole intere, senza badare alle maiuscole.
/// `None` se nel testo non c'è.
pub fn replace_phrase(text: &str, wrong: &str, right: &str) -> Option<String> {
    let wrong: Vec<char> = wrong.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    if wrong.is_empty() {
        return None;
    }
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut i = 0;
    while i < chars.len() {
        let fits = i + wrong.len() <= chars.len()
            && (i == 0 || !chars[i - 1].is_alphanumeric())
            && chars.get(i + wrong.len()).is_none_or(|c| !c.is_alphanumeric())
            && chars[i..i + wrong.len()].iter().zip(&wrong).all(|(a, b)| same(*a, *b));
        if fits {
            out.push_str(right);
            i += wrong.len();
            changed = true;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn words_of_the_vocabulary_get_their_spelling() {
        let terms = v(&["EOCnurse", "EOCforms", "DocVault"]);
        assert_eq!(fix("Apriamo Eocnurse e poi eoc forms.", &terms), "Apriamo EOCnurse e poi EOCforms.");
        assert_eq!(fix("il doc vault, il doc-vault e il Doc Vault", &terms), "il DocVault, il DocVault e il DocVault");
        assert_eq!(fix("E O C nurse è pronto", &terms), "EOCnurse è pronto");
        // il resto del testo resta com'è, punteggiatura e spazi compresi
        assert_eq!(fix("Va bene,  grazie!", &terms), "Va bene,  grazie!");
        assert_eq!(fix("", &terms), "");
        assert_eq!(fix("eocnurse", &[]), "eocnurse");
    }

    #[test]
    fn a_full_stop_and_a_space_end_the_word() {
        let terms = v(&["DocVault"]);
        assert_eq!(fix("Parliamo del doc. Vault è un altro tema", &terms), "Parliamo del doc. Vault è un altro tema");
        assert_eq!(fix("doc.vault", &terms), "DocVault");
    }

    #[test]
    fn the_longest_match_wins_and_short_pieces_are_not_joined() {
        let terms = v(&["EOC", "EOCnurse", "Ada"]);
        assert_eq!(fix("eoc nurse e eoc", &terms), "EOCnurse e EOC");
        // "a da" sarebbe "ada", ma due pezzi così corti sono parole qualsiasi
        assert_eq!(fix("vado a da Marco", &terms), "vado a da Marco");
        assert_eq!(fix("ada", &terms), "Ada");
    }

    #[test]
    fn letters_with_accents_count_as_letters() {
        let terms = v(&["Città Studi"]);
        assert_eq!(fix("ci vediamo a città studi", &terms), "ci vediamo a Città Studi");
    }

    #[test]
    fn the_saved_vocabulary_is_tidy() {
        let long = "x".repeat(MAX_CHARS + 1);
        let list = v(&["  Doc   Vault ", "docvault", "", "EOCnurse", "  ", &long, "--"]);
        assert_eq!(clean(&list), v(&["Doc Vault", "EOCnurse"]));
        let many: Vec<String> = (0..MAX_TERMS + 10).map(|i| format!("Termine{i}")).collect();
        assert_eq!(clean(&many).len(), MAX_TERMS);
    }

    #[test]
    fn a_new_spelling_replaces_the_old_one() {
        assert_eq!(add(&v(&["Docvault", "EOCnurse"]), "DocVault"), Some(v(&["EOCnurse", "DocVault"])));
        assert_eq!(add(&[], "EOCforms"), Some(v(&["EOCforms"])));
        let full: Vec<String> = (0..MAX_TERMS).map(|i| format!("Termine{i}")).collect();
        assert_eq!(add(&full, "Nuovo"), None);
        assert_eq!(add(&full, "termine3").map(|l| l.len()), Some(MAX_TERMS));
    }

    #[test]
    fn the_prompt_keeps_vocabulary_and_title_at_the_end() {
        let terms = v(&["EOCnurse", "DocVault"]);
        assert_eq!(
            whisper_prompt(&["David", "Elena Rossi"], &terms, "Rilascio"),
            "Partecipanti: David, Elena Rossi. Termini: EOCnurse, DocVault. Rilascio."
        );
        assert_eq!(whisper_prompt(&[], &[], ""), "");
        assert_eq!(whisper_prompt(&["David"], &[], ""), "Partecipanti: David.");
        assert_eq!(whisper_prompt(&[], &terms, ""), "Termini: EOCnurse, DocVault.");
    }

    #[test]
    fn a_long_prompt_drops_the_last_names_first() {
        let names: Vec<String> = (0..80).map(|i| format!("Persona Numero{i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let terms: Vec<String> = (0..80).map(|i| format!("Prodotto{i}")).collect();
        let prompt = whisper_prompt(&names, &terms, "Revisione trimestrale");
        assert!(prompt.len() <= PROMPT_CHARS, "{} caratteri", prompt.len());
        assert!(prompt.starts_with("Partecipanti: Persona Numero0, Persona Numero1"));
        assert!(!prompt.contains("Numero79"));
        assert!(prompt.contains("Termini: Prodotto0, "));
        assert!(prompt.ends_with("Revisione trimestrale."));
    }

    #[test]
    fn a_correction_replaces_whole_words_only() {
        assert_eq!(
            replace_phrase("Apri eoc nurse, poi Eoc Nurse.", "eoc nurse", "EOCnurse").as_deref(),
            Some("Apri EOCnurse, poi EOCnurse.")
        );
        assert_eq!(replace_phrase("documento", "doc", "Doc").as_deref(), None);
        assert_eq!(replace_phrase("il doc è qui", "doc", "Doc").as_deref(), Some("il Doc è qui"));
        assert_eq!(replace_phrase("niente", "  ", "x"), None);
        assert_eq!(replace_phrase("ÀNCORA àncora", "àncora", "Àncora").as_deref(), Some("Àncora Àncora"));
    }
}
