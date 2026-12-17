---
title: Record and transcribe
description: Microphone and call audio, uploading a file, who is speaking, the vocabulary, moment markers.
---

## Two sources

Granello records two things separately:

- your **microphone**, shown as "You" in the transcript;
- the **call audio**, shown as "Others".

For the call audio, choose **System audio** as "Other participants' audio", in Settings or next to the Record button. Granello then records what the computer plays, with nothing to install. It needs macOS 14.6 or later, and the first time macOS asks for permission (*System Settings → Privacy & Security → Screen & System Audio Recording*).

Use headphones. Without them the microphone also picks up the others, and the transcript has their words twice.

On older systems, see [troubleshooting](/reference/troubleshooting/) for the loopback device.

## Start when the meeting begins

So you don't forget to press Record: open the note of a meeting that hasn't started yet, with **Take notes** on the home page or from **Coming up** in the sidebar. At the top of the note a card offers to start recording at the meeting's start time.

- **Record at 15:00** schedules it: the card turns red and counts down, the button under the note says *Record at 15:00*, and in the sidebar the meeting has a red ring. You can keep writing, or move to other notes.
- **Now** records right away; × closes the card for that note.
- At the start time the recording begins by itself and macOS shows a notification. If you're on the home page the note opens; if you're writing in another note you stay there.
- **Cancel**, in the note or on the home page, removes the schedule and keeps the note. Pressing Record by hand does the same.

The Mac must be awake and Granello open. If the start time passed more than 5 minutes ago (Mac asleep, Granello closed), the recording doesn't start and a notification says so. Granello never stops a recording already in progress: if you're recording another note, it asks you instead. The schedule stays on this Mac, even with [sync between your Macs](/reference/data/#sync-between-your-macs) on, and the meeting must still be in the calendar.

## While recording

- The bar under the note shows the audio levels and the timer.
- The **Transcript** panel on the right is open from the start, and the text fits next to it on a laptop screen too. Its title shows how many pieces the transcript has; the sidebar icon in the top right corner closes it and opens it again.
- **⚑ Mark** (⇧⌘M), at the bottom of the panel, adds a marker with the minute to your note, without moving the cursor. When the transcription ends, the AI writes in each marker what was being said around that minute.
- **❝ Quote**, next to it, puts the last transcribed sentence in your note, with who said it and the minute it started.
- With the panel closed, **⚑ Mark** and **❝ Quote** move to the bar under the note.
- The [screenshot](/guides/notes/#screenshots) button in the bar under the note captures a slide or a shared screen and adds it with a marker at that minute.
- The row above the bar says **who is speaking**. Click a name, or press ⌘1 to ⌘6 for the names in the row and ⌘0 to go back to yourself or to "Others": the transcript credits that person from when they started talking (the last pause before your click), word by word, so a click a second or two late is fine. Everyone else is in the menu at the end of the row. The text shows up when a piece of audio closes on a pause, a few seconds later.
- The names go to the **call** once call audio has been transcribed, so the microphone stays yours; in a meeting room, with nobody on a call, they go to the **microphone**, for several people sharing one Mac. The first chip of the row switches between the two, for a room with someone also on the call.

You can stop and resume on the same note: the transcript continues.

## How transcription works

The audio is cut on pauses, into pieces of 6 to 20 seconds, and each piece is transcribed on your Mac by whisper.cpp. The note's title, its attendees and the words of the [vocabulary](#vocabulary) are given to the model as a hint for names and terms. Phrases that speech models invent on silence are filtered out.

## Vocabulary

In **Settings → Transcription → Vocabulary** list product names, acronyms and terms, one per line (*NordLine*, *OKR*). The transcript spells them that way even when it hears them split up or with the wrong capitals: *nord line*, *Nordline* and *nord-line* all become *NordLine*. AI notes and the chat get the list along with the attendees, and so does online refinement.

A word heard wrong in a transcript: select it and use **Fix…**. Type how it is spelled and press Enter: it is fixed throughout the note's transcript and, with **Add to vocabulary** ticked, future transcripts spell it right from the start. In a hardened note **Add to vocabulary** starts unticked: the vocabulary applies to every note and also goes to online models, so a word from there goes in only if you choose it.

## Upload a file

**Upload audio** transcribes an existing file instead of recording live: MP3, M4A/AAC, WAV, FLAC, OGG Vorbis, AIFF, CAF, or the audio track of an MP4 or MOV video. The file is read where it is and never copied. Opus is not supported.

## Who said what

Click the name above a piece of the transcript (*You*, *Others* or a person) to give the whole piece to an attendee, to yourself or to a new name. To give only part of it, select that part and use **Who's speaking…**.

## Saved recordings

With **Save recordings** on (Settings, off by default), the audio you record stays in a folder on your Mac. Listen to it next to the transcript, or in the Library under **Files → Recordings**. See [the Library](/guides/library/).

## If something goes wrong

If you quit while recording, the audio already recorded is transcribed before the app closes. If the audio device is unplugged, the session ends cleanly and keeps what was recorded.
