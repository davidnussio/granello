# Certification

The requirements every Granello version must meet before it is released. Each one has
an id, and each one is checked automatically: a failed check blocks the release.

```bash
pnpm certify
```

It runs the configuration checks (`scripts/certify.mjs`) and the Rust tests that span
several modules (`src-tauri/src/certification.rs`). `pnpm check` runs the configuration
checks too, and every Rust test. The tests listed below by module live next to the code
they check.

A new promise to users (in the README, the docs or the interface) gets a requirement here,
with its check, in the same change.

## Identity and release

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-REL-01 | The identifier stays `ch.dambox.granello`: data folder, logs, keychain entries and updates depend on it. | `certify.mjs` |
| C-REL-02 | The version is the same in `package.json`, `Cargo.toml`, `Cargo.lock` and `tauri.conf.json`. | `certify.mjs` |
| C-REL-03 | Updates are signed (the updater has its public key) and come only from this repository's GitHub releases. | `certify.mjs` |
| C-REL-04 | CI creates the release as a draft: publishing it is David's decision. | `certify.mjs` |
| C-REL-05 | No secrets in tracked files: updater private key, PEM keys, API keys, signing keys. | `certify.mjs` |
| C-REL-06 | Releases are signed with the Developer ID of dambox Sagl, with the hardened runtime (ffmpeg too), and notarized by Apple: CI checks the DMG with `stapler validate` and `spctl` before creating the release, and neither the Homebrew cask nor the docs strip the quarantine. | `certify.mjs` |

## macOS and sandbox

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-MAC-01 | macOS shows why the app asks for the microphone, the call audio and the contacts. | `certify.mjs` |
| C-MAC-02 | The minimum macOS version is the one the docs promise, in both languages. | `certify.mjs` |
| C-SEC-01 | Entitlements are exactly microphone, outgoing network and contacts. | `certify.mjs` |
| C-SEC-02 | The interface has only the expected Tauri permissions (no file system, no shell). | `certify.mjs` |
| C-SEC-03 | The CSP allows no external scripts, no `unsafe-eval`, and no network from the interface: every request goes through the Rust backend. | `certify.mjs` |
| C-SEC-04 | Attachments never leave the attachments folder. | `attachments::never_leaves_the_attachments_folder` |
| C-SEC-05 | API key files are readable only by the user, and one per provider. | `secrets::key_files_are_private_and_removable`, `secrets::accounts_are_per_provider` |
| C-SEC-06 | Connecting Granello Cloud listens only on this computer, accepts only the answer to its own request, keeps the PKCE secret out of the browser, and never moves AI notes or the chat away from a model that works. | `cloud::only_the_expected_answer_counts`, `cloud::a_confirmed_connection_brings_the_key_and_the_settings`, `cloud::connecting_never_moves_notes_away_from_a_model_that_works` |

## Privacy

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-PRIV-01 | A hardened meeting, or one with parts still to review, never reaches an online model. With a local model configured it goes there; otherwise the feature is unavailable. | `certification::c_priv_01_…` |
| C-PRIV-02 | Logs and error messages never contain notes, transcripts, titles, API keys or calendar URLs, even when something fails. | `certification::c_priv_02_…` |
| C-PRIV-03 | No log line formats a variable that holds content, keys or addresses. | `certify.mjs` |
| C-PRIV-04 | Only servers on this Mac count as local models. | `commands::only_servers_on_this_mac_are_local` |
| C-PRIV-05 | Redaction is permanent, and parts to review are counted. | `db::redaction_is_permanent_and_reviews_are_counted` |
| C-PRIV-06 | A vault's minimum privacy raises every meeting in it. | `db::a_vault_can_raise_the_privacy_of_its_meetings`, `vaults::a_vault_keeps_its_own_meetings_and_minimum_privacy` |
| C-PRIV-07 | Hardened meetings, the attachments of their notes, the chats that read them, and the people who appear only in hardened notes (and in no group) never reach the sync folder. | `sync::hardened_meetings_stay_on_the_mac`, `sync::people_only_in_hardened_notes_stay_until_they_appear_elsewhere`, `sync::attachments_travel_except_those_of_hardened_notes`, `sync::chats_travel_except_those_that_read_hardened_notes` |
| C-PRIV-09 | The Mac's contacts are read only after the user turns them on (off by default), only to suggest participants and fill missing emails, and never copied whole into Granello. | `certify.mjs`, `contacts::contacts_stay_off_until_the_user_turns_them_on` |
| C-PRIV-08 | Audio reaches Gladia only when the user presses *Refine online*: never automatically when a meeting ends. | `certify.mjs` |
| C-PRIV-10 | A model gets a note's groups as name, kind and size (counting the groups inside), never their members. | `prompts::prompts_carry_groups_but_never_their_members` |
| C-PRIV-11 | A note hardened on this Mac does not change through sync (not even its privacy), and a vault whose minimum privacy becomes hardened stops syncing. | `sync::a_note_hardened_here_does_not_change_from_outside_and_leaves_whole_when_opened` |
| C-PRIV-12 | The AI assistant of a note sends the transcript and the AI notes only while **Meeting transcript** is on (on by default when there is a transcript, and visible next to the field); with it off the model gets only the notes and the meeting's title, date, participants, groups (by name) and vocabulary. | `prompts::write_sends_transcript_only_when_added` |
| C-PRIV-13 | A recording starts by itself only in a note where the user pressed *Record at …*, only on the Mac where they pressed it (the schedule never travels with sync), never stops a recording already in progress, and never starts more than 5 minutes after the meeting's start. | `sync::scheduled_recordings_stay_on_the_mac`, `schedule::never_stops_another_recording`, `schedule::too_late_is_missed` |
| C-PRIV-14 | A chat answer saved as a note becomes a hardened note when the conversation had read a hardened note before that answer; otherwise it takes the vault's minimum privacy. | `commands::a_chat_answer_becomes_a_note_with_the_privacy_of_what_it_read` |

## Data

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-DATA-01 | A database from any released schema opens and reaches the latest one with no integrity errors. A database from a newer version is not opened and stays as it is: Granello says so in a window and quits, instead of closing without a message. | `certification::c_data_01_…`, `certify.mjs` |
| C-DATA-02 | Migrations are versioned and run once; earlier data survives them. | `db::migrations_are_versioned_and_idempotent` and the other `db::…_on_migration` tests |
| C-DATA-03 | Meetings left recording after a crash are closed and reindexed. | `db::recovers_meetings_left_recording` |
| C-DATA-04 | Sample data is valid in both languages, every meeting is tagged `#faker`, and removing it never touches real meetings. | `demo::shipped_demo_data_is_valid`, `db::demo_data_comes_and_goes_without_touching_real_meetings` |
| C-DATA-05 | An import only reads the source folder: nothing in an Obsidian vault is written, moved or deleted, and a second import skips what is already there. | `obsidian::copies_files_and_never_touches_the_vault` |
| C-DATA-06 | Undoing an import removes only what it created: its notes, its files and the projects it created that are left empty. | `db::saves_and_undoes_an_import` |

## Vaults

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-VAULT-01 | A long job (online refinement, AI, recordings) keeps the vault busy, and never writes into another vault if the vault changes anyway. | `certification::c_vault_01_…` |
| C-VAULT-02 | A vault shows only its own meetings; one that cannot be reached falls back to the main vault without being forgotten. | `vaults::a_vault_keeps_its_own_meetings_and_minimum_privacy` |
| C-VAULT-03 | A sync folder belongs to one vault. | `sync::a_folder_belongs_to_one_vault` |
| C-VAULT-06 | Sync never loses changes: a log file is never written twice, turning sync on again reads the other Macs first, a new folder starts its log from one, group members changed on two Macs are merged, and rows left by a rewritten log are removed only on the Mac that has them, never when a device folder has no files. | `sync::a_log_file_is_never_written_twice`, `sync::turning_sync_on_again_reads_first_and_does_not_cover_newer_changes`, `sync::a_new_folder_starts_its_log_from_one`, `sync::group_members_changed_on_two_macs_are_merged`, `sync::rows_of_a_log_file_written_again_leave_the_other_mac`, `sync::a_device_folder_without_files_removes_nothing` |
| C-VAULT-04 | A vault is open on one computer at a time: another computer sees who has it and opens it only with "Open anyway", and closing the vault frees it. | `vaults::a_vault_is_open_on_one_computer_at_a_time`, `vaults::a_vault_keeps_its_own_meetings_and_minimum_privacy` |
| C-VAULT-05 | A vault's identity and minimum privacy are written in the vault: adding it again, on this or another computer, can raise its minimum but never lower it. | `vaults::identity_and_minimum_privacy_travel_with_the_vault` |

## AI assistants (MCP)

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-MCP-01 | `granello mcp` returns nothing until the user turns it on in Settings → Data and privacy (off by default), and stops answering as soon as it is turned off. | `mcp::stays_off_until_the_user_turns_it_on` |
| C-MCP-02 | The MCP server reads databases read-only, takes no vault for this computer, does not migrate an older database and starts without the app. Its only tools that write are `create_note`, `append_to_note` and `update_item`, marked as such; none of them deletes anything or touches transcripts, recordings, privacy or settings. | `mcp::only_reads`, `mcp::speaks_the_protocol`, `certify.mjs` |
| C-MCP-03 | Hardened notes, notes with parts still to review and the notes of a hardened vault never appear in an MCP answer: not their text, their title or their id, and a search does not tell what they contain. | `mcp::protected_notes_never_leave` |
| C-MCP-05 | The MCP server writes only while the user has also turned on writing in Settings → Data and privacy (off by default), and stops as soon as it is turned off. It writes only notes it can read: a hardened note, one with parts to review, or a hardened vault is never changed. What it writes goes through the app's own functions: the note is searchable, synced, gets the vault's minimum privacy, and a new note is tagged `ai/<client>`. | `mcp::writes_only_when_allowed`, `mcp::protected_notes_are_never_written`, `certify.mjs` |
| C-MCP-04 | With no instruction the MCP server reads every vault; a request can name one, and `--vault` limits a connection to one whatever the assistant asks. A vault that cannot be read is named, with the reason. | `mcp::reads_every_vault_or_the_one_asked_for` |

## Interface

| Id | Requirement | Checked by |
| --- | --- | --- |
| C-UI-01 | Every interface text has its English translation, and the dictionary has no unused entries. | `scripts/check-i18n.mjs` |
| C-DOC-01 | Every documentation page exists in English and in Italian. | `certify.mjs` |
| C-UI-02 | Appearance follows the system by default. A named palette can be created, edited and selected again after reopening Granello. | Preview check: create a theme from Ink, enter a hex color, save, reload and edit it. Switch back to Same as system and verify both system appearances. |
| C-UI-03 | AI theme generation sends the description and current colors to the notes model. A proposal fills the editor only after all twelve colors validate and takes effect when saved. | `prompts::tests::theme_proposal_requires_a_complete_hex_palette`; preview check: generate, edit, cancel or save the palette. |
| C-UI-04 | Accent and recording controls use their palette label colors. Older palettes gain contrasting labels. | Preview check: open a ten-color theme with yellow accent, verify dark button text, change its label color and reload. |
| C-UI-05 | Appearance lists the bundled terminal and editor palettes alphabetically in a searchable gallery with individual palette previews. They can be selected offline and copied into a custom theme. | Preview check: filter by name, compare previews, select a preset, reload, then create a theme and compare its starting colors. |
