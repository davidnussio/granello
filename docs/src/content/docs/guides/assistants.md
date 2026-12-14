---
title: Connect an AI assistant (MCP)
description: Let Claude, Cursor or another assistant that speaks MCP read your Granello notes, and write some if you want. Off by default, and hardened notes never reach it.
---

Granello can let an AI assistant you already use (Claude Code, Claude Desktop, Cursor and others that speak [MCP](https://modelcontextprotocol.io)) read your notes, so you can ask it "what did we decide with Nord last month?" or "list this week's open actions of the Nord project" from there. If you allow it, it can also write: create a note, add a point to your daily note, tick an action. The assistant starts a small program, `granello mcp`, that reads the notes on your Mac and answers its requests.

- **Off by default.** Until you turn it on, the program answers nothing.
- **Read-only by default.** It writes only if you also turn on writing, and even then it deletes nothing and never records. See [let it write](#let-it-write).
- **No network of its own.** It reads the files on your Mac. It works with Granello open or closed.
- **Hardened notes stay out.** See [what it can read](#what-it-can-read).

## Turn it on

1. Open **Settings → Data and privacy**.
2. Under **AI assistants (MCP)**, turn on **Let AI assistants read your notes**.
3. Copy what the card shows for your assistant.

For Claude Code, run the command in a terminal:

```bash
claude mcp add granello -- /Applications/Granello.app/Contents/MacOS/granello mcp
```

For Claude Desktop, Cursor and other assistants, add this to their MCP configuration file and restart them:

```json
{
  "mcpServers": {
    "granello": { "command": "/Applications/Granello.app/Contents/MacOS/granello", "args": ["mcp"] }
  }
}
```

The card shows the path of your own installation, so copy it from there.

Turning the option off stops the answers at once, without touching the assistant's configuration.

## What it can read

Your notes, the AI notes, the transcripts, and the decisions, action items and quotes written in the notes, with each note's date, project, participants, tags and group names.

It never gets:

- notes with [hardened privacy](/privacy/levels/), and the notes of a vault whose minimum privacy is hardened;
- notes with [parts still to review](/privacy/redaction/), until you have looked at them;
- text you redacted, which is deleted for good;
- audio, recordings, attachments, your settings, API keys and calendar addresses.

A protected note looks to the assistant like a note that does not exist. Answers only say how many notes of a vault stay on your Mac, never which ones, and a search gives the same answer whether a protected note contains the words or not.

Notes with **local audio** privacy can be read: that level keeps the audio on your Mac and lets the text go to an AI model.

:::caution
What the assistant reads goes to the AI model that assistant uses, which is not the one you chose in Granello. Granello cannot tell whether that model is online or local, so it treats every assistant as online.
:::

## Let it write

Below **Let AI assistants read your notes** there is a second switch, off by default: **Also let them create notes and update actions**. With it on, the assistant can:

- **create a note** (written, with no recording), with title, text, project, participants and tags. It goes into the main vault, or the one it names, and gets that vault's minimum privacy;
- **add text to a note** without rewriting it: at the end, or at the end of a section ("add to *Next steps*"), created if missing. Good for daily notes;
- **update an action**: tick it, open it again, assign it to another person or a group, or rewrite it, in place in its note.

Every note it creates is tagged `ai/` followed by the assistant's name (for example `ai/claude-code`): so you can tell its notes from yours, and the tag `ai` finds them all.

The assistant writes in Granello's Markdown: the `get_slash_command` tool explains the blocks of the `/` menu to it (assigned actions, decisions, callouts, tables, charts, polls, kanban boards, timelines, quotes…), so a note it writes has the same blocks as one you write.

It can never:

- delete a note, an action or anything else;
- touch transcripts, recordings, attachments, privacy or settings;
- write in a note it cannot read: hardened, with parts to review, or in a hardened vault;
- change decisions and quotes: those stay as written.

What it writes goes through the app's own functions: the note shows up in search and in the Library and, if the vault syncs, reaches your other computers. If the note is open in Granello while the assistant writes to it, it updates by itself within a couple of seconds.

Turning the switch off stops writing at once; reading stays as it was.

## Vaults

With no other instruction the assistant reads **every vault**, and each note says which vault it comes from. To use just one:

- ask for it in your question ("only in the Work vault"), or
- add `--vault` and the vault's name after `mcp`, so that connection reads only that vault whatever the assistant asks:

```bash
claude mcp add granello-work -- /Applications/Granello.app/Contents/MacOS/granello mcp --vault Work
```

A vault that cannot be read is named in the answer with the reason: its disk is not connected, it is open on another computer, or it is hardened.

## What the assistant can do

| Tool | What it does |
| --- | --- |
| `list_vaults` | Your vaults, with how many notes can be read, which one is the main vault and whether writing is on |
| `list_notes` | Notes, newest or last changed first, filtered by vault, project, tag, person, dates or changes since a moment, in pages |
| `search_notes` | Full-text search across titles, notes, AI notes, transcripts, tags and participants, in pages |
| `get_note` | One note as Markdown, with the AI notes, its last change and whether it was recorded |
| `get_transcript` | A note's transcript, with who spoke and the minute, whole or between two minutes |
| `list_items` | Decisions, action items (open or done) and quotes, each with a stable id and where it comes from (your notes or the AI notes), filtered by project, dates, note, assignee, in pages |
| `list_projects`, `list_tags`, `list_people` | Projects, tags, people and groups, with the exact names to use in filters and mentions |
| `get_slash_command` | How each block of the editor is written in Markdown |
| `create_note` | Creates a note (only with writing on) |
| `append_to_note` | Adds text to a note, at the end or in a section (only with writing on) |
| `update_item` | Ticks, reassigns or rewrites an action (only with writing on) |

An item's id stays the same until its text changes: ticking an action or writing elsewhere in the note does not change it.

## If it does not work

- **"Access for AI assistants is off"**: turn the option on in Settings → Data and privacy.
- **"Writing for AI assistants is off"**: also turn on **Also let them create notes and update actions**, in the same place.
- **"Item not found"**: the action's text changed, and its id with it. The assistant finds it again with `list_items`.
- **"The data comes from an earlier version of Granello"**: open Granello once after updating it, then ask again.
- **The assistant cannot find `granello`**: use the full path shown in the card as the command.
- **A vault is missing**: the answer of `list_vaults` says why.
- **"The system does not let the app … read its folder"**: the vault is in a folder macOS protects (Documents, Desktop, iCloud Drive, an external disk). macOS decides this for the app you use the assistant from, not for Granello: allow that app in System Settings → Privacy & Security → Files and Folders. The main vault never needs this.
