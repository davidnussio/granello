---
title: Scrivere le note
description: L'editor delle note, i suoi blocchi, trova e sostituisci, le citazioni dalla trascrizione e l'AI nell'editor.
---

Le note si scrivono in un editor Markdown e si salvano mentre scrivi. Digita `/` per il [menu dei comandi](/it/reference/slash-commands/); seleziona del testo per la barra di formattazione.

![Note con indice, citazione dalla trascrizione, momento segnato, pro e contro e una tabella](../../../../assets/shots/it/notes.webp)

## Blocchi

Tutto viene salvato come Markdown leggibile, così le tue note restano tue anche fuori da Granello.

| Blocco | Come si inserisce | In Markdown |
| --- | --- | --- |
| Tabella | `\|` + spazio | una tabella Markdown |
| Riquadro | `!` + spazio | `> [!NOTE]`, `> [!WARNING]`, `> [!DECISION]` |
| Sezione richiudibile | menu `/` | `::: details Titolo` … `:::` |
| Colonne | menu `/` | `:::: columns` con un `::: column` ciascuna |
| Immagine, allegato | incolla, trascina o menu `/` | `![alt](attachments/…)` |
| Anteprima di un link | menu `/` | `[Titolo](https://… "preview")` |
| Formula | `$x^2$`, `$$` + spazio | `$…$`, `$$` … `$$` |
| Indice | menu `/` | `[[toc]]` |
| Evidenziatore | ⌘⇧H | `==testo==` |
| Persona | `@` | `@[Nome]` |
| Data | menu `/` | `[[2026-11-26]]` |
| Link a una nota | `[[` o menu `/` | `[[Titolo]]`, `[[Titolo\|testo]]` |
| Sondaggio | menu `/` | `::: poll Domanda` |
| Kanban | menu `/` | `::: kanban` |
| Linea del tempo | menu `/` | `::: timeline` |
| Pro e contro | menu `/` | `::: pros-cons` |
| Matrice di decisione | menu `/` | `::: matrix` attorno a una tabella |
| Valutazione a stelle | menu `/` | `[[rating:4]]` |
| Timer | menu `/` | `[[timer:05:00]]` |
| Barra di avanzamento | menu `/` | `[[progress]]` |
| Grafico | menu `/` | `[[chart:bar]]`, `[[chart:line]]` |
| Diagramma | menu `/` | un blocco di codice `mermaid` |
| Lavagna | menu `/` | un blocco di codice `sketch` |
| Contenuto incorporato | menu `/` | `[Titolo](https://… "embed")` |
| Blocco AI dal vivo | menu `/` | `::: ai Richiesta` … `:::` |
| Citazione dalla trascrizione | seleziona il testo nella trascrizione | `::: quote 12:34 Nome` … `:::` |
| Momento segnato | ⇧⌘M mentre registri | `::: moment 12:34` … `:::` |

## Citazioni dalla trascrizione

Seleziona una frase nel pannello Trascrizione e premi **❝ Cita**. Nella nota compare una citazione con chi l'ha detta e il minuto; ↗ sulla citazione riapre la trascrizione in quel punto. Mentre registri, **❝ Cita** in fondo al pannello (o nella barra sotto la nota, a pannello chiuso) cita l'ultima frase trascritta senza selezionare niente. Dal menu `/` la citazione è vuota, al minuto attuale della registrazione.

## Schermate

Il pulsante della schermata nella barra sotto la nota (accanto all'assistente) cattura subito tutto lo schermo e lo aggiunge in fondo alla nota che stai guardando, le tue note o le note AI, senza spostare il cursore. La finestra di Granello resta fuori dall'immagine. Con ⌥ clic scegli invece l'area prima dello scatto: trascini, oppure premi Spazio per scegliere una finestra; Esc annulla. Il comando `/` **Schermata** mette lo schermo intero al cursore. Mentre registri, la precede un [momento segnato](/it/guides/recording/#mentre-registri) a quel minuto, così ↗ apre la trascrizione in quel punto e l'AI può scriverci cosa si stava dicendo. L'immagine viene copiata negli allegati della nota, come una incollata. Solo su macOS.

Con più schermi ne cattura uno: quello della finestra che usavi prima di Granello, oppure, se Granello occupa gran parte del suo schermo, un altro, dove di solito c'è la call. Per decidere tu, fai clic destro sul pulsante e scegli lo schermo: vale anche per il comando `/` e resta finché non lo cambi. Se quello schermo non è collegato, Granello torna a scegliere da solo.

La prima volta macOS chiede il permesso: consenti Granello in Impostazioni di Sistema → Privacy e sicurezza → Registrazione schermo e audio di sistema, poi riaprilo.

### Ritagliare e disegnare su un'immagine

Passa sopra un'immagine della nota e premi **Modifica** (o fai doppio clic); subito dopo una schermata c'è anche **Ritaglia o disegna** nell'avviso. Trascini per ritagliare, evidenziare, disegnare a penna, mettere una freccia o coprire nomi e numeri con un riquadro nero. ⌘Z toglie l'ultimo segno, ⌘Invio salva.

Salvando, l'immagine nuova prende il posto dell'originale, che viene eliminato anche dalla cartella di sincronizzazione: ciò che hai tagliato o coperto non si recupera. L'originale resta se lo usa anche un'altra nota, e un altro Mac che lo aveva già ricevuto tiene la sua copia. Le GIF non si modificano.

## Trova e sostituisci

⌘F apre trova e sostituisci dentro una nota. Le corrispondenze sono evidenziate, Invio e Maiusc Invio passano dall'una all'altra, e **Tutti** le sostituisce tutte con un solo Annulla. Cerca nel testo della nota; i blocchi fatti di dati (sondaggi, kanban, citazioni) restano fuori.

![Trova e sostituisci, con le corrispondenze evidenziate](../../../../assets/shots/it/find.webp)

## Copiare, stampare, eliminare

Le tre icone in alto a destra di una nota la copiano, la stampano (o la salvano in PDF) e la eliminano.

La copia funziona allo stesso modo qui e sotto ogni risposta dell'AI. Un clic mette negli appunti due versioni, e il programma in cui incolli prende quella che gli serve:

- **Teams, Word e la posta** ricevono il testo formattato, con titoli, elenchi, grassetti e tabelle. I blocchi di Granello diventano elenchi e tabelle normali, le caselle diventano ☐ e ☑. Immagini, lavagne e grafici non si copiano: al posto di immagini e lavagne resta un'etichetta, formule e diagrammi si incollano come testo sorgente.
- **I campi di solo testo**, come il terminale o un editor di codice, ricevono il Markdown così come Granello lo salva.

Per copiare solo il Markdown, per esempio quando una chat AI o GitHub prende la versione formattata, tieni premuto **⌥** mentre fai clic.

## Assistente AI

Sotto **Le mie note** c'è un solo campo AI per la nota: scrive con te e risponde alle domande sul meeting. **✦** nell'angolo in basso a destra lo apre e lo chiude (anche ⌘J); Granello ricorda la scelta per tutte le note. Usa il modello che hai scelto per la chat in **Impostazioni → Modelli AI**.

Il pulsante ✦ si illumina leggermente quando avvicini il puntatore. Al clic, una breve scia di puntini accompagna l’apertura o la chiusura. Con «Riduci movimento» attivo, i puntini restano disattivati.

- **Incolla testo disordinato**, per esempio appunti presi di fretta o un pezzo di email, e premi Invio: torna in ordine, con la grammatica corretta, titoli, elenchi puntati, grassetto per decisioni e date e una checklist per le azioni. Non si perde niente.
- **Chiedi una struttura**: "una tabella di 6 righe e 4 colonne con i titoli Chi, Cosa, Quando, Note", "una checklist per il lancio".
- **Seleziona del testo nella nota** prima di chiedere, e la richiesta lavora sulla selezione: "sistemalo", "fanne una tabella", "traducilo in inglese". Senza selezione, "sistema le mie note" riscrive tutta la nota.
- **Parla invece di scrivere**: il microfono accanto all'invio ascolta finché non lo premi di nuovo, poi mette nel campo quello che hai detto, pronto da inviare o correggere. Per dettare direttamente nella nota c'è [Detta nella nota](/it/reference/slash-commands/#detta-nella-nota) (⇧⌘D).
- **Fai una domanda**, per esempio "cosa non è stato deciso?" o "scrivi una email di follow-up": la risposta resta nella conversazione, e **↓ Inserisci nella nota** o **Copia** la portano dove ti serve.

Il testo scritto per la nota entra direttamente, dopo la riga con il cursore (in fondo, se non hai ancora cliccato nella nota), e si illumina per un attimo. **↶ Annulla** sotto un risultato lo toglie (anche ⌘Z nella nota).

**Trascrizione della riunione ✓** accanto al campo vuol dire che l'AI legge anche la trascrizione e le note AI. È attiva quando la nota ha una trascrizione; spegnila quando sistemi solo del testo, così parte meno e costa meno.

Quando il testo è nella nota, la conversazione si riduce a una riga con il risultato, e il campo resta di una riga finché non lo usi. **Conversazione ▴** la riapre, **Riduci ▾** la chiude, Esc chiude il campo. Le frecce accanto portano la conversazione a tutta pagina, sopra la nota, per le risposte lunghe; Esc o le frecce riportano la nota. La conversazione si salva con la nota e si sincronizza come il resto; **Pulisci** la svuota.

## L'AI nell'editor

- Un **blocco AI dal vivo** contiene una richiesta, per esempio "riassumi le obiezioni del cliente", e la sua risposta. La risposta viene ricalcolata mentre registri e un'ultima volta a fine trascrizione.
- **✦** su un sondaggio, un kanban, una linea del tempo, pro e contro, una matrice di decisione o un diagramma crea o modifica il blocco da una richiesta.
- **✦** sul testo selezionato lo riscrive: accorcia, traduci, espandi.
- **✦** accanto al titolo propone un titolo da note e trascrizione.

Ognuna di queste funzioni invia le note e la trascrizione al provider AI che hai configurato (l'assistente AI invia la trascrizione solo con **Trascrizione della riunione** attiva). Vedi [livelli di privacy](/it/privacy/levels/) per le note in cui questo non deve succedere.
