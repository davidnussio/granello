# Granello

**English** · [Italiano](README.it.md) · [Documentation](https://granello.dambox.ch)

A notepad for macOS: jot down a few notes during a call or a conversation, Granello records and transcribes **locally** with whisper.cpp, then an AI model (Claude or a local model) merges your notes and the transcript into complete notes. No bot joins the call.

## Features

- **Notes + recording**: Markdown editor (TipTap) with a `/` command menu (typing a group's name, like `/notes`, lists the whole group), a formatting toolbar on selection, links and checklists, autosave, recording with audio levels and a timer, resuming on the same note.
- **Moment markers**: while recording, press ⇧⌘M (or "⚑ Mark" at the bottom of the transcript panel, which is open from the start) and the note keeps a marker with the minute, without moving your cursor. When the transcription ends, the AI writes in each marker what was being said around that minute; ↗ on a marker opens the transcript at that point. Markers also tell the AI notes which parts mattered to you.
- **Vaults**: a vault is a folder with its own database, attachments and recordings (Settings → Vaults). Put one on an encrypted or external disk to keep confidential notes apart: its notes exist only there. One vault is open at a time, chosen from the icon next to Settings at the bottom of the sidebar, and a vault can set a minimum privacy level (at least local audio, or always hardened) that its notes cannot go below. Settings, templates, models and API keys stay on the Mac and apply to every vault. Granello does not encrypt a vault itself.
- **Sync between Macs (developer preview)**: a vault syncs through a folder (for example in iCloud Drive): each Mac writes its changes to its own log there and reads the others', field by field, with the latest change winning; note texts changed on two Macs keep both versions, and group members changed on two Macs are merged. Hardened notes, their attachments and transcripts never leave the Mac, a note hardened on one Mac does not change through sync, and a hardened vault does not sync. Changes leave a Mac when you stop writing for half a minute (two minutes at the latest) and when you quit, so the folder gets few files. Settings → Vaults lists each Mac with its last write, a file that does not arrive, and the latest operations, and can re-read the logs.
- **Privacy per note**: each note has a Privacy level. **Hardened** means nothing leaves the Mac: AI notes, chat, the editor's AI and the title use only a model served on this Mac (a provider on `localhost`), or are unavailable. In the transcript you can select text and **Redact** it (the text is deleted for good, also from search) or mark it **To review**: while a note has parts to review, it is not sent to online models, and the global chat leaves it out.
- **Several people on one microphone**: while recording, the "At the mic" selector says who is speaking among the attendees (or you); from that moment the transcript credits that person. Afterwards, select any part of the transcript and use "Who's speaking…" to assign it to an attendee, to yourself or to a new name.
- **Privacy at a glance**: the Record button and the top of the transcript show the note's privacy level as an eye: open (standard), half-closed (local audio), crossed out (hardened).
- **Saved recordings (optional, off by default)**: turn on "Save recordings" in Settings and the audio you record is kept in a folder on your Mac (the default one, or one you choose). This includes audio and video files you upload: their audio track is saved as a recording (the video itself is not copied). Play it back from the note, next to the transcript, or from the Library under "Files → Recordings": one card per note with its recordings, each with a player that shows the audio waveform (click or drag it to move), where you can also delete a recording or jump to its note. A note recorded in several takes can have them merged into one file (needs ffmpeg). With ffmpeg (release packages include it), recordings are compressed to M4A (about 20 MB per hour instead of 115) and silent pauses can be removed, automatically or per recording; with pauses removed, the audio timings no longer match the transcript. Redacting part of a transcript deletes that note's recordings.
- **Online transcription with speakers (optional, off by default)**: with a Gladia API key, when a recording ends its audio is kept and the note offers *Refine online*: only when you choose it is the audio uploaded to Gladia and the local transcript replaced by one that tells speakers apart ("Speaker 1", "Speaker 2": click a name to rename it everywhere). This is the only case in which audio leaves the Mac. For it the audio is kept in the data folder until the upload and then deleted; you can also delete it without uploading. It never runs for notes with "local audio" or "hardened" privacy or with parts to review, and redacting a part deletes the kept audio.
- **Sample data**: "Load sample data" (Home and Settings) fills the app with 51 made-up but realistic notes: every editor block, transcripts, AI notes, people, groups and projects for the Library. Each one also carries the `#faker` tag, so they are easy to spot and filter. They follow the interface language and are removed with one click; your own notes are never touched. The texts live in `src-tauri/demo/it.txt` and `en.txt`.
- **Library**: a view to browse notes in cascading columns: pick a dimension (projects, groups, people, tags, period), then a value, then a note, with a preview next to it (summary, open actions, quotes, marked moments). Arrow keys move through the columns and Enter opens the note. Columns select like the Finder (⌘-click, Shift-click, ⌘A) and each dimension shows how many entries it has: two people show the notes with both, and ⌘-clicking more dimensions adds their columns, each filtered by the others (pick two people, then ⌘-click Tags to list only the tags of their notes). The last dimension added takes the right-hand column and the earlier ones stack in the left-hand one, splitting its height. ⌘-click or Shift-click selects several notes to move them to a project, or add or remove a tag on all of them at once. The "Items" switch lists, instead of the notes themselves, the decisions, actions and quotes written in them (decision callouts, checklists, transcript quotes), across all your notes. A **project** has a name, a color and a description ("+ New project" in the Library); a note belongs to one project at most, chosen at the top right of its header, and a project can be archived when it is done. Projects can sit inside other projects (`Clients › Nord`): the Projects column shows them as a tree, and picking a project shows the notes of the projects inside it too. Tags written with `/` (`team/standup`) show as a tree in the same way. The pin next to copy, print and delete keeps a note in the sidebar under **Pinned**, in the order you pinned them; the Library lists them under **Pinned**.
- **Files**: Library → Files lists the files of the open vault in three tabs: recordings, images, and other files (note attachments and files imported without a note), each with a link to its note.
- **Links between notes**: `[[` in a note links another note by its title; a click opens it, a link to a note that does not exist yet is dashed, and renaming a note updates the links to it.
- **Import from Obsidian**: Settings → Import from copies the notes of an Obsidian vault into the open vault. The Obsidian vault is only read. Links become links between notes, embedded images and files become attachments, every folder becomes a project inside the one above (in a PARA vault the Projects, Areas, Resources and Archive folders are left out of the tree), tags, dates, project and participants come from the properties, the other properties go into a collapsible section, and files no note uses go into Library → Files. Every note gets the `#obsidian` tag and the vault's minimum privacy, nothing is sent to a model, importing again skips what is already there, and every import can be undone.
- **People**: the People page (sidebar) lists everyone who appears as a participant in your notes, one row of equal height each, with sortable columns (name, email, notes, last note), their groups and a link to their notes in the Library. Double-click a name or email to fix it in place (Return saves and moves to the next row); the new name changes in every note (participants, @mentions, transcript quotes) and group. Select rows with a click, Shift-click, ⌘A or the arrow keys to add them to a group, move them, merge two of them or remove them (with a confirmation). Type in the search field to add someone, or press **+ Add people** and paste a list (one per line, a spreadsheet column, or an email's recipients as Outlook, Mail or Gmail copy them) to see who is new and add them all. Removing from a group and moving show Undo. Each person's card lists their latest notes and the open actions assigned to them. Settings → People exports people and groups to a CSV in the same format the import reads. Import people from a vCard file, choosing who to add, or turn on your Mac's contacts in Settings → People (off by default) to have them suggested as participants and fill missing emails: Granello reads only the names you search for and copies nothing.
- **Groups**: teams, departments, clients or the whole company, one inside another like projects: whoever is in a group inside another is in that one too (counts, AI prompts, calendar matching, notes), chips show the innermost group with its path, and the tree folds. A **team** added to a note brings its members in as attendees (untick who wasn't there); an **audience** (the whole company) stays a single chip and you tick only who spoke. Tick several people (Shift-click, ⌘A) to add them to a group or start a new one. The Library has a Groups dimension, and search finds notes by group name. A group's mailing list makes calendar invitations to it add the group; big events offer a group instead of every invitee; mailing lists and rooms are never attendees. During a recording, "At the mic" offers the audience of an audience group. AI prompts get the group's name, kind and size, never its members. In a note with a group, "Since last time" shows the previous note of the same group with its decisions and open actions, plus the open actions assigned to the group (`@[Group]`, offered by `@`). The People page suggests groups for people who keep meeting or for recurring calendar events, and a group's header says when it last met and how often it usually does.
- **Role and other names**: each person has a role and other names (nicknames, initials, how the calendar writes them, the names merged into them); written that way, or arriving with their email, Granello recognises them. The People page lists possible duplicates (same email, same name written differently, an initial) and people with no notes. Import a vCard (with TITLE as role and CATEGORIES as groups) or a CSV with name, email, role and group: missing groups are created, nested with `/`, and a path keeps its place (`Sales (Clients)` when `Sales` exists elsewhere).
- **AI inside the editor**: a **live AI block** holds a request ("summarize the client's objections") and its answer, recomputed while you record (at most every two minutes) and once more when the transcription ends. The ✦ button on polls, kanban boards, timelines, pros and cons, decision matrices and Mermaid diagrams creates or edits the block from a request, using what you wrote and the transcript. "✦ To diagram" on a whiteboard has the AI read the sketch and redraw it as a Mermaid diagram (needs a model that accepts images). ✦ on selected text rewrites it (shorten, translate, expand…). ✦ next to the note's title generates the title from what you wrote and the transcript. Every AI request field has a microphone: dictate the request and it is transcribed locally by whisper, like the recording. Each of these sends the notes and the transcript to the AI provider you configured.
- **Transcript quotes**: select a sentence in the transcript panel and "❝ Quote in notes" turns it into a quote with who said it and the minute; while recording, "❝ Quote" at the bottom of the panel quotes the last transcribed sentence, and the `/` command inserts an empty quote at the current minute. The speaker starts as you or "Others" and can be corrected; ↗ reopens the transcript at that point.
- **Editor blocks**: tables, callouts, collapsible sections, columns, images (paste one, or capture the screen in one click with the screenshot button or `/` → Screenshot, with the minute while recording; then crop, highlight, draw or cover parts of it), file attachments, link previews, LaTeX formulas, a live table of contents, highlighting, `@person` mentions and date pills; plus tools for working together: polls, kanban boards, timelines, pros and cons, decision matrices, star ratings, timers, progress bars, charts, Mermaid diagrams, a freehand whiteboard and embeds. Everything is still saved as readable Markdown:

  | Block | Shortcut | In Markdown |
  | --- | --- | --- |
  | Table | `\| ` + space | a Markdown table |
  | Callout | `! ` + space | `> [!NOTE]`, `> [!WARNING]`, `> [!DECISION]` |
  | Collapsible section | `/` menu | `::: details Title` … `:::` |
  | Columns | `/` menu | `:::: columns` with a `::: column` each |
  | Image, attachment | paste, drop or `/` menu | `![alt](attachments/…)`, `[📎 name](attachments/…)` |
  | Link preview | `/` menu | `[Title](https://… "preview")` |
  | Formula | `$x^2$`, `$$` + space | `$…$`, `$$` … `$$` |
  | Table of contents | `/` menu | `[[toc]]` |
  | Highlight | ⌘⇧H | `==text==`, `==text=={.green}` |
  | Person | `@` | `@[Name]` |
  | Date | `/` menu | `[[2026-11-26]]` |
  | Link to a note | `[[` or `/` menu | `[[Title]]`, `[[Title\|text]]` |
  | Poll | `/` menu | `::: poll Question` with `- [3] Option` lines |
  | Kanban board | `/` menu | `::: kanban` with `## Column` and `- card` lines |
  | Timeline | `/` menu | `::: timeline` with `- 2026-11-26 Milestone` lines |
  | Pros and cons | `/` menu | `::: pros-cons` with `+ pro`, `- con`, `= verdict` |
  | Decision matrix | `/` menu | `::: matrix` around a table (criterion, weight, a score per option) |
  | Star rating | `/` menu | `[[rating:4]]` |
  | Timer | `/` menu | `[[timer:05:00]]` |
  | Progress bar | `/` menu | `[[progress]]` (computed from the section's checklists) |
  | Chart | `/` menu | `[[chart:bar]]`, `[[chart:line]]` (draws the table above it) |
  | Diagram | `/` menu | a `mermaid` code block |
  | Whiteboard | `/` menu | a `sketch` code block, one line per stroke |
  | Embed | `/` menu | `[Title](https://… "embed")` |
  | Live AI block | `/` menu ("Ask the AI") | `::: ai Request` … answer … `:::` |
  | Transcript quote | select text in the transcript, `/` menu | `::: quote 12:34 Name` … `:::` |
  | Moment marker | ⇧⌘M or "⚑ Mark" while recording, `/` menu | `::: moment 12:34` … `:::` |
- **Local transcription**: whisper.cpp with Metal on Apple Silicon. Audio is cut on pauses (6-20 s), resampled to 16 kHz and transcribed on a dedicated thread. Typical hallucinations ("Thanks for watching", "[Music]"...) are filtered out. The note's title, attendees and vocabulary (product names, acronyms) are passed as the initial prompt to improve names and terms; vocabulary words are then rewritten in their exact spelling (`vocabulary.rs`).
- **Two sources**: the microphone ("You") and the call audio ("Others"), captured natively from the system output or from a loopback device.
- **Upload a recording**: instead of recording live, *Upload audio* transcribes an existing file (MP3, M4A/AAC, WAV, FLAC, OGG Vorbis, AIFF, CAF, or the audio track of an MP4/MOV video) with the same pipeline, appending to the note's transcript. The file is read in place, never copied. Opus is not supported.
- **AI notes**: the model (streaming) enriches your notes following the template you chose. AI notes stay editable.
- **Templates**: General, 1:1, Standup, Interview, Client, plus your own. A template holds the instructions for the AI notes and, optionally, starting notes (an agenda, section headings, a checklist) written with the same editor: they fill the note when you pick the template on a note that is still empty. **Set up with AI** writes a template from a description in your own words; you review it and save.
- **Home**: one card with what you need right now. In the 45 minutes before a meeting and while it runs, the event with the note worth rereading (the last one of the same calendar series, else one with the same title, else a note from the last 30 days that shares a telling word in its title), why it was picked, and its open actions, which you can tick there; "Not related" removes a wrong link for good. Right after a meeting, "Generate AI notes"; with nothing close, the last note you changed. Below, the schedule: a series where you took notes at most once in its last five occurrences shrinks to a small line and never takes the card. On the right (or below, in a narrow window) the open actions of the last 30 days, which you can tick there: first the ones that start with your name, then the ones from the last three notes that have any. Simple rules on your calendar and the text of your notes, worked out on your Mac: no model, no usage tracking.
- **Calendar**: one or more iCal URLs (Google, Outlook), set up once in Settings; each vault chooses which ones it shows (in Settings → Calendar or from the home screen), recurring events with RRULE, EXDATE and overrides, a notification before the start, one click to open a note for the event.
- **AI assistant**: one field under each note, opened and closed with ✦. Paste messy text and it comes back as tidy notes (grammar, headings, lists, bold, action items); ask for a table or a checklist, or select text to rework it, and the result goes straight into the note, undoable. You can dictate to it with the microphone. Ask a question and the answer stays in the conversation, ready to add to the note. The transcript and AI notes go along only while **Meeting transcript** is on (the default when there is one). The conversation is saved and synced.
- **Dictation into the note**: ⇧⌘D (or `/` → Dictate into the note) writes at the cursor while you speak, one sentence at every pause, transcribed on your Mac; a blinking dot at the bottom shows it is listening and stops it.
- **Chat**: ask across all your notes (SQLite FTS5 full-text search finds the relevant notes, answers cite title and date). **Save as note** under an answer turns it into a new note; an answer given after the conversation read a hardened note becomes a hardened note.
- **Tags and participants**: tag notes (search results in the sidebar show up to two per note) and edit who took part. Granello keeps a people directory and autocompletes from it and from the names in your calendar; a note that overlaps a calendar event offers to import its attendees.
- **Sidebar**: coming up (except on the Home screen, which has the schedule), pinned notes, then the notes by last change, most recent first: Today and Yesterday (time, ✦, people, tags; italics: notes not enhanced yet), This week and Last week (one line per note, the first four and then "N more"), and "All notes" to open the Library.
- **AI assistants (MCP, off by default)**: turn on "Let AI assistants read your notes" in Settings → Data and privacy and connect Claude Code, Claude Desktop, Cursor or another assistant that speaks MCP with `granello mcp` (the card shows the command to copy). It reads vaults, notes (in pages, filtered by project, tag, person, dates or last change), search, a note, its transcript, decisions/actions/quotes with stable ids, projects, tags and people, and how each editor block is written in Markdown (`get_slash_command`). A second switch, also off by default, lets it create notes (tagged `ai/<assistant>`), add text to a note and tick or reassign actions; it never deletes anything or touches transcripts, privacy or protected notes, and an open note updates by itself. It reads the files on your Mac with Granello open or closed, and reads every vault unless you name one or start it with `--vault`. Hardened notes, notes with parts to review and hardened vaults never reach it, and a search does not reveal what they contain.
- **Search** in the sidebar across titles, tags, participants, notes, AI notes and transcripts.
- **Shortcuts**: ⌘N new notes, ⌘K search, ⌘, settings. In a note, ⌘F opens find and replace: matches are highlighted, Enter and Shift Enter move between them, and "All" replaces every match with a single undo. It searches the note's text; blocks made of data (polls, kanban, quotes…) are left out.
- **English and Italian**: the interface follows your Mac's language and can be changed in Settings → Profile.

## AI models

AI notes and chat can use different models, even from different providers (Settings → AI models). Two protocols cover everything:

| Provider type | Used for |
|---|---|
| Anthropic | Claude (the default provider, always present) |
| OpenAI-compatible | LM Studio (`http://localhost:1234/v1`), Ollama (`http://localhost:11434/v1`), OpenAI, OpenRouter, Granello Cloud (dambox's service, by invitation for now) and any server exposing `/chat/completions` |

- The model list is read from the server (`/models`); "Test" checks that the provider responds.
- Each provider has its own API key in the Keychain; local servers usually don't need one.
- **Context of local models**: an hour of recording is tens of thousands of tokens, and local servers silently truncate what doesn't fit (Ollama starts with a small context). If you enter the provider's context size, Granello estimates the request size and stops with a clear error instead of producing notes from half a transcript.
- The reasoning of local "thinking" models (`<think>…</think>`) is stripped from the answer.
- With a local provider for both notes and chat, nothing leaves your Mac.

## Languages

The interface is available in English and Italian. On first launch it follows the system language (Italian if the Mac is set to Italian, English otherwise); Settings → Profile lets you pin a language, and the change applies immediately. Errors, notifications, built-in templates and date/time formats follow the same language. The *spoken language* (used for transcription and for the AI notes) is a separate setting.

In the frontend Italian is the source language: `t("Testo italiano")` looks up the translation in `src/i18n/en.ts`. `pnpm check` fails if a string has no English translation. In the backend every message carries both versions: `tr("italiano", "english")`, and `trf!` for messages with parameters.

## Reliability

- **No lost recordings**: if you quit while recording, capture stops and the audio already recorded is transcribed before the app exits (up to 2 minutes). After a crash, notes left "recording" are closed and reindexed on the next launch.
- **Audio device unplugged** (e.g. AirPods): the session ends cleanly with a warning and keeps what was recorded. If the microphone gives no signal at all for 8 seconds, a permissions hint appears.
- **AI models**: automatic retry on transient errors (429, 5xx, overload, network), cancellable generation, truncated or interrupted answers reported instead of silently saved. A failed regeneration leaves the existing AI notes untouched. In chat about a single note with Claude, the context is prompt-cached.
- **Database**: versioned migrations (`PRAGMA user_version`), transactional writes, WAL. A database created by a newer version is not opened.
- **Model downloads**: partial files removed on error, size and format checks, models deletable from Settings.
- **Single instance**: opening the app a second time brings the existing window to the front.
- **Logs** in `~/Library/Logs/ch.dambox.granello/Granello.log` (rotated). They contain no notes, transcripts, API keys or the calendar URL.

## Privacy

Audio is never saved: it is transcribed locally and discarded. There are two exceptions, both off by default: saving recordings, which keeps the audio of every recording in a folder on your Mac (never uploaded), and online transcription, which keeps a recording's audio in the data folder (`audio/`) until you choose to upload it to Gladia (or delete it), then deletes it. Notes and transcripts stay in the local database. Only text (notes and transcript) is sent to the AI provider you chose, when you generate AI notes or use the chat; with a local provider nothing leaves your Mac. API keys live in the Keychain (development builds started with `pnpm tauri dev` keep them in private files in the data folder instead, because an unsigned build would ask for the Keychain password at every launch); the iCal URLs live in the local database. Pasted images and attached files are copied into the app's data folder (`attachments/`) and removed when the last note that uses them is deleted. A link preview asks the linked page for its title once, when you create it; images from the Internet are never loaded. Embedded content (YouTube, Vimeo, Loom, Figma, maps) is loaded only when you press *Load* on it, and only from those services.

## Architecture

```
src-tauri/src
├── lib.rs         setup, state, logging, single instance, clean exit, calendar watcher + notifications
├── commands.rs    Tauri commands (meetings, recording, AI, templates, settings, models, calendar)
├── audio.rs       cpal capture (audio thread) + pause-based Chunker + transcription thread
├── decode.rs      decoding of uploaded audio files (symphonia) into mono blocks
├── transcribe.rs  whisper-rs, model catalog, resampling, hallucination filter
├── mcp.rs         `granello mcp`: MCP server over stdio for AI assistants (no Tauri; reads read-only, writes only with the setting on)
├── note_syntax.rs the Markdown of every editor block, for assistants (`get_slash_command`)
├── llm.rs         streaming from AI models (Anthropic and OpenAI-compatible): retry, cancellation, prompt caching
├── prompts.rs     enhance/chat prompts and built-in templates
├── calendar.rs    iCal parser + recurrence expansion
├── db.rs          SQLite (bundled rusqlite) + FTS5, versioned migrations, crash recovery
├── secrets.rs     provider API keys in the macOS Keychain
└── i18n.rs        language of backend texts (Italian / English)
src/               React + TypeScript (Vite)
├── editor/        the note editor, assembled from plugins
└── i18n/          interface translations
```

### Plugin-based editor

The editor (`src/editor`) is a TipTap shell that knows nothing about individual features: it gets them from a list of plugins. A plugin can contribute TipTap extensions, commands for the `/` menu and buttons for the toolbar shown on selected text.

```ts
// src/editor/plugins/example.ts
import { t } from "../../i18n";
import type { EditorPlugin } from "../types";

export const example: EditorPlugin = {
  name: "example",
  extensions: () => [/* TipTap nodes, marks or shortcuts */],
  commands: [
    {
      id: "risk",
      get title() {
        return t("Rischio"); // Italian source text; add the English one to src/i18n/en.ts
      },
      icon: "!",
      get group() {
        return t("Note");
      },
      keywords: ["rischio", "risk"],
      run: (e) => e.chain().focus().insertContent(t("**Rischio:** ")).run(),
    },
  ],
  toolbar: [/* buttons, optionally with their own panel (see plugins/links.tsx) */],
};
```

To enable it, add it to `defaultPlugins` in `src/editor/index.ts`, or pass your own list to `<NoteEditor plugins={...} />`. A plugin with the same `name` as an existing one replaces it. Built-in plugins: `base`, `formatting`, `headings`, `lists`, `tasks`, `blocks`, `links`, `snippets`.

Data lives in `~/Library/Application Support/ch.dambox.granello/` (the `granello.sqlite` database, models in `models/`).

## Getting started

Requirements: macOS 13+, stable Rust, Node 20+, pnpm, Xcode Command Line Tools, `cmake` (`brew install cmake`).

```bash
pnpm install
pnpm tauri dev          # development
pnpm dev:secrets        # development, with the Claude key injected by envsec (no Keychain prompt)
pnpm tauri build        # .app and .dmg in src-tauri/target/release/bundle
```

Recordings are compressed and trimmed by ffmpeg. Release builds include a reduced LGPL build (audio only, about 3 MB) as a Tauri sidecar: `scripts/build-ffmpeg.sh` compiles it into `src-tauri/binaries/` and `src-tauri/tauri.ffmpeg.conf.json` adds it to the bundle with its license. Development builds use the ffmpeg on the `PATH` or from Homebrew.

```bash
scripts/build-ffmpeg.sh
pnpm tauri build --config src-tauri/tauri.ffmpeg.conf.json
```

Checks before a release:

```bash
pnpm check              # tsc + oxlint + oxfmt + translations + clippy (warnings are errors) + cargo test
pnpm fmt                # format the frontend with oxfmt
```

The interface also runs in the browser, without the Tauri backend, on the demo data (generated from the real database by `cargo test --lib preview_fixtures -- --ignored`):

```bash
pnpm preview            # http://localhost:1430/preview.html?lang=it (or lang=en)
pnpm screenshots        # showcase images in shots/<lang>/*.webp, 1440×900, Ayu Mirage theme (THEME=<id> for another)
pnpm screenshots commands  # only the / command images for the docs (docs/src/assets/shots/<lang>/commands)
```

### Distribution

`pnpm tauri build` produces an **unsigned** app: Gatekeeper blocks it on another Mac. Releases are signed with the *Developer ID Application: dambox Sagl (CLFTJ6F63K)* certificate, with the hardened runtime, and notarized by Apple: `release.yml` passes the certificate and an App Store Connect API key to Tauri (`APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_PATH`), which signs ffmpeg and the app, notarizes the app and staples it; the workflow then notarizes and staples the DMG and checks it with `stapler validate` and `spctl` before the release. The secrets are listed at the top of `release.yml`; `scripts/ci/sync-signing-secrets.sh` uploads them from envsec (context `apple`), with a `.p12` that holds only the Developer ID identity. To sign a local build, set `APPLE_SIGNING_IDENTITY` (and `APPLE_API_KEY`, `APPLE_API_ISSUER` to notarize it too). The entitlements (microphone, outgoing network, contacts) are in `src-tauri/entitlements.plist`.

### Releases and updates

Set the same `version` in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, commit, then push a tag `vX.Y.Z`. `.github/workflows/release.yml` runs the checks, builds the DMG for Apple Silicon, signs the update packages and creates a **draft** release with `latest.json`. Installed apps check `releases/latest/download/latest.json` at startup, which only sees published releases: nothing updates until the draft is published. Before installing, the app asks; it restarts only if it is not recording.

Publishing a release also runs `.github/workflows/homebrew.yml`, which writes the cask (`scripts/homebrew-cask.sh`, the DMG with its SHA-256) to `davidnussio/homebrew-tap`, so `brew install --cask davidnussio/tap/granello` installs it. It needs the `HOMEBREW_TAP_TOKEN` secret; for an already published tag, run it by hand from Actions.

The update packages are signed with a minisign key: the public key is in `tauri.conf.json`, the private key and its password are the GitHub secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Losing the private key means installed apps can no longer update.

First launch (the Home screen shows what's missing):

1. **Settings → AI models**: paste your Claude API key (it goes to the Keychain; alternatively export `ANTHROPIC_API_KEY` or `CLAUDE_API_KEY`; with the key in the environment the Keychain is never read), or add a local provider such as LM Studio or Ollama.
2. **Settings → Transcription**: download `large-v3-turbo-q5_0` (547 MB, recommended on Apple Silicon) or `base` for a quick try.
3. **Settings → Calendar**: add a calendar and paste its secret iCal address. You can add more than one.
4. The first time you press Record, macOS asks for microphone permission.

## Other participants' audio

Choose **System audio** as "Other participants' audio" (in Settings or next to the Record button): Granello records what the computer plays (Teams, Zoom, Meet…) with a Core Audio process tap, with nothing to install. It needs macOS 14.6 or later; the first time, macOS asks for permission to record system audio (*System Settings → Privacy & Security → Screen & System Audio Recording*). If the audio output changes during the call (headphones connected), the capture follows it.

Do not pick *Microsoft Teams Audio*: it is the virtual device Teams uses to share computer sound and it does not carry the voices of the call.

On older systems, or when the output device is also an input, use a loopback device:

1. `brew install blackhole-2ch`
2. In *Audio MIDI Setup* create a **multi-output device** with your headphones + BlackHole 2ch.
3. Set that device as the system output (or the Teams/Zoom output).
4. In Granello choose *BlackHole 2ch* as "Other participants' audio".

Use headphones: without echo cancellation the microphone also picks up the others and the transcript is duplicated.

## Next steps

- Echo cancellation between the microphone and system audio.
- Google Calendar OAuth instead of the iCal URL.
- Export to Notion / Google Docs, sharing notes.
- From 0.2.7 releases are signed with a Developer ID certificate, so the Keychain's "Always Allow" survives updates. Reconsider whether the in-memory cache of API keys (`secrets.rs`, read once per launch) is still needed.
- Optionally saving audio to re-transcribe with a better model.

## Tests

```bash
cd src-tauri && cargo test
```

They cover audio chunking, resampling, the hallucination filter, the iCal parser with recurrences, streaming/retry/cancellation for AI models (including against a simulated OpenAI-compatible server), settings validation, the database, migrations, crash recovery and search.

## License

[MIT](LICENSE). Release packages include [FFmpeg](https://ffmpeg.org), licensed under the LGPL 2.1 or later; its license, version and build options are in `ffmpeg-LICENSE.txt` inside the app.
