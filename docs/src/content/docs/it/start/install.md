---
title: Installazione
description: Scarica Granello per i Mac con Apple Silicon o compilalo dal codice.
---

Granello gira sui Mac con Apple Silicon (M1 o successivi) e macOS 13 o successivo.

## Homebrew

Su Mac, il modo più rapido:

```bash
brew install --cask davidnussio/tap/granello
```

## Download

Oppure scarica `Granello-<versione>-macOS-arm64.dmg` dall'[ultimo rilascio](https://github.com/davidnussio/granello/releases/latest). Per registrare gli altri partecipanti dall'audio di sistema serve macOS 14.6 o successivo. Apri il DMG e trascina Granello in Applicazioni.

Granello è firmato con un Developer ID di Apple (dambox Sagl) e notarizzato da Apple: macOS lo apre subito, che arrivi da Homebrew o dal DMG.

## Compilare dal codice

Requisiti:

- macOS 13 o successivo.
- Rust stabile, Node 20 o successivo, pnpm.
- Xcode Command Line Tools e `cmake` (`brew install cmake`).

```bash
git clone https://github.com/davidnussio/granello.git
cd granello
pnpm install
pnpm tauri dev      # avvio in sviluppo
pnpm tauri build    # .app e .dmg in src-tauri/target/release/bundle
```

I pacchetti di rilascio includono un piccolo ffmpeg, che serve a comprimere le registrazioni e a togliere le pause. Una build dal codice usa l'ffmpeg installato sul computer, se c'è. Per includerlo come nei rilasci:

```bash
scripts/build-ffmpeg.sh
pnpm tauri build --config src-tauri/tauri.ffmpeg.conf.json
```

Una build compilata dal codice **non è firmata** con un Developer ID di Apple. Sul Mac che l'ha compilata si apre normalmente. Copiata su un altro Mac, Gatekeeper la blocca al primo avvio.

## Provarla senza il backend

L'interfaccia gira anche nel browser con dati di esempio, senza registrazione e senza AI:

```bash
pnpm preview        # http://localhost:1430/preview.html?lang=it
```

## Aspetto

![Impostazioni → Aspetto: la galleria dei temi con Ayu Mirage attivo](../../../../assets/shots/it/appearance.webp)

In **Impostazioni → Aspetto** puoi scegliere **Come il sistema**, **Chiaro**, **Scuro** o **Inchiostro**. Cerca per nome o confronta le miniature, poi selezionane una per applicare il tema. Nella galleria trovi le palette integrate in ordine alfabetico, tra cui Ayu, Catppuccin, Everforest, GitHub, Kanagawa, Rosé Pine e Tokyo Night. Per creare un tema, scegli quello da cui partire e premi **Crea tema**. Dagli un nome, poi scegli i colori con il selettore o scrivi un codice esadecimale a sei cifre come `#305d94`. Con **Salva e applica** passi al nuovo tema. Puoi selezionarlo di nuovo e premere **Modifica tema** per cambiarlo. Con **Testo su accento** e **Testo su registrazione** scegli il colore delle scritte e delle icone sui due sfondi. Quando cambi uno di questi sfondi, Granello regola il testo se il contrasto è basso. Per generare i colori con il modello configurato per le note, descrivi l’aspetto che vuoi e premi **Genera palette**. Il modello riceve la descrizione e i colori attuali. Puoi controllare e modificare la proposta prima di salvarla. I temi restano sul dispositivo e valgono per tutti i vault.

## Aggiornamenti

L'app controlla all'avvio se c'è una versione nuova e chiede prima di installarla. Si riavvia solo se non sta registrando.

Poi: [la prima nota](/it/start/first-meeting/).
