---
title: Your first note
description: Set up a transcription model and an AI provider, record a conversation and get the AI notes.
---

The Home screen shows what is still missing after the first launch. There are three things to set up, all in **Settings**.

## Set up

1. **Local transcription**: download a whisper model. `large-v3-turbo-q5_0` (547 MB) is the recommended one on Apple Silicon; `base` is enough for a quick try.
2. **AI models**: paste the API key of your provider, add a local provider, or connect Granello Cloud if you have an invite. The key goes to the macOS Keychain. See [local models](/privacy/local-models/) to keep everything on your Mac.
3. **Calendar** (optional): add a calendar by pasting its secret iCal address. Upcoming events then appear on the [Home screen](#the-home-screen), with one click to open their notes. Each calendar is set up once; with several [vaults](/reference/data/#vaults), each one shows the calendars you choose for it.

To look around first, **Load sample data** on the Home screen fills the app with 51 made-up notes. They are removed with one click and never touch your own notes. If you don't need the card, close it with the ×: the sample data stays in Settings → Data and privacy.

## The Home screen

The card at the top shows one thing, the one you need right now:

- **Before and during a meeting**: the event, the note worth rereading and its open actions, which you can tick there. Next to the note you read why it was picked: the last one of the same series, one with the same title, or a recent one about the same thing. If it is a wrong link, **Not related** removes it.
- **Right after a meeting**: **Generate AI notes**, if they are not there yet.
- **The rest of the time**: the last note you changed, to pick up where you left off.

Below is the **Schedule**. A recurring event where you usually don't take notes shrinks to a small line, so the others stand out.

On the right, or below the schedule in a narrow window, are the **Open actions** of the last 30 days, which you can tick there:

- **For you**: the ones that start with your name, for example `@[Elena Rossi]: send the contract`. This needs your name in **Settings**, under **Your name**.
- Then the ones from the last three notes that have any. Click a title to open the note.

All this is worked out on your Mac from the calendar and the text of your notes.

![The Home screen: the card for a meeting about to start, with the open actions of the related note, the schedule below and the open actions of the latest notes on the right](../../../assets/shots/en/home.webp)

## Record

1. Press **New note** (⌘N), or **Take notes** on a calendar event.
2. Choose the note's **Privacy** level in the header, if it should not be the standard one. See [privacy levels](/privacy/levels/).
3. Press **Record**. The first time, macOS asks for permission to use the microphone.
4. Write the few things that matter to you. Press **⚑ Mark** (⇧⌘M) when something important is said: the note keeps the minute.
5. Press **Stop**.

![A recording in progress: above the bar, the row for who is speaking (Me, Marco Bianchi, Elena Rossi, with shortcuts ⌘0 to ⌘2), then the audio level, the timer and the Mark button](../../../assets/shots/en/recording.webp)

## Get the notes

The **Transcript** panel on the right shows what was said, with who spoke and the minute. Then press **Generate AI notes**: the model merges your notes and the transcript into complete notes, following the note's template. The AI notes stay editable, and your own notes are kept in their tab.

![AI notes next to the transcript](../../../assets/shots/en/transcript.webp)

Next: [how privacy works](/privacy/overview/).
