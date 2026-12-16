---
title: Write notes
description: The notes editor, its blocks, find and replace, quotes from the transcript and AI inside the editor.
---

Notes are written in a Markdown editor and saved as you type. Type `/` for the [command menu](/reference/slash-commands/); select text for the formatting bar.

![Notes with a table of contents, a transcript quote, a marked moment, pros and cons and a table](../../../assets/shots/en/notes.webp)

## Blocks

Everything is saved as readable Markdown, so your notes are still yours outside Granello.

| Block | How to insert it | In Markdown |
| --- | --- | --- |
| Table | `\|` + space | a Markdown table |
| Callout | `!` + space | `> [!NOTE]`, `> [!WARNING]`, `> [!DECISION]` |
| Collapsible section | `/` menu | `::: details Title` … `:::` |
| Columns | `/` menu | `:::: columns` with a `::: column` each |
| Image, attachment | paste, drop or `/` menu | `![alt](attachments/…)` |
| Link preview | `/` menu | `[Title](https://… "preview")` |
| Formula | `$x^2$`, `$$` + space | `$…$`, `$$` … `$$` |
| Table of contents | `/` menu | `[[toc]]` |
| Highlight | ⌘⇧H | `==text==` |
| Person | `@` | `@[Name]` |
| Date | `/` menu | `[[2026-11-26]]` |
| Link to a note | `[[` or `/` menu | `[[Title]]`, `[[Title\|text]]` |
| Poll | `/` menu | `::: poll Question` |
| Kanban board | `/` menu | `::: kanban` |
| Timeline | `/` menu | `::: timeline` |
| Pros and cons | `/` menu | `::: pros-cons` |
| Decision matrix | `/` menu | `::: matrix` around a table |
| Star rating | `/` menu | `[[rating:4]]` |
| Timer | `/` menu | `[[timer:05:00]]` |
| Progress bar | `/` menu | `[[progress]]` |
| Chart | `/` menu | `[[chart:bar]]`, `[[chart:line]]` |
| Diagram | `/` menu | a `mermaid` code block |
| Whiteboard | `/` menu | a `sketch` code block |
| Embed | `/` menu | `[Title](https://… "embed")` |
| Live AI block | `/` menu | `::: ai Request` … `:::` |
| Transcript quote | select text in the transcript | `::: quote 12:34 Name` … `:::` |
| Moment marker | ⇧⌘M while recording | `::: moment 12:34` … `:::` |

## Quotes from the transcript

Select a sentence in the Transcript panel and press **❝ Quote**. The note gets a quote with who said it and the minute; ↗ on the quote reopens the transcript at that point. While recording, **❝ Quote** at the bottom of the panel (or in the bar under the note, with the panel closed) quotes the last transcribed sentence without selecting anything. From the `/` menu the quote is empty, at the current minute of the recording.

## Screenshots

The screenshot button in the bar under the note (next to the assistant) captures the whole screen at once and adds it at the end of the note you are looking at, your notes or the AI notes, without moving the cursor. Granello's own window stays out of the image. ⌥ click to choose the area before the shot instead: drag, or press Space to pick a window; Esc cancels. The `/` command **Screenshot** puts the whole screen at the cursor. While recording, a [moment marker](/guides/recording/#while-recording) at that minute comes first, so ↗ opens the transcript there and the AI can write what was being said. The image is copied into the note's attachments, like a pasted one. Only on macOS.

With several displays it captures one: the display with the window you were using before Granello or, if Granello fills most of its own display, another one, where the call usually is. To decide yourself, right-click the button and choose the display: it applies to the `/` command too and stays until you change it. If that display is not connected, Granello goes back to choosing by itself.

The first time, macOS asks for permission: allow Granello in System Settings → Privacy & Security → Screen & System Audio Recording, then reopen it.

### Crop and draw on an image

Move over an image in the note and press **Edit** (or double-click it); right after a screenshot, the notice also has **Crop or draw**. Drag to crop, highlight, draw with the pen, place an arrow, or cover names and numbers with a black box. ⌘Z removes the last mark, ⌘Enter saves.

When you save, the new image takes the place of the original, which is deleted from the sync folder too: what you cropped out or covered cannot be recovered. The original stays if another note uses it as well, and another Mac that had already received it keeps its copy. GIFs cannot be edited.

## Find and replace

⌘F opens find and replace inside a note. Matches are highlighted, Enter and Shift Enter move between them, and **All** replaces every match with a single undo. It searches the note's text; blocks made of data (polls, kanban boards, quotes) are left out.

![Find and replace, with the matches highlighted](../../../assets/shots/en/find.webp)

## Copy, print, delete

The three icons at the top right of a note copy it, print it (or save it as PDF) and delete it.

Copy works the same way here and under every AI answer. One click puts two versions on the clipboard, and the app you paste into takes the one it needs:

- **Teams, Word and email** get formatted text, with headings, lists, bold and tables. Granello's own blocks become ordinary lists and tables, checkboxes become ☐ and ☑. Images, whiteboards and charts are not copied: images and whiteboards leave a label in their place, formulas and diagrams are pasted as their source text.
- **Plain text fields**, such as a terminal or a code editor, get the Markdown exactly as Granello stores it.

To copy only the Markdown, for example when an AI chat or GitHub takes the formatted version, hold **⌥** while you click.

## AI assistant

Under **My notes** there is one AI field for the note: it writes with you, and it answers questions about the meeting. **✦** in the bottom right corner opens and closes it (⌘J too); Granello remembers your choice for every note. It uses the model you chose for the chat in **Settings → AI models**.

The ✦ button glows softly as the pointer approaches. A few specks briefly spread outward when you click. Turn on Reduce Motion to skip the particles.

- **Paste messy text**, such as notes taken in a hurry or a piece of an email, and press Enter: it comes back tidy, with grammar fixed, headings, bullet lists, bold for decisions and dates, and a checklist for action items. Nothing in it is dropped.
- **Ask for a structure**: "a table with 6 rows and 4 columns titled Who, What, When, Notes", "a checklist for the launch".
- **Select text in the note** first, and the request works on the selection: "tidy this", "make it a table", "translate it into English". Without a selection, "tidy up my notes" rewrites the whole note.
- **Speak instead of typing**: the microphone next to the send button listens until you press it again, then puts what you said in the field, ready to send or correct. To dictate straight into the note, use [Dictate into the note](/reference/slash-commands/#dictate-into-the-note) (⇧⌘D).
- **Ask a question**, such as "what was left undecided?" or "write a follow-up email": the answer stays in the conversation, and **↓ Add to the note** or **Copy** takes it where you need it.

Text written for the note goes straight in, after the line with the cursor (at the end, if you have not clicked in the note yet), and lights up for a moment. **↶ Undo** under a result takes it back (⌘Z in the note does the same).

**Meeting transcript ✓** next to the field means the AI also reads the transcript and the AI notes. It is on when the note has a transcript; turn it off when you are only tidying text, so less is sent and it costs less.

Once the text is in the note, the conversation shrinks to a single line with the result, and the field shrinks to one line while you are not using it. **Conversation ▴** opens it again, **Collapse ▾** closes it, Esc closes the field. The arrows next to them take the conversation to the full page, over the note, for longer answers; Esc or the arrows bring the note back. The conversation is saved with the note and syncs like the rest; **Clear** empties it.

## AI inside the editor

- A **live AI block** holds a request, such as "summarize the client's objections", and its answer. The answer is recomputed while you record and once more when the transcription ends.
- **✦** on a poll, kanban board, timeline, pros and cons, decision matrix or diagram creates or edits the block from a request.
- **✦** on selected text rewrites it: shorten, translate, expand.
- **✦** next to the title proposes a title from notes and transcript.

Each of these sends the notes and the transcript to the AI provider you configured (the AI assistant sends the transcript only while **Meeting transcript** is on). See [privacy levels](/privacy/levels/) for notes where that must not happen.
