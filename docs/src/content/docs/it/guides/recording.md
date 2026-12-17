---
title: Registrare e trascrivere
description: Microfono e audio della call, caricare un file, chi sta parlando, il vocabolario, i momenti segnati.
---

## Due sorgenti

Granello registra due cose separate:

- il tuo **microfono**, che nella trascrizione compare come "Tu";
- l'**audio della call**, che compare come "Altri".

Per l'audio della call scegli **Audio di sistema** come "Audio degli altri partecipanti", nelle Impostazioni o accanto al pulsante Registra. Granello registra allora quello che il computer riproduce, senza installare niente. Serve macOS 14.6 o successivo, e la prima volta macOS chiede il permesso (*Impostazioni di Sistema → Privacy e sicurezza → Registrazione schermo e audio di sistema*).

Usa le cuffie. Senza, il microfono prende anche gli altri e nella trascrizione le loro parole compaiono due volte.

Sui sistemi più vecchi, vedi [problemi comuni](/it/reference/troubleshooting/) per il dispositivo di loopback.

## Partire all'inizio della riunione

Per non dimenticare di premere Registra: apri la nota di una riunione che deve ancora cominciare, con **Prendi note** nella home o da **In arrivo** nella barra laterale. In cima alla nota un avviso propone di avviare la registrazione all'ora d'inizio.

- **Registra alle 15:00** la programma: l'avviso diventa rosso e conta i minuti, il pulsante sotto la nota dice *Registra alle 15:00* e nella barra laterale la riunione ha un anello rosso. Puoi continuare a scrivere, o passare ad altre note.
- **Adesso** registra subito; × chiude l'avviso per quella nota.
- All'ora d'inizio la registrazione parte da sola e macOS mostra una notifica. Se sei nella home si apre la nota; se stai scrivendo in un'altra nota resti lì.
- **Annulla**, nella nota o nella home, toglie la programmazione e lascia la nota. Premere Registra a mano fa lo stesso.

Il Mac deve essere acceso e Granello aperto. Se l'ora d'inizio è passata da più di 5 minuti (Mac in stop, Granello chiuso), la registrazione non parte e una notifica lo dice. Granello non ferma mai una registrazione già in corso: se stai registrando un'altra nota, te lo chiede. La programmazione resta su questo Mac, anche con il [sync tra i tuoi Mac](/it/reference/data/#sync-tra-i-tuoi-mac) attivo, e la riunione deve essere ancora nel calendario.

## Mentre registri

- La barra sotto la nota mostra i livelli dell'audio e il tempo.
- Il pannello **Trascrizione** a destra è aperto fin dall'inizio, e il testo ci sta accanto anche sullo schermo di un portatile. Il titolo dice quanti pezzi ha la trascrizione; l'icona della barra laterale nell'angolo in alto a destra lo chiude e lo riapre.
- **⚑ Segna** (⇧⌘M), in fondo al pannello, aggiunge alla nota un segno con il minuto, senza spostare il cursore. A fine trascrizione l'AI scrive in ogni segno cosa si stava dicendo in quel minuto.
- **❝ Cita**, accanto, mette nella nota l'ultima frase trascritta, con chi l'ha detta e il minuto in cui è cominciata.
- A pannello chiuso **⚑ Segna** e **❝ Cita** passano nella barra sotto la nota.
- Il pulsante della [schermata](/it/guides/notes/#schermate) nella barra sotto la nota cattura una slide o uno schermo condiviso e lo aggiunge con un segno a quel minuto.
- La riga sopra la barra dice **chi sta parlando**. Clic su un nome, oppure ⌘1…⌘6 per i nomi della riga e ⌘0 per tornare a te o ad «Altri»: la trascrizione attribuisce a quella persona il parlato da quando ha cominciato (l'ultima pausa prima del clic), parola per parola, quindi va bene anche un clic in ritardo di un secondo o due. Tutti gli altri sono nel menu in fondo alla riga. Il testo compare quando un pezzo di audio si chiude su una pausa, qualche secondo dopo.
- I nomi vanno alla **chiamata** quando dalla chiamata è già arrivato del parlato, e il microfono resta tuo; in una sala riunioni, senza nessuno in chiamata, vanno al **microfono**, per più persone allo stesso Mac. Il primo chip della riga passa dall'uno all'altro, per una sala con qualcuno anche in chiamata.

Puoi fermare e riprendere sulla stessa nota: la trascrizione continua.

## Come funziona la trascrizione

L'audio viene tagliato sulle pause, in pezzi da 6 a 20 secondi, e ogni pezzo viene trascritto sul Mac da whisper.cpp. Il titolo, i partecipanti della nota e le parole del [vocabolario](#vocabolario) vengono dati al modello come aiuto per nomi e termini. Le frasi che i modelli vocali inventano sul silenzio vengono filtrate.

## Vocabolario

In **Impostazioni → Trascrizione → Vocabolario** elenca nomi di prodotti, sigle e termini, uno per riga (*NordLine*, *OKR*). La trascrizione li scrive così anche quando li sente spezzati o con le maiuscole sbagliate: *nord line*, *Nordline* e *nord-line* diventano tutti *NordLine*. Le note AI e la chat ricevono l'elenco insieme ai partecipanti, e così l'affinamento online.

Una parola sentita male in una trascrizione: selezionala e usa **Correggi…**. Scrivi come va scritta e premi Invio: viene corretta in tutta la trascrizione della nota e, con **Nel vocabolario** spuntato, le prossime trascrizioni la scrivono già giusta. In una nota blindata **Nel vocabolario** parte non spuntato: il vocabolario vale per tutte le note e va anche ai modelli online, quindi una parola da lì ci entra solo se lo scegli.

## Caricare un file

**Carica audio** trascrive un file esistente invece di registrare dal vivo: MP3, M4A/AAC, WAV, FLAC, OGG Vorbis, AIFF, CAF, oppure la traccia audio di un video MP4 o MOV. Il file viene letto dov'è e non viene mai copiato. Opus non è supportato.

## Chi ha detto cosa

Clic sul nome sopra un pezzo della trascrizione (*Tu*, *Altri* o una persona) per attribuire tutto il pezzo a un partecipante, a te o a un nome nuovo. Per attribuirne solo una parte, selezionala e usa **Chi parla…**.

## Registrazioni salvate

Con **Salva le registrazioni** attivo (nelle Impostazioni, spento di default), l'audio che registri resta in una cartella del Mac. Si riascolta accanto alla trascrizione, oppure nella Libreria alla voce **File → Registrazioni**. Vedi [la Libreria](/it/guides/library/).

## Se qualcosa va storto

Se chiudi l'app mentre registra, l'audio già registrato viene trascritto prima della chiusura. Se il dispositivo audio viene scollegato, la sessione si chiude in ordine e tiene quello che è stato registrato.
