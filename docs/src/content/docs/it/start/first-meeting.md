---
title: La prima nota
description: Scegli un modello di trascrizione e un provider AI, registra una conversazione e ottieni le note AI.
---

Dopo il primo avvio la Home mostra cosa manca. Le cose da impostare sono tre, tutte nelle **Impostazioni**.

## Impostare

1. **Trascrizione locale**: scarica un modello whisper. `large-v3-turbo-q5_0` (547 MB) è quello consigliato su Apple Silicon; `base` basta per una prova veloce.
2. **Modelli AI**: incolla l'API key del tuo provider, aggiungi un provider locale oppure, se hai un invito, collega Granello Cloud. La chiave va nel Portachiavi di macOS. Vedi [modelli locali](/it/privacy/local-models/) per tenere tutto sul Mac.
3. **Calendario** (facoltativo): aggiungi un calendario incollando il suo indirizzo iCal segreto. I prossimi eventi compaiono in [Home](#la-home), con un clic per aprire le loro note. Ogni calendario si configura una volta sola; con più [vault](/it/reference/data/#vault), ognuno mostra i calendari che scegli per lui.

Per dare prima un'occhiata, **Carica i dati di esempio** in Home riempie l'app con 51 note inventate. Si tolgono con un clic e non toccano mai le tue note. Se la scheda non ti serve, chiudila con la ×: i dati di esempio restano in Impostazioni → Dati e privacy.

## La Home

La scheda in alto mostra una cosa sola, quella che serve adesso:

- **Prima di una riunione e mentre è in corso**: l'evento, la nota da rileggere e le sue azioni aperte, da spuntare lì. Accanto alla nota leggi perché è stata scelta: è l'ultima della stessa serie, ha lo stesso titolo, oppure è recente e parla della stessa cosa. Se il collegamento è sbagliato, **Non c'entra** lo toglie.
- **Appena finita una riunione**: **Genera note AI**, se non ci sono ancora.
- **Il resto del tempo**: l'ultima nota modificata, per riprendere da dove eri rimasto.

Sotto c'è l'**agenda**. Un evento ricorrente in cui di solito non prendi note diventa una riga piccola, così gli altri si vedono meglio.

A destra, o sotto l'agenda se la finestra è stretta, ci sono le **azioni aperte** degli ultimi 30 giorni, da spuntare lì:

- **Per te**: quelle che cominciano con il tuo nome, per esempio `@[Elena Rossi]: mandare il contratto`. Serve il tuo nome in **Impostazioni**, alla voce **Il tuo nome**.
- Poi quelle delle ultime tre note che ne hanno. Un clic sul titolo apre la nota.

Tutto si calcola sul Mac, dal calendario e dal testo delle note.

![La Home: la scheda di una riunione che sta per cominciare, con le azioni aperte della nota collegata, sotto l'agenda e a destra le azioni aperte delle ultime note](../../../../assets/shots/it/home.webp)

## Registrare

1. Premi **Nuova nota** (⌘N), oppure **Prendi note** su un evento del calendario.
2. Scegli il livello di **Privacy** della nota nell'intestazione, se non deve essere quello standard. Vedi [livelli di privacy](/it/privacy/levels/).
3. Premi **Registra**. La prima volta macOS chiede il permesso di usare il microfono.
4. Scrivi le poche cose che contano per te. Premi **⚑ Segna** (⇧⌘M) quando si dice qualcosa di importante: la nota tiene il minuto.
5. Premi **Stop**.

![Una registrazione in corso: sopra la barra la riga di chi sta parlando (Io, Marco Bianchi, Elena Rossi, con le scorciatoie da ⌘0 a ⌘2), poi il livello dell'audio, il tempo e il pulsante Segna](../../../../assets/shots/it/recording.webp)

## Ottenere le note

Il pannello **Trascrizione** a destra mostra quello che è stato detto, con chi parla e il minuto. Poi premi **Genera note AI**: il modello unisce i tuoi appunti e la trascrizione in note complete, seguendo il template della nota. Le note AI restano modificabili, e le tue note restano nella loro scheda.

![Le note AI accanto alla trascrizione](../../../../assets/shots/it/transcript.webp)

Poi: [come funziona la privacy](/it/privacy/overview/).
