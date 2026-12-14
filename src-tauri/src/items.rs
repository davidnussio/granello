//! Elementi che la Libreria mostra attraverso i meeting: decisioni, azioni e citazioni.
//! Non hanno una tabella: si leggono dal Markdown delle note, dove ogni blocco ha già
//! una forma leggibile.
//!
//! - decisione: il riquadro `> [!DECISION]`
//! - azione: una voce di checklist, `- [ ]` oppure `- [x]`
//! - citazione: il blocco `::: quote 12:34 Marco`
//!
//! Ogni elemento ha un id stabile, `<id del meeting>.<impronta>`: l'impronta viene dal tipo, da
//! dove sta (note o note AI) e dal testo, quindi non cambia se la nota cambia altrove né quando
//! un'azione si spunta. Cambia solo se cambia il testo dell'elemento.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Decision,
    Action,
    Quote,
}

/// Dove sta un elemento: nelle note dell'utente o nelle note AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Notes,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Stabile finché il testo resta quello (vedi l'intestazione del modulo).
    pub id: String,
    pub meeting_id: String,
    pub kind: ItemKind,
    pub source: Source,
    /// Il testo così com'è nella nota (Markdown in linea: menzioni, date, evidenziatore).
    pub text: String,
    /// Solo per le azioni: la voce è spuntata.
    pub done: bool,
    /// Solo per le citazioni: chi l'ha detta.
    pub who: Option<String>,
    /// Solo per le citazioni: il minuto del meeting, in millisecondi.
    pub ms: Option<i64>,
    /// La riga del Markdown dove comincia (per un'azione: quella della casella).
    #[serde(skip)]
    pub line: usize,
}

/// Gli elementi di un meeting: quelli delle note, più quelli delle note AI che le note
/// non hanno già (le note AI riprendono spesso le stesse azioni con altre parole).
pub fn of_meeting(meeting_id: &str, notes_md: &str, enhanced_md: Option<&str>) -> Vec<Item> {
    let mut items = extract(meeting_id, notes_md, Source::Notes);
    let known: Vec<(ItemKind, String, Vec<String>)> = items.iter().map(|i| (i.kind, key(&i.text), words(&i.text))).collect();
    for item in extract(meeting_id, enhanced_md.unwrap_or_default(), Source::Ai) {
        let (k, w) = (key(&item.text), words(&item.text));
        let repeated = known
            .iter()
            .any(|(kind, other, ow)| *kind == item.kind && (other.contains(&k) || k.contains(other.as_str()) || same_words(ow, &w)));
        if !repeated {
            items.push(item);
        }
    }
    items
}

/// Le parole che contano di un testo: minuscole, da tre lettere in su, senza date.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    let mut plain = String::new();
    while let Some(start) = rest.find("[[") {
        plain.push_str(&rest[..start]);
        rest = rest[start..].find("]]").map_or("", |end| &rest[start + end + 2..]);
    }
    plain.push_str(rest);
    for word in plain.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase) {
        if word.chars().count() >= 3 && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// Due testi che dicono la stessa cosa con un ordine o qualche parola diversa: quasi tutte le
/// parole del più corto (almeno tre) stanno nell'altro. Le note AI riscrivono così le azioni.
fn same_words(a: &[String], b: &[String]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    short.len() >= 3 && short.iter().filter(|w| long.contains(w)).count() * 10 >= short.len() * 8
}

/// L'impronta di un elemento: FNV-1a a 32 bit, la stessa su ogni computer e in ogni versione.
fn fingerprint(parts: &[&str]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for part in parts {
        for byte in part.bytes().chain([0]) {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    format!("{hash:08x}")
}

/// Il meeting a cui appartiene l'id di un elemento.
pub fn meeting_of(id: &str) -> Option<&str> {
    id.rsplit_once('.').map(|(meeting, _)| meeting).filter(|m| !m.is_empty())
}

/// Cosa cambiare in un'azione. Quello che manca resta com'è.
#[derive(Debug, Default)]
pub struct Change<'a> {
    pub done: Option<bool>,
    /// Chi la deve fare: una persona o un gruppo, senza `@[]`. Vuoto toglie l'assegnazione.
    pub assignee: Option<&'a str>,
    /// Il nuovo testo, in Markdown in linea.
    pub text: Option<&'a str>,
}

/// Il Markdown con l'azione cambiata. `None` se l'elemento non è un'azione o non si trova più
/// alla sua riga.
pub fn update(md: &str, item: &Item, change: &Change) -> Option<String> {
    if item.kind != ItemKind::Action {
        return None;
    }
    let mut lines: Vec<&str> = md.split('\n').collect();
    let raw = *lines.get(item.line)?;
    let (rest, _) = unquote(raw);
    let prefix = &raw[..raw.len() - rest.len()];
    let bullet = rest.chars().next()?;
    let (done, text) = task(rest)?;
    if key(text) != key(&item.text) {
        return None;
    }
    let done = change.done.unwrap_or(done);
    let mut text = change.text.map_or_else(|| text.to_string(), |t| t.trim().replace('\n', " "));
    if let Some(who) = change.assignee {
        text = assign(&text, who.trim().trim_start_matches("@[").trim_end_matches(']').trim());
    }
    let line = format!("{prefix}{bullet} [{}] {text}", if done { 'x' } else { ' ' });
    lines[item.line] = &line;
    Some(lines.join("\n"))
}

/// Il testo di un'azione assegnata a `who`: la prima menzione diventa la sua; senza menzioni,
/// la sua va in testa (`@[Elena Rossi]: …`). `who` vuoto toglie la prima menzione.
fn assign(text: &str, who: &str) -> String {
    let mention = text.find("@[").and_then(|start| text[start..].find(']').map(|end| (start, start + end + 1)));
    match (mention, who.is_empty()) {
        (Some((start, end)), false) => format!("{}@[{who}]{}", &text[..start], &text[end..]),
        (Some((start, end)), true) => {
            let after = text[end..].trim_start_matches(':').trim_start();
            format!("{}{after}", &text[..start]).trim().to_string()
        }
        (None, false) => format!("@[{who}]: {text}"),
        (None, true) => text.to_string(),
    }
}

/// Il testo ridotto a lettere e cifre, senza le date: serve solo a riconoscere i doppioni.
fn key(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("]]").map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// La riga senza rientro e senza i `>` dei riquadri che la contengono; `true` se ne aveva.
fn unquote(line: &str) -> (&str, bool) {
    let mut rest = line.trim_start();
    let mut quoted = false;
    while let Some(inner) = rest.strip_prefix('>') {
        quoted = true;
        rest = inner.trim_start();
    }
    (rest, quoted)
}

/// `- [ ] testo` → (spuntata, testo).
fn task(line: &str) -> Option<(bool, &str)> {
    let rest = line.strip_prefix(['-', '*', '+'])?.strip_prefix(' ')?.trim_start();
    let rest = rest.strip_prefix('[')?;
    let mark = rest.chars().next()?;
    let text = rest[mark.len_utf8()..].strip_prefix(']')?;
    let done = match mark {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    // dopo la casella serve uno spazio: `- [x]fatto` è testo, non una voce
    (text.is_empty() || text.starts_with(' ')).then(|| (done, text.trim()))
}

/// "12:34" oppure "1:02:03" in millisecondi.
pub(crate) fn parse_time(text: &str) -> Option<i64> {
    let parts: Vec<i64> = text.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match parts[..] {
        [m, s] => Some((m * 60 + s) * 1000),
        [h, m, s] => Some(((h * 60 + m) * 60 + s) * 1000),
        _ => None,
    }
}

fn extract(meeting_id: &str, md: &str, source: Source) -> Vec<Item> {
    let mut out = Vec::new();
    // `split` e non `lines`: le righe contate sono le stesse che `update` riscrive
    let mut lines = md.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).enumerate().peekable();
    let mut in_code = false;
    while let Some((at, raw)) = lines.next() {
        let item = |kind, text: String, line: usize| Item {
            id: String::new(),
            meeting_id: meeting_id.to_string(),
            kind,
            source,
            text,
            done: false,
            who: None,
            ms: None,
            line,
        };
        let (line, quoted) = unquote(raw);
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if let Some(info) = line.strip_prefix(":::").map(|l| l.trim_start_matches(':').trim()) {
            let Some(info) = info.strip_prefix("quote").filter(|i| i.is_empty() || i.starts_with(' ')) else {
                continue;
            };
            let mut text = Vec::new();
            for (_, body) in lines.by_ref() {
                let body = unquote(body).0;
                if body.starts_with(":::") {
                    break;
                }
                text.push(body.trim());
            }
            let info = info.trim();
            let (first, who) = info.split_once(' ').unwrap_or((info, ""));
            let ms = parse_time(first);
            let who = if ms.is_some() { who.trim() } else { info };
            let text = text.join(" ").trim().to_string();
            if !text.is_empty() {
                out.push(Item { who: (!who.is_empty()).then(|| who.to_string()), ms, ..item(ItemKind::Quote, text, at) });
            }
            continue;
        }
        if quoted && line.eq_ignore_ascii_case("[!DECISION]") {
            let mut text = Vec::new();
            while let Some((line, next)) = lines.peek().copied() {
                let (body, still) = unquote(next);
                if !still {
                    break;
                }
                lines.next();
                match task(body) {
                    // una checklist dentro la decisione resta un'azione
                    Some((done, action)) if !action.is_empty() => {
                        out.push(Item { done, ..item(ItemKind::Action, action.to_string(), line) })
                    }
                    Some(_) => {}
                    None if body.is_empty() => {}
                    None => text.push(body.trim_start_matches(['-', '*', '+']).trim()),
                }
            }
            let text = text.join(" ").trim().to_string();
            if !text.is_empty() {
                out.push(item(ItemKind::Decision, text, at));
            }
            continue;
        }
        if let Some((done, text)) = task(line) {
            if !text.is_empty() {
                out.push(Item { done, ..item(ItemKind::Action, text.to_string(), at) });
            }
        }
    }
    // l'id: due elementi uguali nella stessa parte si distinguono per quante volte compaiono prima
    let mut seen: Vec<String> = Vec::new();
    for item in &mut out {
        let kind = match item.kind {
            ItemKind::Decision => "decision",
            ItemKind::Action => "action",
            ItemKind::Quote => "quote",
        };
        let source = if source == Source::Ai { "ai" } else { "notes" };
        let text = match key(&item.text) {
            k if k.is_empty() => item.text.clone(),
            k => k,
        };
        let base = format!("{kind}\0{source}\0{text}");
        let nth = seen.iter().filter(|s| **s == base).count().to_string();
        item.id = format!("{meeting_id}.{}", fingerprint(&[kind, source, &text, &nth]));
        seen.push(base);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: &str = "\
## Dove siamo

::: quote 11:48 Marco Bianchi
Se non arriviamo al 10%, guardiamo altrove.
:::

::: quote Elena
Senza minuto.
:::

::: poll Quando?
- [3] Giovedì
:::

> [!DECISION]
> Controproposta: 8% su due anni.
> Scade il [[2026-12-01]].

> [!NOTE]
> Solo una nota.

```
- [ ] dentro il codice non conta
```

- [x] Calcolare il margine
- [ ] @[Elena Rossi]: mandare la controproposta entro il [[2026-11-22]]
  - [ ] Voce rientrata
- [ ]
";

    #[test]
    fn reads_decisions_actions_and_quotes_from_the_notes() {
        let items = extract("m1", NOTES, Source::Notes);
        let of = |kind| items.iter().filter(|i| i.kind == kind).collect::<Vec<_>>();

        let quotes = of(ItemKind::Quote);
        assert_eq!(quotes.len(), 2);
        assert_eq!(quotes[0].text, "Se non arriviamo al 10%, guardiamo altrove.");
        assert_eq!(quotes[0].who.as_deref(), Some("Marco Bianchi"));
        assert_eq!(quotes[0].ms, Some(708_000));
        assert_eq!((quotes[1].who.as_deref(), quotes[1].ms), (Some("Elena"), None));

        let decisions = of(ItemKind::Decision);
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].text, "Controproposta: 8% su due anni. Scade il [[2026-12-01]].");

        let actions = of(ItemKind::Action);
        assert_eq!(actions.iter().map(|a| a.done).collect::<Vec<_>>(), vec![true, false, false]);
        assert_eq!(actions[2].text, "Voce rientrata");
        assert!(items.iter().all(|i| i.meeting_id == "m1"));
    }

    #[test]
    fn ai_notes_add_only_what_the_notes_do_not_have() {
        let enhanced = "\
- [ ] Elena Rossi: mandare la controproposta
- [ ] Fissare la call di chiusura

> [!DECISION]
> Controproposta: 8% su due anni.
";
        let items = of_meeting("m1", NOTES, Some(enhanced));
        let actions: Vec<&str> = items.iter().filter(|i| i.kind == ItemKind::Action).map(|i| i.text.as_str()).collect();
        assert_eq!(actions.len(), 4);
        assert_eq!(actions[3], "Fissare la call di chiusura");
        assert_eq!(items.iter().filter(|i| i.kind == ItemKind::Decision).count(), 1);
        assert_eq!(of_meeting("m1", NOTES, None), extract("m1", NOTES, Source::Notes));
    }

    #[test]
    fn a_checklist_inside_a_decision_stays_an_action() {
        let items = extract("m1", "> [!decision]\n> Si parte a marzo.\n> - [ ] Avvisare il cliente\n\nTesto", Source::Notes);
        assert_eq!(items.len(), 2);
        assert_eq!((items[0].kind, items[0].text.as_str()), (ItemKind::Action, "Avvisare il cliente"));
        assert_eq!((items[1].kind, items[1].text.as_str()), (ItemKind::Decision, "Si parte a marzo."));
    }

    #[test]
    fn ai_notes_that_say_the_same_with_other_words_are_not_repeated() {
        let notes = "- [ ] @[Elena Rossi]: mandare la controproposta al cliente entro venerdì";
        let enhanced = "- [ ] Elena Rossi manderà al cliente la controproposta entro venerdì\n- [ ] Prenotare la sala";
        let items = of_meeting("m1", notes, Some(enhanced));
        assert_eq!(items.len(), 2, "{items:?}");
        assert_eq!((items[0].source, items[1].source), (Source::Notes, Source::Ai));
        assert_eq!(items[1].text, "Prenotare la sala");
    }

    #[test]
    fn ids_stay_the_same_until_the_text_changes() {
        let before = of_meeting("m1", NOTES, None);
        assert!(before.iter().all(|i| i.id.starts_with("m1.") && meeting_of(&i.id) == Some("m1")));
        let ids: std::collections::HashSet<&str> = before.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.len(), before.len(), "ogni elemento ha il suo id");

        // spuntare un'azione o scrivere altro nella nota non cambia gli id
        let edited = format!("# In cima\n\nUna riga nuova.\n\n{}", NOTES.replace("- [ ] Voce rientrata", "- [x] Voce rientrata"));
        let after = of_meeting("m1", &edited, None);
        assert_eq!(before.iter().map(|i| &i.id).collect::<Vec<_>>(), after.iter().map(|i| &i.id).collect::<Vec<_>>());

        // due azioni uguali hanno id diversi; le stesse parole nelle note AI anche
        let twice = extract("m1", "- [ ] Chiamare Anna\n- [ ] Chiamare Anna", Source::Notes);
        assert_ne!(twice[0].id, twice[1].id);
        let ai = extract("m1", "- [ ] Chiamare Anna", Source::Ai);
        assert_ne!(ai[0].id, twice[0].id);
        assert_eq!(meeting_of("senza-punto"), None);
    }

    #[test]
    fn updates_an_action_in_place() {
        let md = "Intro\n\n> [!DECISION]\n> Si parte.\n> - [ ] Avvisare il cliente\n\n  - [ ] @[Elena Rossi]: mandare la controproposta\n- [x] Fatto";
        let items = extract("m1", md, Source::Notes);
        let find = |text: &str| items.iter().find(|i| i.text.contains(text)).unwrap().clone();

        let done = Change { done: Some(true), ..Change::default() };
        let out = update(md, &find("Avvisare"), &done).unwrap();
        assert!(out.contains("> - [x] Avvisare il cliente"), "{out}");
        assert_eq!(out.lines().count(), md.lines().count());

        let to_marco = Change { assignee: Some("Marco Bianchi"), ..Change::default() };
        let out = update(md, &find("controproposta"), &to_marco).unwrap();
        assert!(out.contains("\n  - [ ] @[Marco Bianchi]: mandare la controproposta\n"), "{out}");
        let out = update(md, &find("Avvisare"), &Change { assignee: Some("@[Anna]"), ..Change::default() }).unwrap();
        assert!(out.contains("> - [ ] @[Anna]: Avvisare il cliente"), "{out}");
        let out = update(md, &find("controproposta"), &Change { assignee: Some(""), ..Change::default() }).unwrap();
        assert!(out.contains("  - [ ] mandare la controproposta"), "{out}");

        let reopen = Change { done: Some(false), text: Some("Rifare il conto"), ..Change::default() };
        assert!(update(md, &find("Fatto"), &reopen).unwrap().ends_with("- [ ] Rifare il conto"));

        // solo le azioni, e solo se la riga è ancora quella
        assert!(update(md, &find("Si parte"), &done).is_none());
        assert!(update("Altro testo", &find("Fatto"), &done).is_none());
    }
}
