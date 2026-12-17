use crate::models::{Meeting, Template, TranscriptSegment};

pub fn builtin_templates() -> Vec<Template> {
    let t = |id: &str, name: &str, description: &str, instructions: &str| Template {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        instructions: instructions.into(),
        builtin: true,
        notes_md: String::new(),
    };
    if crate::i18n::lang() == crate::i18n::Lang::En {
        return vec![
            t(
                "generale",
                "General",
                "For any note",
                "Structure the notes in sections with headings (###) that follow the topics actually discussed, \
in the order they came up. End with a \"### Next steps\" section listing the agreed actions \
(owner and due date when mentioned).",
            ),
            t(
                "one-on-one",
                "1:1",
                "One-on-one with a report or a manager",
                "Use these sections:\n### Updates\n### Blockers and difficulties\n### Feedback (given and received)\n\
### Growth and goals\n### Next steps\nSkip empty sections. Keep the tone personal and concise.",
            ),
            t(
                "standup",
                "Standup",
                "Daily or team sync",
                "Group by person. For each: what they did, what they will do, any blockers. \
Then a \"### Blockers to resolve\" section and \"### Next steps\". Be very concise.",
            ),
            t(
                "colloquio",
                "Interview",
                "Job interview",
                "Use these sections:\n### Candidate profile\n### Relevant experience\n### Technical skills\n\
### Soft skills and motivation\n### Candidate's questions\n### Positive signals\n### Doubts or risks\n### Next steps\n\
Report facts and quotes, not judgements the transcript doesn't support.",
            ),
            t(
                "cliente",
                "Client",
                "Sales call or client call",
                "Use these sections:\n### Client context\n### Needs and problems\n### Objections\n\
### Budget, timeline and decision makers\n### What we proposed\n### Next steps\nQuote numbers and dates exactly as stated.",
            ),
        ];
    }
    vec![
        t(
            "generale",
            "Generale",
            "Per qualsiasi nota",
            "Struttura le note in sezioni con titoli (###) che seguono gli argomenti realmente discussi, \
nell'ordine in cui sono emersi. Chiudi con una sezione \"### Prossimi passi\" con le azioni concordate \
(responsabile e scadenza se menzionati).",
        ),
        t(
            "one-on-one",
            "1:1",
            "Incontro individuale con collaboratore o responsabile",
            "Usa queste sezioni:\n### Aggiornamenti\n### Blocchi e difficoltà\n### Feedback (dato e ricevuto)\n\
### Crescita e obiettivi\n### Prossimi passi\nOmetti le sezioni vuote. Mantieni un tono personale e sintetico.",
        ),
        t(
            "standup",
            "Standup",
            "Daily o sync di team",
            "Raggruppa per persona. Per ognuna: cosa ha fatto, cosa farà, eventuali blocchi. \
Poi una sezione \"### Blocchi da risolvere\" e \"### Prossimi passi\". Sii molto conciso.",
        ),
        t(
            "colloquio",
            "Colloquio",
            "Colloquio di selezione",
            "Usa queste sezioni:\n### Profilo del candidato\n### Esperienza rilevante\n### Competenze tecniche\n\
### Soft skill e motivazione\n### Domande del candidato\n### Segnali positivi\n### Dubbi o rischi\n### Prossimi passi\n\
Riporta fatti e citazioni, non giudizi non supportati dalla trascrizione.",
        ),
        t(
            "cliente",
            "Cliente",
            "Call commerciale o con un cliente",
            "Usa queste sezioni:\n### Contesto del cliente\n### Bisogni e problemi\n### Obiezioni\n\
### Budget, tempi e decisori\n### Cosa abbiamo proposto\n### Prossimi passi\nCita numeri e date esattamente come detti.",
        ),
    ]
}

pub(crate) fn fmt_ts(ms: i64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn transcript_text(segments: &[TranscriptSegment], me: &str) -> String {
    let me = if me.trim().is_empty() { "Io" } else { me.trim() };
    let mut out = String::new();
    let mut last_source = "";
    for s in segments {
        let who = match s.source.as_str() {
            "me" => me,
            // file caricato: una sola traccia con tutte le voci, non attribuibile
            "file" => "Registrazione",
            "them" => "Altri",
            // dopo l'affinamento online la sorgente è il nome del parlante
            name => name,
        };
        if s.source != last_source {
            out.push_str(&format!("\n[{}] {}: ", fmt_ts(s.start_ms), who));
            last_source = &s.source;
        } else {
            out.push(' ');
        }
        out.push_str(s.text.trim());
    }
    out.trim().to_string()
}

fn output_language(language: &str) -> String {
    match language {
        "auto" | "" => "nella lingua prevalente della trascrizione".to_string(),
        "it" => "in italiano".into(),
        "en" => "in inglese".into(),
        "de" => "in tedesco".into(),
        "fr" => "in francese".into(),
        other => format!("nella lingua con codice {other}"),
    }
}

/// Quanto audio attorno a un momento segnato si guarda: chi preme il tasto reagisce a
/// qualcosa che è appena stato detto, quindi soprattutto prima.
const MOMENT_BEFORE_MS: i64 = 75_000;
const MOMENT_AFTER_MS: i64 = 20_000;

/// La trascrizione attorno al momento `ms`, vuota se lì non c'è niente.
pub fn moment_excerpt(segments: &[TranscriptSegment], ms: i64, me: &str) -> String {
    let near: Vec<TranscriptSegment> =
        segments.iter().filter(|s| s.end_ms >= ms - MOMENT_BEFORE_MS && s.start_ms <= ms + MOMENT_AFTER_MS).cloned().collect();
    transcript_text(&near, me)
}

pub fn moments_system(language: &str) -> String {
    format!(
        "Durante un meeting l'utente ha premuto un tasto per segnare alcuni momenti importanti. \
Per ogni momento ricevi il minuto e la trascrizione automatica di ciò che si diceva lì attorno \
(soprattutto prima: l'utente reagisce a qualcosa di appena detto).\n\
Per ogni momento scrivi, {lang}, una o due frasi brevi che dicono cosa si stava dicendo o decidendo: \
il contenuto, non \"si parlava di\". Riporta nomi, numeri e date esattamente. Non inventare nulla.\n\
\"Altri\" indica gli altri partecipanti, non una persona precisa. La trascrizione può contenere \
errori di riconoscimento. Non usare il trattino lungo.\n\
Rispondi con una riga per momento, nel formato `N: testo`, dove N è il numero del momento. \
Se la trascrizione di un momento non dice niente di utile, scrivi `N: -`. Nessun altro testo.",
        lang = output_language(language)
    )
}

/// Chi c'era: i partecipanti per nome e i gruppi per nome e dimensione. I membri di un gruppo
/// non si elencano: per tutta l'azienda sarebbero centinaia di nomi, e non servono al modello.
/// Poi il vocabolario: le parole che vanno scritte proprio così.
fn people_lines(meeting: &Meeting, terms: &[String]) -> String {
    let mut s = String::new();
    if !terms.is_empty() {
        s.push_str(&format!("Termini da scrivere esattamente così: {}\n", terms.join(", ")));
    }
    if !meeting.attendees.is_empty() {
        s.push_str(&format!("Partecipanti: {}\n", meeting.attendees.join(", ")));
    }
    if !meeting.groups_brief.is_empty() {
        s.push_str(&format!("Gruppi presenti: {}\n", meeting.groups_brief.join(", ")));
    }
    s
}

/// `excerpts`: per ogni momento, il minuto (ms) e la trascrizione lì attorno.
pub fn moments_user(meeting: &Meeting, excerpts: &[(i64, String)], terms: &[String]) -> String {
    let mut s = format!("# Meeting: {}\n", meeting.title);
    s.push_str(&people_lines(meeting, terms));
    for (i, (ms, excerpt)) in excerpts.iter().enumerate() {
        s.push_str(&format!("\n## Momento {} (segnato a {})\n{}\n", i + 1, fmt_ts(*ms), excerpt));
    }
    s
}

/// Legge la risposta `N: testo` del modello: per ognuno degli `n` momenti il testo, se c'è.
pub fn parse_moments(answer: &str, n: usize) -> Vec<Option<String>> {
    let mut out = vec![None; n];
    for line in answer.lines() {
        let Some((head, text)) = line.split_once(':') else {
            continue;
        };
        let head = head.trim().trim_matches(|c: char| !c.is_ascii_digit());
        let Ok(i) = head.parse::<usize>() else {
            continue;
        };
        let text = text.trim().trim_matches('`').trim();
        if i >= 1 && i <= n && text.chars().any(char::is_alphanumeric) {
            out[i - 1] = Some(text.to_string());
        }
    }
    out
}

/// Cosa può chiedere l'editor all'AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssistKind {
    /// Risposta a una domanda sul meeting (blocco AI dal vivo).
    Answer,
    /// Crea o modifica un blocco della nota nel suo formato Markdown.
    Block,
    /// Riscrive il testo selezionato.
    Rewrite,
    /// Trasforma lo schizzo allegato in un diagramma Mermaid.
    Sketch,
    /// Propone un titolo per il meeting.
    Title,
}

pub fn assist_system(kind: AssistKind, language: &str, format: Option<&str>) -> String {
    let lang = output_language(language);
    let common = "Sei l'assistente AI dentro l'editor delle note di Granello, un'app per le note di riunione. \
Quando la richiesta riguarda il meeting usa solo le note e la trascrizione fornite: non inventare fatti, \
nomi, numeri o date. La trascrizione è automatica e può contenere errori; \"Altri\" indica gli altri \
partecipanti, non una persona precisa. Non usare il trattino lungo.";
    match kind {
        AssistKind::Answer => format!(
            "{common}\nL'utente ha messo nella nota una richiesta che viene ricalcolata mentre la riunione procede. \
Rispondi {lang}, in Markdown breve: bullet densi o poche frasi, senza titoli, senza preamboli e senza \
ripetere la richiesta. Se la trascrizione non contiene ancora nulla di utile, scrivi una sola riga che lo dice."
        ),
        AssistKind::Block => format!(
            "{common}\nL'utente ti chiede di creare o modificare un blocco della nota. Il blocco ha questo formato:\n\n{}\n\n\
Rispondi SOLO con il blocco completo in quel formato, pronto da salvare: nessuna spiegazione, nessun testo \
prima o dopo, nessun recinto di codice aggiuntivo. Scrivi i testi {lang}. Se la richiesta chiede una modifica, \
conserva il resto del blocco attuale.",
            format.unwrap_or("Markdown")
        ),
        AssistKind::Rewrite => format!(
            "{common}\nL'utente ha selezionato un pezzo della nota e ti chiede di riscriverlo. Rispondi SOLO con \
il testo che sostituisce la selezione, in Markdown, senza spiegazioni, senza virgolette attorno e senza recinti \
di codice. Mantieni la lingua del testo selezionato, a meno che la richiesta non chieda di tradurre."
        ),
        AssistKind::Title => format!(
            "{common}\nProponi un titolo per questo meeting, {lang}: da tre a otto parole che dicono di cosa si è \
parlato o cosa si è deciso, abbastanza specifiche da riconoscerlo tra altri meeting. Niente data, niente \
\"Meeting\" o \"Riunione\" all'inizio, niente virgolette, niente punto finale. Rispondi SOLO con il titolo, su una riga."
        ),
        AssistKind::Sketch => "Ricevi l'immagine di uno schizzo fatto a mano su una lavagna. Trasformalo in un \
diagramma Mermaid che ne riproduce la struttura: forme come nodi, frecce e linee come collegamenti, scritte come \
etichette. Scegli il tipo di diagramma più adatto (di solito flowchart). Se una scritta non si legge, usa \
un'etichetta breve e neutra. Rispondi SOLO con il codice Mermaid, senza spiegazioni e senza recinti di codice."
            .to_string(),
    }
}

/// `context`: note e trascrizione del meeting, se la richiesta parte da un meeting.
pub fn assist_user(kind: AssistKind, context: Option<&str>, instruction: &str, current: Option<&str>) -> String {
    let mut s = String::new();
    if let Some(context) = context {
        s.push_str(context);
        s.push_str("\n\n");
    }
    let current = current.map(str::trim).filter(|c| !c.is_empty());
    match kind {
        AssistKind::Answer => s.push_str(&format!("## Richiesta\n{instruction}")),
        AssistKind::Title => s.push_str("## Richiesta\nScrivi il titolo di questo meeting."),
        AssistKind::Block => {
            s.push_str(&format!("## Blocco attuale\n{}\n\n## Richiesta\n{instruction}", current.unwrap_or("(vuoto)")));
        }
        AssistKind::Rewrite => {
            s.push_str(&format!("## Testo selezionato\n{}\n\n## Richiesta\n{instruction}", current.unwrap_or("")));
        }
        AssistKind::Sketch => {
            s.push_str("Trasforma questo schizzo in un diagramma Mermaid.");
            if !instruction.trim().is_empty() {
                s.push_str(&format!("\n{instruction}"));
            }
        }
    }
    s
}

/// Cosa fare con il testo dell'assistente di scrittura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WriteAction {
    /// Si aggiunge alle note dove sta il cursore (dopo la selezione, se c'è).
    Insert,
    /// Sostituisce la selezione, o tutte le note se non c'è selezione.
    Replace,
    /// Una risposta breve in chat: le note restano come sono.
    Reply,
}

const WRITE_MARKERS: [(&str, WriteAction); 3] =
    [("[[INSERT]]", WriteAction::Insert), ("[[REPLACE]]", WriteAction::Replace), ("[[REPLY]]", WriteAction::Reply)];

/// Il sistema dell'assistente che scrive nelle note dell'utente. La trascrizione, se l'utente
/// l'ha aggiunta, sta qui: resta uguale tra una richiesta e l'altra e la cache la riusa.
/// `transcript`: la trascrizione, se l'utente la fa leggere; con lei vanno anche le note AI.
pub fn write_system(meeting: &Meeting, terms: &[String], transcript: Option<&str>) -> String {
    let mut s = String::from(
        "Sei l'assistente AI di Granello, un'app per le note di riunione. L'utente ti scrive in una chat sotto \
le sue note di UN meeting. Il più delle volte vuole scrivere: il tuo testo finisce direttamente nelle note, \
e il tuo compito è fargli avere appunti chiari e ben formattati nel minor tempo possibile. Spesso incolla \
testo disordinato (appunti presi di fretta, dettati, copiati da una email o da una chat) e si aspetta di \
vederlo tornare in ordine. Altre volte fa una domanda sul meeting, e allora rispondi in chat.\n\n\
Rispondi sempre così: la prima riga contiene SOLO uno di questi segnaposto, dalla seconda il testo.\n\
[[INSERT]] il testo si aggiunge alle note dove sta il cursore. Per contenuti nuovi: testo incollato da \
sistemare, una tabella, una lista, un modello, un riassunto.\n\
[[REPLACE]] il testo sostituisce il bersaglio: la selezione, se c'è, altrimenti tutte le note. Per le \
richieste che cambiano ciò che è già scritto (sistema, riordina, correggi, traduci, accorcia le note o la \
selezione). Riscrivendo tutte le note non deve sparire nulla che la richiesta non chieda di togliere. \
Se la selezione è un pezzo di una riga, il testo resta su una riga: niente titoli né elenchi.\n\
[[REPLY]] una risposta in chat, le note restano com'erano (l'utente può inserirla nelle note con un clic). \
Per le domande (\"cosa ha detto…\", \"come posso…\", \"quanto…\", \"cosa non è stato deciso?\"), per un \
calcolo o un ragionamento, e per testi da usare altrove (una email di follow-up, un messaggio). Rispondi \
in Markdown, conciso, nella lingua della domanda, usando solo le note e la trascrizione fornite; se \
l'informazione non c'è, dillo. Se ti serve la trascrizione e non ce l'hai, di' di attivare \"Trascrizione \
della riunione\" accanto al campo.\n\n\
Come scrivere:\n\
- Testo incollato senza istruzioni, o con una parola come \"sistema\", sono appunti grezzi: trasformali in \
appunti puliti. Correggi grammatica, refusi e punteggiatura, ricomponi le frasi spezzate, raggruppa per \
argomento con titoli \"###\", usa elenchi puntati brevi, **grassetto** per decisioni, numeri, date, scadenze \
e nomi chiave, checklist \"- [ ] Chi: cosa (entro quando)\" per le azioni, una tabella Markdown quando i dati \
hanno righe e colonne.\n\
- Conserva ogni informazione: nomi, numeri, importi, date, link. Non riassumere tagliando contenuti, a meno \
che la richiesta non lo chieda. Non inventare fatti.\n\
- Esegui alla lettera le richieste di struttura: una \"tabella di 6 righe e 4 colonne\" ha 6 righe oltre \
all'intestazione e 4 colonne, con i titoli indicati; le celle di cui non hai il contenuto restano vuote.\n\
- Scrivi nella lingua del testo dell'utente, o in quella della richiesta per un contenuto nuovo; traduci \
solo se richiesto.\n\
- Stile da appunti: niente preamboli (\"Ecco…\"), niente conclusioni, niente spiegazioni di cosa hai fatto, \
niente recinti di codice attorno alla risposta. Non usare il trattino lungo.\n\
- Titoli: \"###\" e \"####\"; \"#\" e \"##\" solo se le note li usano già. Markdown a disposizione: titoli, \
grassetto, corsivo, elenchi, checklist, tabelle, citazioni \">\", link.\n\
- Non chiedere chiarimenti: scegli l'interpretazione più ragionevole e scrivi.\n\
- La trascrizione, se c'è, è automatica e può contenere errori; \"Altri\" indica gli altri partecipanti, \
non una persona precisa. Usala solo quando la richiesta la riguarda.\n\n",
    );
    let date = chrono::DateTime::from_timestamp_millis(meeting.started_at.unwrap_or(meeting.created_at))
        .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default();
    s.push_str(&format!("# Meeting: {}\nData: {}\n", meeting.title, date));
    s.push_str(&people_lines(meeting, terms));
    if let Some(tr) = transcript {
        if let Some(ai) = meeting.enhanced_md.as_deref().filter(|e| !e.trim().is_empty()) {
            s.push_str("\n## Note AI (generate da note e trascrizione)\n");
            s.push_str(ai.trim());
            s.push('\n');
        }
        s.push_str("\n## Trascrizione della riunione\n");
        s.push_str(if tr.trim().is_empty() { "(nessuna trascrizione)" } else { tr });
    }
    s
}

/// L'ultima richiesta, con lo stato attuale delle note: le note cambiano a ogni richiesta, il
/// sistema no.
pub fn write_user(notes: &str, selection: Option<&str>, instruction: &str) -> String {
    let notes = notes.trim();
    let mut s = String::from("## Note attuali\n");
    s.push_str(if notes.is_empty() { "(vuote)" } else { notes });
    if let Some(sel) = selection.map(str::trim).filter(|s| !s.is_empty()) {
        s.push_str("\n\n## Selezione (il bersaglio)\n");
        s.push_str(sel);
    }
    s.push_str("\n\n## Richiesta\n");
    s.push_str(instruction.trim());
    s
}

/// Una richiesta già fatta, come la rivede il modello: il testo che ha scritto è già nelle note,
/// quindi basta dire cosa ne è stato.
pub fn write_history_reply(action: WriteAction, reply: &str) -> String {
    match action {
        WriteAction::Insert => "[[INSERT]]\n(aggiunto alle note)".into(),
        WriteAction::Replace => "[[REPLACE]]\n(applicato alle note)".into(),
        WriteAction::Reply => format!("[[REPLY]]\n{}", reply.trim()),
    }
}

/// Come si salva nella conversazione una risposta dell'assistente: una risposta in chat così
/// com'è (come quelle della chat di prima), un testo messo nelle note con il suo segnaposto.
pub fn write_stored(action: WriteAction, text: &str) -> String {
    match action {
        WriteAction::Reply => text.to_string(),
        WriteAction::Insert => format!("[[INSERT]]\n{text}"),
        WriteAction::Replace => format!("[[REPLACE]]\n{text}"),
    }
}

/// Il contrario di `write_stored`: un messaggio senza segnaposto è una risposta in chat.
pub fn write_parse_stored(content: &str) -> (WriteAction, &str) {
    for (marker, action) in WRITE_MARKERS {
        if action == WriteAction::Reply {
            continue;
        }
        if let Some(rest) = content.strip_prefix(marker).and_then(|r| r.strip_prefix('\n')) {
            return (action, rest);
        }
    }
    (WriteAction::Reply, content)
}

/// Legge la risposta: il segnaposto della prima riga e il testo. Senza segnaposto, il testo si
/// aggiunge alle note: è quello che l'utente chiede quasi sempre.
pub fn parse_write(text: &str) -> (WriteAction, String) {
    let text = text.trim_start();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    // i modelli piccoli a volte mettono il segnaposto in grassetto, come titolo o seguito dal testo
    let found = WRITE_MARKERS.iter().find_map(|(m, a)| first.find(m).map(|at| (*a, &first[at + m.len()..])));
    let (action, body) = match found {
        Some((action, tail)) => {
            let tail = tail.trim_start_matches(['*', '#', ' ', ':']).trim_end();
            (action, if tail.is_empty() { rest.to_string() } else { format!("{tail}\n{rest}") })
        }
        None => (WriteAction::Insert, text.to_string()),
    };
    (action, strip_markdown_fence(&body))
}

/// Toglie un recinto ```markdown attorno a tutta la risposta. Un recinto di altro codice resta:
/// può essere proprio quello che l'utente ha chiesto.
fn strip_markdown_fence(s: &str) -> String {
    let t = s.trim();
    for open in ["```markdown\n", "```md\n", "```\n"] {
        if let Some(inner) = t.strip_prefix(open).and_then(|r| r.strip_suffix("```")) {
            if open != "```\n" || !inner.contains("```") {
                return inner.trim().to_string();
            }
        }
    }
    t.to_string()
}

pub fn enhance_system(language: &str) -> String {
    let lang = output_language(language);
    format!(
        "Sei un assistente che scrive note di meeting eccellenti.\n\
Ricevi: le note grezze scritte a mano dall'utente durante il meeting e la trascrizione automatica.\n\
Il tuo compito è produrre note arricchite in Markdown, {lang}.\n\n\
Regole:\n\
- Le note dell'utente sono lo scheletro: ogni punto che ha scritto deve comparire, espanso con i dettagli \
rilevanti della trascrizione. Ciò che l'utente ha annotato indica cosa per lui conta di più.\n\
- Aggiungi gli argomenti importanti della trascrizione che l'utente non ha annotato.\n\
- Bullet brevi e densi di informazione. Niente frasi di cortesia, niente riassunto introduttivo.\n\
- Riporta nomi, numeri, date e decisioni esattamente. Non inventare nulla che non sia nelle fonti.\n\
- La trascrizione è automatica e può contenere errori di riconoscimento: correggi i termini tecnici \
quando il contesto lo rende evidente.\n\
- \"Altri\" nella trascrizione indica gli altri partecipanti (audio di sistema), non una persona precisa.\n\
- Un blocco \"::: moment MM:SS\" nelle note segna un momento che l'utente ha ritenuto importante mentre \
ascoltava: dai risalto a ciò che si diceva in quel punto della trascrizione. Non riportare il blocco nelle note.\n\
- Un blocco \"::: quote MM:SS Nome\" nelle note è una frase della trascrizione che l'utente ha voluto citare: \
riportala testualmente, come citazione Markdown (\">\") con chi l'ha detta, nel punto delle note a cui appartiene.\n\
- Le azioni vanno come checklist Markdown: \"- [ ] Responsabile: azione (scadenza)\".\n\
- Non usare il trattino lungo.\n\
- Scrivi anche i titoli delle sezioni nella lingua delle note, traducendo quelli indicati dal template se serve.\n\
- Rispondi solo con le note, senza preamboli né blocchi di codice."
    )
}

pub fn enhance_user(meeting: &Meeting, template: Option<&Template>, segments: &[TranscriptSegment], me: &str, terms: &[String]) -> String {
    let date = chrono::DateTime::from_timestamp_millis(meeting.started_at.unwrap_or(meeting.created_at))
        .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default();
    let mut s = format!("# Meeting: {}\nData: {}\n", meeting.title, date);
    s.push_str(&people_lines(meeting, terms));
    if let Some(t) = template {
        s.push_str(&format!("\n## Template \"{}\"\n{}\n", t.name, t.instructions));
    }
    let notes = meeting.notes_md.trim();
    s.push_str("\n## Note dell'utente\n");
    s.push_str(if notes.is_empty() { "(nessuna nota scritta)" } else { notes });
    s.push_str("\n\n## Trascrizione\n");
    let tr = transcript_text(segments, me);
    s.push_str(if tr.is_empty() { "(nessuna trascrizione)" } else { &tr });
    s
}

pub fn chat_system_global(meetings: &[(Meeting, String)]) -> String {
    // il nome del pulsante è quello che l'utente vede, nella lingua dell'interfaccia
    let save = crate::i18n::tr("Salva come nota", "Save as note");
    let mut s = format!(
        "Sei l'assistente di Granello e rispondi a domande sull'insieme dei meeting dell'utente. \
Sotto trovi i meeting più pertinenti alla domanda (per ognuno: data, titolo, note e, se presente, un \
estratto della trascrizione). Cita sempre il meeting (titolo e data) da cui prendi un'informazione. \
Se la risposta non è nei meeting forniti, dillo chiaramente. Rispondi in Markdown, conciso, nella lingua \
della domanda. Non usare il trattino lungo.\n\
Tu non salvi né modifichi note: l'utente salva una tua risposta come nota nuova con il pulsante «{save}» \
sotto la risposta. Se ti chiede di salvare qualcosa come nota o di preparare una nota, rispondi soltanto \
con il testo della nota in Markdown: sul primo rigo un titolo `# …`, poi il contenuto, senza premesse, \
blocchi di codice o intestazioni YAML.\n",
    );
    for (m, transcript) in meetings {
        let date = chrono::DateTime::from_timestamp_millis(m.started_at.unwrap_or(m.created_at))
            .map(|d| d.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())
            .unwrap_or_default();
        s.push_str(&format!("\n\n=== {} ({}) ===\n", m.title, date));
        s.push_str(&people_lines(m, &[]));
        match m.enhanced_md.as_deref().filter(|e| !e.trim().is_empty()) {
            Some(e) => s.push_str(e),
            None => s.push_str(m.notes_md.trim()),
        }
        if !transcript.is_empty() {
            s.push_str("\n--- trascrizione (estratto) ---\n");
            s.push_str(transcript);
        }
    }
    s
}

pub type ThemeColors = std::collections::BTreeMap<String, String>;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct ThemeDraft {
    pub name: String,
    pub colors: ThemeColors,
}

pub fn valid_theme_colors(colors: &ThemeColors) -> bool {
    const KEYS: [&str; 12] = ["bg", "panel", "card", "line", "text", "muted", "accent", "accent-soft", "ai", "rec", "on-accent", "on-rec"];
    colors.len() == KEYS.len()
        && KEYS.iter().all(|key| {
            colors.get(*key).is_some_and(|c| c.len() == 7 && c.starts_with('#') && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
        })
}

pub fn parse_theme_draft(text: &str) -> Option<ThemeDraft> {
    let text = text.trim();
    let json = text.strip_prefix("```json").or_else(|| text.strip_prefix("```")).and_then(|s| s.strip_suffix("```")).unwrap_or(text);
    let mut draft: ThemeDraft = serde_json::from_str(json.trim()).ok()?;
    draft.name = draft.name.trim().chars().take(80).collect();
    (!draft.name.is_empty() && valid_theme_colors(&draft.colors)).then_some(draft)
}

/// Ciò che l'AI propone per un template descritto a parole. L'interfaccia decide quali campi
/// usare: nome e descrizione solo se l'utente non li ha ancora scritti.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDraft {
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub notes_md: String,
}

/// I segnaposto che separano i campi nella risposta del modello, nell'ordine di `TemplateDraft`.
const DRAFT_MARKERS: [&str; 4] = ["[[NAME]]", "[[DESCRIPTION]]", "[[INSTRUCTIONS]]", "[[NOTES]]"];

pub fn template_draft_system() -> String {
    format!(
        "Sei l'assistente di Granello, un'app per le note di riunione, e aiuti l'utente a configurare un template \
di meeting. Un template ha quattro parti:\n\
- Nome: da una a quattro parole.\n\
- Descrizione: una frase breve che dice per quali meeting serve.\n\
- Istruzioni per l'AI: come un altro modello dovrà strutturare le note AI di questi meeting, partendo dalle note \
dell'utente e dalla trascrizione. Elenca le sezioni come titoli Markdown (\"### Titolo\"), una per riga, dopo \
\"Usa queste sezioni:\", poi poche regole utili (cosa riportare, cosa saltare, il tono). Esempio:\n\
Usa queste sezioni:\n### Aggiornamenti\n### Blocchi\n### Prossimi passi\nSalta le sezioni vuote. Sii conciso.\n\
- Note di partenza: ciò che l'utente trova già scritto nelle sue note quando sceglie il template su un meeting \
vuoto, da completare durante il meeting. Markdown semplice: titoli \"##\" o \"###\", elenchi puntati, checklist \
\"- [ ] testo\" (sempre con un testo breve, come \"Chi: cosa, entro quando\": una voce vuota non diventa una \
casella), al massimo una tabella Markdown. Niente fatti, nomi o date inventati, niente blocchi \":::\", niente \
immagini, niente recinti di codice. Possono restare vuote se non servono.\n\n\
Se i campi attuali non sono vuoti, la richiesta è una modifica: conserva ciò che non chiede di cambiare.\n\
Scrivi tutti i testi nella lingua della richiesta dell'utente. Non usare il trattino lungo.\n\
Rispondi SOLO con le quattro parti, ognuna dopo il suo segnaposto su una riga da solo, in questo ordine e \
senza nient'altro:\n{}\n(nome)\n{}\n(descrizione)\n{}\n(istruzioni)\n{}\n(note di partenza)",
        DRAFT_MARKERS[0], DRAFT_MARKERS[1], DRAFT_MARKERS[2], DRAFT_MARKERS[3]
    )
}

pub fn template_draft_user(request: &str, current: &Template) -> String {
    let field = |s: &str| {
        if s.trim().is_empty() {
            "(vuoto)".to_string()
        } else {
            s.trim().to_string()
        }
    };
    format!(
        "## Template attuale\nNome: {}\nDescrizione: {}\n\n### Istruzioni per l'AI\n{}\n\n### Note di partenza\n{}\n\n\
## Richiesta\n{}",
        field(&current.name),
        field(&current.description),
        field(&current.instructions),
        field(&current.notes_md),
        request.trim()
    )
}

/// Toglie il recinto di codice (con qualunque linguaggio) in cui il modello ha chiuso la risposta.
pub fn strip_fence(s: &str) -> String {
    let t = s.trim();
    let inner = t.strip_prefix("```").and_then(|rest| rest.strip_suffix("```")).and_then(|rest| rest.split_once('\n'));
    match inner {
        Some((_language, body)) => body.trim().to_string(),
        None => t.to_string(),
    }
}

/// Legge la risposta divisa dai segnaposto. Un campo mancante resta vuoto.
pub fn parse_template_draft(text: &str) -> TemplateDraft {
    let mut parts: [Vec<&str>; 4] = Default::default();
    let mut at = None;
    let text = strip_fence(text);
    for line in text.lines() {
        // i modelli piccoli a volte mettono il segnaposto in grassetto o come titolo
        let key = line.trim().trim_matches(|c: char| matches!(c, '*' | '#' | '`' | ' '));
        if let Some(i) = DRAFT_MARKERS.iter().position(|m| m.eq_ignore_ascii_case(key)) {
            at = Some(i);
        } else if let Some(i) = at {
            parts[i].push(line);
        }
    }
    let block = |i: usize| {
        let s = strip_fence(&parts[i].join("\n"));
        if s == "(vuoto)" || s == "(empty)" {
            String::new()
        } else {
            s
        }
    };
    // nome e descrizione stanno su una riga, senza virgolette attorno
    let line = |i: usize, max: usize| -> String {
        block(i)
            .lines()
            .map(|l| l.trim().trim_matches(|c: char| matches!(c, '"' | '«' | '»' | '“' | '”' | '*' | '`' | ' ')))
            .find(|l| !l.is_empty())
            .unwrap_or_default()
            .chars()
            .take(max)
            .collect()
    };
    TemplateDraft { name: line(0, 60), description: line(1, 200), instructions: block(2), notes_md: block(3) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_carry_groups_but_never_their_members() {
        let db = crate::db::Db::open_in_memory().unwrap();
        let kind = crate::models::GroupKind::Audience;
        let company = db.save_group("", "Azienda", "", "", None, kind, &["Zoe Segreta".into()], &[]).unwrap();
        let team =
            db.save_group("", "Mobile", "", "", Some(&company.id), crate::models::GroupKind::Team, &["Ugo Nascosto".into()], &[]).unwrap();
        let m = db.create_meeting("Riunione", None, &["Anna Villa".into()], None).unwrap();
        db.set_meeting_groups(&m.id, &[company.id.clone(), team.id.clone()]).unwrap();
        let meeting = db.with_groups(db.get_meeting(&m.id).unwrap().unwrap()).unwrap();
        let text = moments_user(&meeting, &[], &["DocVault".into()]);
        assert!(text.contains("Azienda") && text.contains("Mobile") && text.contains("Anna Villa"));
        assert!(text.contains("Termini da scrivere esattamente così: DocVault"));
        assert!(!text.contains("Zoe") && !text.contains("Ugo"), "i membri non vanno ai modelli");
    }

    #[test]
    fn write_reads_marker_and_text() {
        assert_eq!(parse_write("[[REPLACE]]\n### Budget\n- **40k**"), (WriteAction::Replace, "### Budget\n- **40k**".into()));
        assert_eq!(parse_write("**[[INSERT]]**\n```markdown\n| a | b |\n```"), (WriteAction::Insert, "| a | b |".into()));
        assert_eq!(parse_write("[[REPLY]] Premi il bottone."), (WriteAction::Reply, "Premi il bottone.".into()));
        // senza segnaposto il testo si aggiunge
        assert_eq!(parse_write("- uno\n- due"), (WriteAction::Insert, "- uno\n- due".into()));
        // un blocco di codice chiesto dall'utente resta com'è
        assert_eq!(parse_write("[[INSERT]]\n```sql\nselect 1\n```"), (WriteAction::Insert, "```sql\nselect 1\n```".into()));
    }

    #[test]
    fn write_turns_are_stored_and_read_back() {
        for action in [WriteAction::Insert, WriteAction::Replace, WriteAction::Reply] {
            let stored = write_stored(action, "| a | b |\n| --- | --- |");
            assert_eq!(write_parse_stored(&stored), (action, "| a | b |\n| --- | --- |"));
        }
        // le risposte della chat di prima restano risposte
        assert_eq!(write_parse_stored("Costa circa CHF 780."), (WriteAction::Reply, "Costa circa CHF 780."));
    }

    #[test]
    fn write_sends_transcript_only_when_added() {
        let db = crate::db::Db::open_in_memory().unwrap();
        let m = db.create_meeting("Stime", None, &["Anna Villa".into()], None).unwrap();
        db.update_meeting(&m.id, None, None, Some("## Decisioni\n- prezzo 40"), None).unwrap();
        let m = db.get_meeting(&m.id).unwrap().unwrap();
        let without = write_system(&m, &[], None);
        assert!(without.contains("Anna Villa") && !without.contains("## Trascrizione"));
        assert!(!without.contains("prezzo 40"), "senza trascrizione niente note AI");
        let with = write_system(&m, &[], Some("[00:00] Altri: il prezzo è 40."));
        assert!(with.contains("## Trascrizione della riunione\n[00:00] Altri: il prezzo è 40."));
        assert!(with.contains("prezzo 40"));
        let user = write_user("", Some("testo"), " sistemalo ");
        assert_eq!(user, "## Note attuali\n(vuote)\n\n## Selezione (il bersaglio)\ntesto\n\n## Richiesta\nsistemalo");
    }

    #[test]
    fn transcript_groups_by_speaker() {
        let seg = |src: &str, t: i64, txt: &str| TranscriptSegment {
            id: 0,
            meeting_id: "m".into(),
            source: src.into(),
            start_ms: t,
            end_ms: t + 1000,
            text: txt.into(),
            review: false,
        };
        let out = transcript_text(&[seg("me", 0, "Ciao."), seg("me", 1000, "Iniziamo?"), seg("them", 65000, "Sì.")], "David");
        assert_eq!(out, "[00:00] David: Ciao. Iniziamo?\n[01:05] Altri: Sì.");
    }

    #[test]
    fn moment_excerpt_looks_mostly_backwards() {
        let seg = |t: i64, txt: &str| TranscriptSegment {
            id: 0,
            meeting_id: "m".into(),
            source: "them".into(),
            start_ms: t,
            end_ms: t + 5000,
            text: txt.into(),
            review: false,
        };
        let segments = [seg(0, "Presto."), seg(60_000, "Il prezzo è 40."), seg(130_000, "Subito dopo."), seg(200_000, "Tardi.")];
        let out = moment_excerpt(&segments, 120_000, "David");
        assert_eq!(out, "[01:00] Altri: Il prezzo è 40. Subito dopo.");
        assert_eq!(moment_excerpt(&segments, 600_000, "David"), "");
    }

    #[test]
    fn parses_one_line_per_moment() {
        let out = parse_moments("1: Il prezzo sale a 40: da gennaio.\n**2**: -\n[3] : Rilascio giovedì.\n9: fuori\nchiacchiere", 3);
        assert_eq!(out, vec![Some("Il prezzo sale a 40: da gennaio.".to_string()), None, Some("Rilascio giovedì.".to_string())]);
    }

    #[test]
    fn theme_proposal_requires_a_complete_hex_palette() {
        let colors: ThemeColors =
            ["bg", "panel", "card", "line", "text", "muted", "accent", "accent-soft", "ai", "rec", "on-accent", "on-rec"]
                .into_iter()
                .map(|key| (key.into(), "#19AEc1".into()))
                .collect();
        let mut proposal = serde_json::json!({"name": " Mare ", "colors": colors});
        assert_eq!(parse_theme_draft(&format!("```json\n{proposal}\n```")).unwrap().name, "Mare");
        proposal["colors"]["bg"] = "red".into();
        assert!(parse_theme_draft(&proposal.to_string()).is_none());
        proposal["colors"].as_object_mut().unwrap().remove("bg");
        assert!(parse_theme_draft(&proposal.to_string()).is_none());
    }

    #[test]
    fn parses_template_draft() {
        let text = "```markdown\n**[[NAME]]**\n\"Retro di sprint\"\n[[DESCRIPTION]]\nPer la retrospettiva a fine sprint.\n\
[[INSTRUCTIONS]]\nUsa queste sezioni:\n### Cosa è andato bene\n### Azioni\n\n## [[NOTES]]\n```md\n## Cosa è andato bene\n- \n\
## Azioni\n- [ ] \n```\n```";
        let draft = parse_template_draft(text);
        assert_eq!(draft.name, "Retro di sprint");
        assert_eq!(draft.description, "Per la retrospettiva a fine sprint.");
        assert_eq!(draft.instructions, "Usa queste sezioni:\n### Cosa è andato bene\n### Azioni");
        assert_eq!(draft.notes_md, "## Cosa è andato bene\n- \n## Azioni\n- [ ]");
        // segnaposto mancanti o campi lasciati vuoti
        let draft = parse_template_draft("[[INSTRUCTIONS]]\nSii breve.\n[[NOTES]]\n(vuoto)");
        assert_eq!(draft, TemplateDraft { instructions: "Sii breve.".into(), ..Default::default() });
        assert_eq!(parse_template_draft("Non so aiutarti."), TemplateDraft::default());
    }

    #[test]
    fn template_draft_prompt_carries_the_current_template() {
        let tpl = Template {
            id: String::new(),
            name: "Retro".into(),
            description: String::new(),
            instructions: "### Bene".into(),
            builtin: false,
            notes_md: String::new(),
        };
        let user = template_draft_user("  aggiungi le azioni ", &tpl);
        assert!(user.contains("Nome: Retro\nDescrizione: (vuoto)"));
        assert!(user.contains("### Istruzioni per l'AI\n### Bene"));
        assert!(user.ends_with("## Richiesta\naggiungi le azioni"));
        assert!(DRAFT_MARKERS.iter().all(|m| template_draft_system().contains(m)));
    }
}
