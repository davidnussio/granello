---
title: Collegare un assistente AI (MCP)
description: Lascia leggere le note di Granello a Claude, Cursor o a un altro assistente che parla MCP. In sola lettura, spento di default, e le note blindate non gli arrivano mai.
---

Granello può lasciar leggere le tue note a un assistente AI che usi già (Claude Code, Claude Desktop, Cursor e altri che parlano [MCP](https://modelcontextprotocol.io)), così da lì puoi chiedergli «cosa abbiamo deciso con Nord il mese scorso?» o «elenca le mie azioni aperte». L'assistente avvia un piccolo programma, `granello mcp`, che legge le note sul tuo Mac e risponde alle sue richieste.

- **Spento di default.** Finché non lo accendi, il programma non risponde niente.
- **In sola lettura.** Non può creare, modificare o eliminare una nota, e non registra mai.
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
| `list_vaults` | I tuoi vault, con quante note si possono leggere |
| `list_notes` | Le note, dalla più recente, filtrate per vault, progetto, tag, persona o date |
| `search_notes` | Ricerca nel testo di titoli, note, note AI, trascrizioni, tag e partecipanti |
| `get_note` | Una nota in Markdown, con le note AI |
| `get_transcript` | La trascrizione di una nota, con chi parla e il minuto, intera o tra due minuti |
| `list_items` | Decisioni, azioni (aperte o fatte) e citazioni di tutte le note |

## Se non funziona

- **«L'accesso per gli assistenti AI è spento»**: attiva l'opzione in Impostazioni → Dati e privacy.
- **«I dati sono di una versione precedente di Granello»**: apri Granello una volta dopo averlo aggiornato, poi richiedi.
- **L'assistente non trova `granello`**: usa come comando il percorso completo mostrato nella scheda.
- **Manca un vault**: la risposta di `list_vaults` dice perché.
- **«Il sistema non lascia leggere la sua cartella all'app…»**: il vault è in una cartella che macOS protegge (Documenti, Scrivania, iCloud Drive, un disco esterno). macOS lo decide per l'app da cui usi l'assistente, non per Granello: consenti quell'app in Impostazioni di Sistema → Privacy e sicurezza → File e cartelle. Il vault principale non ne ha mai bisogno.
