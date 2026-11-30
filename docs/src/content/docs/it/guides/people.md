---
title: Persone
description: "Le persone delle tue note e i loro gruppi: team, reparti, clienti, tutta l'azienda. Correggi un nome ovunque, unisci i doppioni, importa un file vCard e usa la rubrica del Mac."
---

**Persone**, nella barra laterale, elenca chi compare come partecipante nelle tue note e i gruppi di cui fa parte. Granello le propone quando aggiungi i partecipanti a una nota, e aggiunge da solo quelle nuove.

![La pagina Persone con un team aperto](../../../../assets/shots/it/people.webp)

## Gruppi

Un gruppo riunisce delle persone: un team, un reparto, un cliente, tutta l'azienda. I gruppi stanno uno dentro l'altro come i progetti (`Tutta l'azienda › Team Mobile`) e la colonna a sinistra li mostra in albero, sotto **Tutte le persone** e **Senza gruppo**. Scegli un gruppo per vederne i membri. Chi è in un gruppo dentro un altro è anche in quello: un gruppo elenca le persone dei gruppi che contiene, una persona mostra il percorso intero (`Tutta l'azienda › Team Mobile`), e togliere qualcuno da un gruppo lo toglie anche da quelli dentro. La freccia accanto a un gruppo chiude il suo ramo (← e → dalla tastiera, ↑↓ passano da un gruppo all'altro), e con tanti gruppi un campo sopra l'albero ne trova uno.

**+ Nuovo gruppo** chiede il nome, il gruppo che lo contiene, un colore e come entra il gruppo in una nota:

- **Team**: aggiungendolo a una nota entrano anche i suoi membri come partecipanti, uno per uno. Togli la spunta a chi non c'era. Va bene per uno standup, un gruppo di progetto, un comitato.
- **Pubblico**: nella nota resta un solo chip e non entra nessuno. Spunta solo chi ha parlato o va citato. Va bene per tutta l'azienda o un reparto, dove l'elenco di tutti seppellirebbe la nota.

Un gruppo nuovo con più di 15 persone parte come pubblico; si cambia in **Modifica…**, dove puoi anche aggiungere la **mailing list** del gruppo (`tutti@azienda.ch`): un invito del calendario a quell'indirizzo è un invito al gruppo.

Per riempire un gruppo aprilo e scrivi nel campo di ricerca: sotto, Granello propone le persone che corrispondono e, se il nome è nuovo, lo aggiunge come persona nuova (Invio aggiunge l'unica proposta). Per aggiungerne tante insieme premi **+ Aggiungi persone** in alto (o incolla direttamente nello stesso campo) e incolla un elenco: una persona per riga, con l'email se ce l'hai (`Nome <email>`, oppure nome ed email in due colonne di un foglio di calcolo). Vanno bene anche i destinatari copiati da un'email, anche tutti su una riga come li copia Outlook (`Rossi Mario <mario.rossi@…>; Bianchi Paolo <…>`): per una lista di distribuzione, prima espandila nel campo dei destinatari. Vanno bene anche le virgole come le copiano Mail e Gmail, l'email accanto al nome o tra parentesi, e una riga di intestazione. **+ Aggiungi persone** elenca tutte le persone trovate, con l'email e se sono già in rubrica o nuove; Granello le riconosce dall'email, dal nome o da un altro nome. Eliminare un gruppo chiede conferma e lascia le note e le persone come sono.

## I gruppi in una nota

Sotto il titolo di una nota, **+ Gruppo** aggiunge un gruppo. Un clic sul chip del gruppo mostra i membri e lascia spuntare chi c'era; × toglie il gruppo e, se tra i partecipanti ci sono suoi membri, chiede, su una riga sua, se togliere anche loro (**Togli il gruppo e N partecipanti**, **Togli solo il gruppo** o **Annulla**); chi è anche in un altro gruppo della nota resta. Quando tutti i membri di un team sono già tra i partecipanti, Granello propone il team accanto ai chip.

I membri di un team non hanno un chip ciascuno: li rappresenta il chip del gruppo, che dice anche se manca qualcuno (`Team Mobile 3/4`). Restano comunque partecipanti della nota, per la trascrizione, la rubrica e la ricerca. Un chip suo lo ha solo chi è fuori dai team della nota; dopo i primi otto, **+N altri** mostra gli altri (chi ha parlato nella trascrizione viene per primo). Con più di 15 partecipanti la riga diventa un riassunto su una riga sola (**41 partecipanti · Team Mobile 38/40 · …**): un clic la apre, **Riduci** la richiude.

C'era qualcuno che non è nel gruppo? Il riquadro del chip elenca i partecipanti della nota che non ne fanno parte (**+ Nome** li aggiunge) e ha un campo per aggiungere chiunque altro, con le proposte dalla rubrica. Quando un partecipante non è in nessun gruppo, come un collega nuovo, Granello propone di aggiungerlo al team della nota (**+ Nome in «Team»?**); la × accanto smette di proporre quella persona per quel gruppo. Le note del gruppo sono nella [Libreria](/it/guides/library/), sotto **Gruppi**.

Dal calendario: quando l'evento ha invitato la mailing list di un gruppo, la nota propone quel gruppo (**+ Tutta l'azienda da «All-hands»**); mailing list e sale riunioni non diventano mai partecipanti. Un evento con più di 15 invitati propone il gruppo che li comprende quasi tutti, oppure **Gruppo con gli N invitati…** per crearne uno, invece di aggiungerli uno per uno. Una nota ha al massimo 100 partecipanti: aggiungendo un team più grande Granello dice quanti ne restano fuori; per un gruppo così grande scegli **Pubblico**.

Mentre registri una riunione con un gruppo pubblico, la riga di **chi sta parlando** propone anche **Pubblico (Tutta l'azienda)**, per le domande dalla sala; lo propone anche **Chi parla…**.

**Dall'ultima volta**: in una nota con un gruppo, una riga sotto il titolo mostra la nota precedente dello stesso gruppo, con le sue decisioni e le azioni ancora aperte, e le azioni aperte assegnate al gruppo in altre note. Un clic apre l'elenco; un clic su un elemento apre la sua nota.

Per assegnare un'azione a tutto il gruppo, menzionalo: scrivendo `@` compaiono anche i gruppi (`- [ ] @[Team Mobile] rilascio della beta`). Rinominando il gruppo, le menzioni lo seguono. Nella pagina Persone l'intestazione di un gruppo dice quante azioni sono ancora aperte nelle sue note (e in quelle dei gruppi dentro), e le apre nella Libreria. Dice anche quando il gruppo si è visto l'ultima volta, ogni quanto di solito, e *non vi vedete da N settimane* quando è passato molto più del solito.

Le note AI e la chat ricevono il nome del gruppo, il tipo e quante persone ha (*Tutta l'azienda (pubblico, 124 persone)*), mai l'elenco dei membri.

## L'elenco

Ogni riga è alta uguale: nome, email, ruolo, gruppi, numero di note e data dell'ultima. In una finestra stretta il ruolo sta accanto al nome. Un `≈` accanto a un nome vuol dire che la persona ha altri nomi (nel tooltip). Un clic sull'intestazione di una colonna ordina per quella, un altro inverte l'ordine. Un clic sul numero di note le apre nella [Libreria](/it/guides/library/). La colonna dei gruppi mostra i gruppi più interni di ogni persona con il percorso (`Tutta l'azienda › Team Mobile`); con un gruppo aperto, solo quelli fuori.

Il chip di un gruppo ha una × che compare passandoci sopra: toglie la persona da quel gruppo senza aprirlo. Se una persona è in più gruppi di quanti ne stanno, la riga mostra i primi e `+N`, con gli altri nel tooltip. Togliere persone da un gruppo, da qui, dalla barra dei comandi o dalla loro scheda, e spostarle mostrano **Annulla** per qualche secondo.

## Scegliere più persone

Un clic su una riga (o sulla sua casella) la sceglie; Maiusc + clic sceglie tutte quelle in mezzo, ⌘A tutto l'elenco, Esc annulla la scelta. Funziona anche la tastiera: ↑↓ si muovono, Maiusc + ↑↓ allargano o accorciano la scelta, Spazio sceglie la riga, Invio la modifica.

Con delle persone scelte, sotto la ricerca compare la loro barra dei comandi; la ricerca resta, e si può continuare a cercare e scegliere. Le azioni valgono solo per le persone scelte che si vedono.

- **Gruppo…**: le aggiunge a un gruppo o a uno nuovo; con un gruppo aperto, le sposta in un altro gruppo o le toglie.
- **Unisci**, con due persone scelte: quella con meno note si unisce all'altra (si può ancora cambiare chi resta).
- **Rimuovi** le toglie dall'elenco e dai gruppi, dopo una conferma; le note restano come sono.

## Correggere un nome

Doppio clic su un nome, un'email o un ruolo (oppure Invio sulla riga scelta) per correggerlo lì. Invio salva e passa allo stesso campo della riga sotto, Maiusc + Invio a quella sopra, Esc annulla: completare quaranta email sono quaranta righe da scrivere, non quaranta finestre. Il nome nuovo arriva in tutte le note: tra i partecipanti, nelle @menzioni delle note e delle note AI, in chi parla nelle citazioni della trascrizione, e nei gruppi. Un nome che è già di qualcun altro non si prende: unisci le due persone.

✎ apre tutti i dati di una persona: nome, email, ruolo e **altri nomi** (un soprannome, un'iniziale, come la scrive il calendario). Scritta così tra i partecipanti, o arrivata così dal calendario o con la sua email, Granello la riconosce: «E. Rossi» diventa Elena Rossi. Rinominando una persona, il nome vecchio resta tra gli altri nomi. La scheda elenca anche le ultime note in cui c'è e le azioni aperte assegnate a lei (`@[Nome]`), e le sue pastiglie dei gruppi hanno una × per toglierla da un gruppo.

## Due persone con lo stesso nome

Granello riconosce una persona prima dall'email, poi dal nome. Chi ha lo stesso nome di una persona in rubrica ma un'altra email è un'altra persona: entra come *Marco Rossi (2)*, che puoi rinominare (*Marco Rossi (Vendite)*). Poi inviti del calendario, elenchi incollati e import trovano ciascuno dalla sua email. Un altro nome che hanno due persone (*M. Bianchi*) non serve a indovinare: resta come è scritto.

## Unire due persone

La stessa persona finisce spesso scritta in due modi ("Marco" e "Marco Bianchi"). Passa su quella da togliere, premi ⇢ e scegli chi è davvero. Le sue note passano all'altra, senza doppioni; email e ruolo passano anche loro se l'altra non li aveva, e il nome tolto diventa uno dei suoi altri nomi.

In **Da sistemare**, a sinistra, **Possibili doppioni** elenca le coppie che sembrano la stessa persona: stessa email, stesso nome scritto diversamente («Rossi, Elena») o con l'iniziale («E. Rossi»). **Unisci in…** tiene la persona con più note, **Al contrario** tiene l'altra, **Sono due persone** smette di proporre la coppia. **Senza note** elenca chi non è in nessuna nota, per togliere chi non serve. **Gruppi suggeriti** elenca le stesse persone (da 3 a 15) che si sono ritrovate in almeno tre note senza un gruppo, e gli invitati di un evento ricorrente del calendario: **Crea il gruppo…** lo crea, e il gruppo entra anche nelle note in cui si sono ritrovate; **Non serve** smette di proporlo. Queste scelte stanno nel vault, così valgono anche sugli altri Mac.

Rimuovere una persona (×, poi conferma) la toglie dall'elenco e dai suoi gruppi: le note restano come sono.

## Importare da un file

**Importa vCard o CSV…** legge un file `.vcf` esportato da Contatti, Google Contatti o Outlook, oppure un elenco CSV (virgola, punto e virgola o tabulazione). In un CSV la prima riga, in italiano o in inglese, dice le colonne: nome (o nome e cognome), email, ruolo e gruppo. Un gruppo scritto `Azienda/Vendite` sta dentro `Azienda`; più gruppi nella stessa cella si separano con `|`. Un percorso resta al suo posto: se un gruppo `Vendite` c'è già altrove, `Clienti/Vendite` crea `Vendite (Clienti)` dentro `Clienti`. Da un vCard Granello legge anche il ruolo (*TITLE*) e i gruppi (*CATEGORIES*, le etichette di Google e di Contatti). I gruppi che non ci sono ancora vengono creati, e le persone ci entrano. Granello mostra chi contiene e scegli tu chi aggiungere: chi è già nell'elenco parte senza spunta e riceve email e ruolo, se non li aveva. Con un gruppo aperto, chi aggiungi può entrare anche nel gruppo. Non viene aggiunto niente finché non premi **Aggiungi**.

**Impostazioni → Persone → Esporta in CSV…** salva la rubrica e i gruppi nello stesso formato, pronti da importare di nuovo o da aprire in un foglio di calcolo.

## La rubrica del Mac

In **Impostazioni → Persone** attiva **Proponi i contatti della rubrica** e la prima volta macOS chiede il permesso. Da lì, mentre scrivi un partecipante, Granello propone anche i nomi della rubrica e ne prende l'email. **Completa le email mancanti** cerca nella rubrica le persone dell'elenco che non hanno ancora un'email.

Granello legge solo i nomi che cerchi: la rubrica non viene copiata e resta sul tuo Mac. L'opzione è spenta di default. Per fermarla spegnila lì o togli il permesso in *Impostazioni di Sistema → Privacy e sicurezza → Contatti*.
