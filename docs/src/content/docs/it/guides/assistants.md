---
title: Collegare un assistente AI (MCP)
description: Lascia leggere le note di Granello a Claude, Cursor o a un altro assistente che parla MCP, e se vuoi anche scriverne. Spento di default, e le note blindate non gli arrivano mai.
---

Granello può lasciar leggere le tue note a un assistente AI che usi già (Claude Code, Claude Desktop, Cursor e altri che parlano [MCP](https://modelcontextprotocol.io)), così da lì puoi chiedergli «cosa abbiamo deciso con Nord il mese scorso?» o «elenca le azioni aperte del progetto Nord di questa settimana». Se lo permetti, può anche scrivere: creare una nota, aggiungere un punto alla daily, spuntare un'azione. L'assistente avvia un piccolo programma, `granello mcp`, che legge le note sul tuo Mac e risponde alle sue richieste.

- **Spento di default.** Finché non lo accendi, il programma non risponde niente.
- **Di base in sola lettura.** Scrive solo se accendi anche la scrittura, e anche allora non elimina niente e non registra mai. Vedi [lasciarlo scrivere](#lasciarlo-scrivere).
- **Senza rete propria.** Legge i file sul tuo Mac. Funziona con Granello aperto o chiuso.
- **Le note blindate restano fuori.** Vedi [cosa può leggere](#cosa-può-leggere).

## Accenderlo

1. Apri **Impostazioni → Dati e privacy**.
2. In **Assistenti AI (MCP)**, attiva **Lascia leggere le note agli assistenti AI**.
3. Copia quello che la scheda mostra per il tuo assistente.

Per Claude Code, esegui il comando in un terminale:

```bash
claude mcp add granello -- /Applications/Granello.app/Contents/MacOS/granello mcp
```

Per Claude Desktop, Cursor e altri assistenti, aggiungi questo al loro file di configurazione MCP e riavviali:

```json
{
  "mcpServers": {
    "granello": { "command": "/Applications/Granello.app/Contents/MacOS/granello", "args": ["mcp"] }
  }
}
```

La scheda mostra il percorso della tua installazione: copialo da lì.

Spegnere l'opzione ferma subito le risposte, senza toccare la configurazione dell'assistente.

## Cosa può leggere

Le tue note, le note AI, le trascrizioni, e le decisioni, le azioni e le citazioni scritte nelle note, con data, progetto, partecipanti, tag e nomi dei gruppi di ogni nota.

Non riceve mai:

- le note con [privacy blindata](/it/privacy/levels/), e le note di un vault con privacy minima blindata;
- le note con [parti ancora da verificare](/it/privacy/redaction/), finché non le hai guardate;
- il testo che hai oscurato, che è cancellato per sempre;
- audio, registrazioni, allegati, impostazioni, API key e indirizzi dei calendari.

Per l'assistente una nota protetta è come una nota che non esiste. Le risposte dicono solo quante note di un vault restano sul tuo Mac, mai quali, e una ricerca dà la stessa risposta che una nota protetta contenga quelle parole oppure no.

Le note con privacy **audio locale** si possono leggere: quel livello tiene l'audio sul tuo Mac e lascia andare il testo a un modello AI.

:::caution
Quello che l'assistente legge va al modello AI che usa lui, che non è quello che hai scelto in Granello. Granello non può sapere se quel modello è online o locale, quindi tratta ogni assistente come online.
:::

## Lasciarlo scrivere

Sotto **Lascia leggere le note agli assistenti AI** c'è un secondo interruttore, spento di default: **Lascia anche creare note e aggiornare le azioni**. Acceso, l'assistente può:

- **creare una nota** scritta (senza registrazione), con titolo, testo, progetto, partecipanti e tag. Va nel vault principale, o in quello che nomina, e prende la sua privacy minima;
- **aggiungere testo a una nota** senza riscriverla: in fondo, oppure in fondo a una sezione («aggiungi a *Prossimi passi*»), creata se non c'è. Va bene per le daily;
- **aggiornare un'azione**: spuntarla, riaprirla, assegnarla a un'altra persona o a un gruppo, o riscriverla, nel punto della nota dove si trova.

Ogni nota che crea ha il tag `ai/` seguito dal nome dell'assistente (per esempio `ai/claude-code`): così distingui i suoi appunti dai tuoi, e il tag `ai` li trova tutti.

L'assistente scrive nel Markdown di Granello: lo strumento `get_slash_command` gli spiega i blocchi del menu `/` (azioni assegnate, decisioni, riquadri, tabelle, grafici, sondaggi, kanban, timeline, citazioni…), così una nota scritta da lui ha gli stessi blocchi di una scritta da te.

Non può mai:

- eliminare una nota, un'azione o qualunque altra cosa;
- toccare trascrizioni, registrazioni, allegati, privacy o impostazioni;
- scrivere in una nota che non può leggere: blindata, con parti da verificare, o in un vault blindato;
- cambiare decisioni e citazioni: quelle restano come sono scritte.

Quello che scrive passa dalle stesse funzioni dell'app: la nota si trova con la ricerca, compare nella Libreria e, se il vault si sincronizza, va sugli altri computer. Se la nota è aperta in Granello mentre l'assistente ci scrive, si aggiorna da sola entro un paio di secondi.

Spegnere l'interruttore ferma subito la scrittura; la lettura resta come prima.

## Vault

Senza altre indicazioni l'assistente legge **tutti i vault**, e ogni nota dice da quale vault viene. Per usarne uno solo:

- chiediglielo nella domanda («solo nel vault Lavoro»), oppure
- aggiungi `--vault` e il nome del vault dopo `mcp`: quel collegamento legge solo quel vault, qualunque cosa chieda l'assistente:

```bash
claude mcp add granello-lavoro -- /Applications/Granello.app/Contents/MacOS/granello mcp --vault Lavoro
```

Un vault che non si può leggere viene nominato nella risposta con il motivo: il suo disco non è collegato, è aperto su un altro computer, oppure è blindato.

## Cosa può fare l'assistente

| Strumento | Cosa fa |
| --- | --- |
| `list_vaults` | I tuoi vault, con quante note si possono leggere, qual è il principale e se la scrittura è accesa |
| `list_notes` | Le note, dalla più recente o dall'ultima modificata, filtrate per vault, progetto, tag, persona, date o modifiche da un certo momento, a pagine |
| `search_notes` | Ricerca nel testo di titoli, note, note AI, trascrizioni, tag e partecipanti, a pagine |
| `get_note` | Una nota in Markdown, con le note AI, l'ultima modifica e se è stata registrata |
| `get_transcript` | La trascrizione di una nota, con chi parla e il minuto, intera o tra due minuti |
| `list_items` | Decisioni, azioni (aperte o fatte) e citazioni, ognuna con un id stabile e la provenienza (tue note o note AI), filtrate per progetto, date, nota, persona assegnata, a pagine |
| `list_projects`, `list_tags`, `list_people` | Progetti, tag, persone e gruppi, con i nomi esatti da usare nei filtri e nelle menzioni |
| `get_slash_command` | Come si scrive ogni blocco dell'editor in Markdown |
| `create_note` | Crea una nota (solo con la scrittura accesa) |
| `append_to_note` | Aggiunge testo a una nota, in fondo o in una sezione (solo con la scrittura accesa) |
| `update_item` | Spunta, riassegna o riscrive un'azione (solo con la scrittura accesa) |

L'id di un elemento resta lo stesso finché non ne cambia il testo: spuntare un'azione o scrivere altro nella nota non lo cambia.

## Se non funziona

- **«L'accesso per gli assistenti AI è spento»**: attiva l'opzione in Impostazioni → Dati e privacy.
- **«La scrittura per gli assistenti AI è spenta»**: attiva anche **Lascia anche creare note e aggiornare le azioni**, nello stesso posto.
- **«Elemento non trovato»**: il testo dell'azione è cambiato, e con lui il suo id. L'assistente lo ritrova con `list_items`.
- **«I dati sono di una versione precedente di Granello»**: apri Granello una volta dopo averlo aggiornato, poi richiedi.
- **L'assistente non trova `granello`**: usa come comando il percorso completo mostrato nella scheda.
- **Manca un vault**: la risposta di `list_vaults` dice perché.
- **«Il sistema non lascia leggere la sua cartella all'app…»**: il vault è in una cartella che macOS protegge (Documenti, Scrivania, iCloud Drive, un disco esterno). macOS lo decide per l'app da cui usi l'assistente, non per Granello: consenti quell'app in Impostazioni di Sistema → Privacy e sicurezza → File e cartelle. Il vault principale non ne ha mai bisogno.
