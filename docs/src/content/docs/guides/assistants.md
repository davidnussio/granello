---
title: Connect an AI assistant (MCP)
description: Let Claude, Cursor or another assistant that speaks MCP read your Granello notes. Read-only, off by default, and hardened notes never reach it.
---

Granello can let an AI assistant you already use (Claude Code, Claude Desktop, Cursor and others that speak [MCP](https://modelcontextprotocol.io)) read your notes, so you can ask it "what did we decide with Nord last month?" or "list my open actions" from there. The assistant starts a small program, `granello mcp`, that reads the notes on your Mac and answers its requests.

- **Off by default.** Until you turn it on, the program answers nothing.
- **Read-only.** It cannot create, change or delete a note, and it never records.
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
| `list_vaults` | Your vaults, with how many notes can be read |
| `list_notes` | Notes, newest first, filtered by vault, project, tag, person or dates |
| `search_notes` | Full-text search across titles, notes, AI notes, transcripts, tags and participants |
| `get_note` | One note as Markdown, with the AI notes |
| `get_transcript` | A note's transcript, with who spoke and the minute, whole or between two minutes |
| `list_items` | Decisions, action items (open or done) and quotes across notes |

## If it does not work

- **"Access for AI assistants is off"**: turn the option on in Settings → Data and privacy.
- **"The data comes from an earlier version of Granello"**: open Granello once after updating it, then ask again.
- **The assistant cannot find `granello`**: use the full path shown in the card as the command.
- **A vault is missing**: the answer of `list_vaults` says why.
- **"The system does not let the app … read its folder"**: the vault is in a folder macOS protects (Documents, Desktop, iCloud Drive, an external disk). macOS decides this for the app you use the assistant from, not for Granello: allow that app in System Settings → Privacy & Security → Files and Folders. The main vault never needs this.
