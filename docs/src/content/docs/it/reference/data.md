---
title: Dati e file
description: Dove Granello tiene note, modelli, registrazioni, chiavi e log, e come farne una copia.
---

Tutto quello che Granello salva è sul tuo Mac.

## La cartella dei dati

`~/Library/Application Support/ch.dambox.granello/`

| Voce | Cos'è |
| --- | --- |
| `granello.sqlite` | Il database: note, note AI, trascrizioni, tag, persone e gruppi, chat, template, impostazioni e indirizzi del calendario |
| `models/` | I modelli whisper che hai scaricato |
| `attachments/` | Le immagini incollate e i file allegati. Vengono tolti quando si elimina l'ultima nota che li usa |
| `recordings/` | Le registrazioni salvate, se non hai scelto un'altra cartella |
| `audio/` | L'audio in attesa della trascrizione online, solo con quell'opzione attiva, finché non lo affini o lo elimini. Cancellato dopo il caricamento |
| `waveforms/` | Le forme d'onda mostrate nei player, calcolate dalle registrazioni |

## Altrove

- **API key**: nel Portachiavi di macOS.
- **Log**: `~/Library/Logs/ch.dambox.granello/Granello.log`. Non contengono note, trascrizioni, API key né indirizzi del calendario.

## Copia di sicurezza

Chiudi Granello e copia la cartella dei dati. Time Machine la include di default. Per passare a un altro Mac, copia la cartella nello stesso posto e inserisci di nuovo le API key: il Portachiavi non fa parte della cartella.

## Vault

Un vault è una cartella con il suo database, i suoi allegati e le sue registrazioni: le note di un vault esistono solo lì. Mettine uno su un disco cifrato o esterno per tenere le note riservate separate dalle altre. La cartella dei dati qui sopra è il vault **Principale** e c'è sempre.

**Impostazioni → Vault** aggiunge un vault: dagli un nome, scegli la sua cartella e un livello minimo di privacy. Una cartella vuota diventa un vault nuovo; la cartella di un vault che esiste già, anche creato su un altro Mac, viene ritrovata con le sue note.

- **Se ne apre uno alla volta.** Con più di un vault, un'icona accanto a Impostazioni, in fondo alla barra laterale, ne apre un altro. Elenco delle note, Libreria, ricerca e chat mostrano solo il vault aperto. Non si può cambiare vault mentre è in corso una registrazione o una generazione dell'AI.
- **Cosa contiene un vault**: `granello.sqlite` (note, note AI, trascrizioni, tag, progetti, persone, chat), `attachments/`, `recordings/`, `audio/` e `waveforms/`.
- **Cosa resta su questo Mac per tutti i vault**: impostazioni, template, indirizzi dei calendari, l'elenco dei vault, i modelli whisper e le API key.
- **Calendari**: ogni calendario si configura una volta sola, e ogni vault sceglie quali mostrare nella Home e nelle notifiche: in **Impostazioni → Calendario** ("Mostrato in"), oppure con i nomi dei calendari accanto a **In agenda** nella Home, che valgono per il vault aperto. Un calendario nuovo compare in tutti i vault finché non lo togli da uno.
- **Privacy minima**: nessuna, almeno audio locale, o sempre blindata. Le note nuove del vault partono da quel livello e non possono scendere sotto. Alzare il minimo alza subito le note del vault che stavano sotto. Vedi i [livelli di privacy](/it/privacy/levels/).
- **La privacy minima segue il vault.** È scritta nel vault, non in questo Mac: aggiungendo su un altro Mac un vault che esiste già vale la sua, e lì puoi solo alzarla. Per cambiarla il vault deve essere raggiungibile.
- **Un vault su un disco non collegato** compare come non disponibile. Se era quello aperto, Granello parte dal vault Principale.
- **Un computer alla volta.** Mentre un vault è aperto, nella sua cartella c'è il file `granello.lock` con il nome del computer che lo usa; sparisce alla chiusura. Un altro computer lo vede come «Aperto su…» e non lo apre. Se quel computer non lo sta più usando (si è spento di colpo, il disco è stato staccato), **Apri comunque** lo prende. Non mettere un vault in una cartella sincronizzata (iCloud Drive, Dropbox) per usarlo da due computer insieme: lì il file arriva in ritardo e il controllo non basta a proteggere il database.
- **Togli dall'elenco** dimentica soltanto il vault: la cartella e i suoi dati restano dove sono. Per eliminare un vault, elimina la sua cartella.

Granello non cifra un vault: la protezione viene da dove lo metti, per esempio un'immagine disco cifrata o un disco esterno cifrato.

## Cartella delle registrazioni

**Impostazioni → Audio e registrazioni** ti fa scegliere dove vanno le registrazioni salvate del vault Principale. Quelle fatte prima del cambio restano dov'erano e continuano a funzionare. Gli altri vault tengono sempre le registrazioni nella propria cartella.

## Anteprime per sviluppatori

**Impostazioni → Dati e privacy → Anteprime per sviluppatori** mostra le funzioni non ancora finite. È spenta di default. Un'anteprima può cambiare o sparire da una versione all'altra: provala solo con i dati di esempio.

### Sync tra i tuoi Mac

Per ora c'è un'anteprima: il sync di un vault tra i tuoi Mac attraverso una cartella, per esempio in iCloud Drive. Si attiva in **Impostazioni → Vault**, con aperto il vault da sincronizzare. La cartella di sync contiene note, trascrizioni e allegati in chiaro.

- **Si sincronizza solo il vault aperto**, non tutti. La cartella di sync non è un vault: il vault resta dov'è, e nella cartella ogni Mac scrive le sue modifiche, che gli altri Mac leggono e applicano.
- **Conflitti**: per ogni campo vince la modifica più recente. Se la stessa nota cambia su due Mac insieme, la versione rimasta indietro viene tenuta da parte.
- **Viaggiano**: note con il loro testo, note AI, partecipanti, gruppi e tag, trascrizioni, le immagini e i file allegati alle note, le chat (quella di ogni nota e *Chiedi alle note*), progetti, persone e le proposte che hai scartato. Se due Mac cambiano insieme i membri di un gruppo, restano tutte e due le modifiche. Un allegato grande può comparire sull'altro Mac qualche secondo dopo la sua nota.
- **Non viaggiano**: audio e registrazioni, file importati senza nota (per ora), impostazioni, template, calendari, API key e la rubrica del Mac, che Granello non copia mai.
- **Non viaggiano mai**: le note blindate, i loro allegati, le persone che compaiono solo in note blindate e in nessun gruppo (partono quando compaiono in un'altra nota o entrano in un gruppo) e una conversazione di *Chiedi alle note* che ha letto una nota blindata (con un modello locale): resta sul Mac finché non la svuoti. Un vault con privacy minima blindata non si sincronizza, anche se è diventato blindato dopo aver acceso il sync. Una nota blindata su questo Mac non cambia con il sync, neanche nella privacy; quando la riapri, parte tutta, con trascrizione e chat.

Per aggiungere un altro Mac, accendi lì le anteprime per sviluppatori, apri il vault che deve ricevere i dati (per esempio il Principale) e, in **Impostazioni → Vault**, scegli la stessa cartella di sync. Quel vault si unisce al primo: riceve le sue note e manda le proprie. Per tenerli separati, sull'altro Mac usa un vault nuovo e vuoto. Riaccendendo il sync su un Mac che l'aveva già, Granello legge prima cosa hanno cambiato gli altri Mac nel frattempo, così la copia più vecchia di questo Mac non lo copre.

**Impostazioni → Vault** elenca ogni Mac che scrive nella cartella, con l'ora della sua ultima scrittura: **Cartella controllata** dice solo quando questo Mac ha guardato l'ultima volta, quindi è qui che si vede se l'altro Mac ha mandato qualcosa. Se un file di un altro Mac non arriva, l'elenco dice quale e da quando. Le modifiche partono da questo Mac quando smetti di scrivere per mezzo minuto, al più tardi dopo due minuti, e quando chiudi Granello; **Sincronizza ora** le manda subito. Da lì è il servizio della cartella (iCloud Drive) a portarle all'altro Mac, con i suoi tempi.

**Impostazioni → Vault** mostra le ultime operazioni del sync in **Ultime operazioni**: cosa è partito da questo Mac e cosa è arrivato, con com'è andata (applicata, c'era già, più vecchia di quella qui, un tipo sconosciuto da una versione più nuova…). **Rileggi i log** rilegge da capo i log degli altri Mac: arriva quello che una versione precedente aveva saltato, e niente di quello che c'è già cambia. Una versione nuova rilegge da sola quando sincronizza qualcosa di nuovo. Rileggendo, Granello toglie da questo Mac anche le note arrivate da un file del log che un altro Mac ha poi riscritto: fino alla 0.2.17 poteva succedere, e la loro cancellazione non arrivava mai. Si tolgono solo qui, e il registro le elenca.

Ogni cartella di sync appartiene a un solo vault. Per sincronizzare un altro vault, aprilo e scegli un'altra cartella vuota, per esempio `Granello-Clienti` accanto alla prima.

## Eliminare

- Eliminare una nota toglie il suo testo, la sua trascrizione e le sue registrazioni salvate.
- **Togli i dati di esempio** toglie solo le note di esempio.
- Per togliere tutto, chiudi Granello ed elimina la cartella dei dati e quella dei log.

## Versioni del database

Il database viene aggiornato quando lo apre una versione nuova di Granello. Una versione più vecchia dell'app non apre un database creato da una più nuova.
