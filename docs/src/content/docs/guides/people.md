---
title: People
description: "The people in your notes and their groups: teams, departments, clients, the whole company. Fix a name everywhere, merge duplicates, import a vCard file and use your Mac's contacts."
---

**People**, in the sidebar, lists everyone who appears as a participant in your notes, and the groups they belong to. Granello suggests them when you add participants to a note, and adds new ones on its own.

![The People page with a team open](../../../assets/shots/en/people.webp)

## Groups

A group brings people together: a team, a department, a client, the whole company. Groups sit inside other groups, like projects (`Whole company › Mobile team`), and the column on the left shows them as a tree, with **All people** and **No group** above them. Pick a group to see its members. Whoever is in a group inside another is in that one too: a group lists the people of the groups inside it, a person shows the whole path (`Whole company › Mobile team`), and removing someone from a group removes them from the groups inside it as well. The arrow next to a group closes its branch (← and → do it from the keyboard, ↑↓ move between groups), and with many groups a field above the tree finds one.

**+ New group** asks for a name, the group that contains it, a color and how the group enters a note:

- **Team**: adding it to a note also adds its members as attendees, one by one. Untick anyone who wasn't there. Good for a standup, a project team, a committee.
- **Audience**: the note shows a single chip and nobody is added. Tick only who spoke or should be named. Good for the whole company or a department, where listing everyone would bury the note.

New groups with more than 15 people start as an audience; you can change it in **Edit…**, where you can also add the group's **mailing list** (`all@company.com`): a calendar invitation sent to that address is an invitation to the group.

To fill a group, open it and type in the search field: below it Granello offers the people who match and, if the name is new, adds it as a new person (Return adds the only suggestion). To add many at once, press **+ Add people** at the top (or paste straight into the same field) and paste a list: one person per line, with the email if you have it (`Name <email>`, or name and email in two spreadsheet columns). The recipients copied from an email work too, even all on one line as Outlook copies them (`Rossi Mario <mario.rossi@…>; Bianchi Paolo <…>`): to bring in a mailing list, expand it in the recipients field first. Commas as Mail and Gmail copy them, an email next to the name or in brackets, and a header row are fine too. **+ Add people** lists everyone it found, with the email and whether they are already in your list or new; Granello recognises them by email, name or another name. Deleting a group asks for confirmation and leaves the notes and the people as they are.

## Groups in a note

Below a note's title, **+ Group** adds a group. Click the group's chip to see its members and tick who was there; × removes the group and, when some of its members are attendees, asks on a row of its own whether to remove them too (**Remove the group and N attendees**, **Remove only the group** or **Cancel**); people who are also in another of the note's groups stay. When all the members of a team are already attendees, Granello suggests the team next to the chips.

A team's members don't get a chip each: the group's chip stands for them and shows when someone is missing (`Mobile team 3/4`). They are still attendees of the note, for the transcript, your people and search. Only attendees outside the note's teams have a chip of their own; after the first eight, **+N more** shows the rest (whoever spoke in the transcript comes first). With more than 15 attendees the row becomes a one-line summary (**41 participants · Mobile team 38/40 · …**): click it to open it, **Collapse** closes it again.

Someone was there who isn't in the group? The chip's panel lists the note's attendees who are not members (**+ Name** adds them), and has a field to add anyone else, with suggestions from your people. When an attendee is in no group at all, like a new colleague, Granello suggests adding them to the note's team (**+ Name in “Team”?**); the × next to it stops suggesting that person for that group. The group's notes are listed in the [Library](/guides/library/), under **Groups**.

From the calendar: when the event invited a group's mailing list, the note offers that group (**+ Whole company from “All-hands”**); mailing lists and meeting rooms are never imported as attendees. An event with more than 15 invitees offers the group that already holds almost all of them, or **Group with the N invitees…** to create one, instead of adding everyone one by one. A note holds up to 100 attendees: adding a bigger team says how many were left out; for a group that size choose **Audience**.

While recording a meeting with an audience group, the **who is speaking** row also offers **Audience (Whole company)**, for the questions from the floor; **Who's speaking…** offers it too.

**Since last time**: in a note with a group, a line under the title shows the previous note of the same group, with its decisions and the actions still open, and the open actions assigned to the group in other notes. Click it to open the list; click an item to open its note.

To assign an action to a whole group, mention it: typing `@` also offers the groups (`- [ ] @[Mobile team] beta release`). Renaming the group updates its mentions. In the People page, a group's header shows how many actions are still open in its notes (and in those of the groups inside it), and opens them in the Library. It also says when the group last met, how often it usually meets, and *not met for N weeks* when much more time than usual has gone by.

AI notes and the chat receive the group's name, kind and size (*Whole company (audience, 124 people)*), never the list of its members.

## The list

Every row is the same height: name, email, role, groups, number of notes and the date of the last one. In a narrow window the role sits next to the name. A `≈` next to a name means the person has other names (in the tooltip). Click a column heading to sort by it, and again to reverse the order. Click the number of notes to open them in the [Library](/guides/library/). The Groups column shows each person's innermost groups with their path (`Whole company › Mobile team`); with a group open, only the groups outside it.

A group chip has a × that appears on hover: it takes the person out of that group without opening it. Taking people out of a group, from here, the toolbar or their card, and moving them show **Undo** for a few seconds. If someone is in more groups than fit, the row shows the first ones and `+N`, with the rest in the tooltip.

## Select several people

Click a row (or its checkbox) to select it; Shift-click selects everything in between, ⌘A the whole list, Esc clears the selection. The keyboard works too: ↑↓ move, Shift + ↑↓ extend or shrink the selection, Space selects the row, Return edits it.

With people selected, their toolbar appears below the search, which stays: you can keep searching and selecting. The actions apply only to the selected people you can see.

- **Group…**: add them to a group or to a new one; with a group open, move them to another group or take them out.
- **Merge**, with exactly two selected: the one with fewer notes merges into the other (you can still change who stays).
- **Remove** takes them out of the list and their groups, after a confirmation; the notes stay as they are.

## Fix a name

Double-click a name, an email or a role (or Return on the selected row) to edit it in place. Return saves and moves to the same field on the next row, Shift + Return to the row above, Esc cancels: filling in forty emails is forty lines of typing, not forty dialogs. The new name reaches every note: the participants, the @mentions in notes and AI notes, who said what in transcript quotes, and the groups. A name that already belongs to someone else is not taken: merge the two instead.

✎ opens all of a person's details: name, email, role and **other names** (a nickname, an initial, how the calendar writes them). Written that way among the attendees, or arriving that way from the calendar or with their email, Granello recognises the person: “E. Rossi” becomes Elena Rossi. Renaming someone keeps the old name among the other names. The card also lists the latest notes the person is in and the open actions assigned to them (`@[Name]`), and its group chips have a × to take them out of a group.

## Two people with the same name

Granello recognises a person by email first, then by name. Someone with the same name as a person in your list but a different email is another person: they come in as *Marco Rossi (2)*, which you can rename (*Marco Rossi (Sales)*). Calendar invitations, pasted lists and imports then find each of them by their email. Another name shared by two people (*M. Bianchi*) is not used to guess: it stays as written.

## Merge two people

The same person often ends up written in two ways ("Marco" and "Marco Bianchi"). Hover the one to remove, press ⇢ and choose who it really is. Its notes move to the other person, without duplicates, the other person takes the email and role if they had none, and the removed name becomes one of their other names.

Under **To tidy up**, on the left, **Possible duplicates** lists the pairs that look like the same person: same email, the same name written differently (“Rossi, Elena”), or with an initial (“E. Rossi”). **Merge into…** keeps the person with more notes, **The other way round** keeps the other one, **Two different people** stops suggesting the pair. **No notes** lists the people in no note, to remove the ones you don't need. **Suggested groups** lists the same people (from 3 to 15) who met in at least three notes without a group, and the invitees of a recurring calendar event: **Create the group…** makes it, and the group also joins the notes where they met; **Not needed** stops suggesting it. These choices are kept in the vault, so they hold on your other Macs too.

Removing someone (×, then confirm) takes them out of the list and of their groups: the notes stay as they are.

## Import from a file

**Import vCard or CSV…** reads a `.vcf` file exported from Contacts, Google Contacts or Outlook, or a CSV list (comma, semicolon or tab). In a CSV, a header row in English or Italian names the columns: name (or first and last name), email, role and group. A group written `Company/Sales` goes inside `Company`; several groups in one cell are separated by `|`. A path keeps its place: when a `Sales` group already exists elsewhere, `Clients/Sales` creates `Sales (Clients)` inside `Clients`. From a vCard, Granello also reads the role (*TITLE*) and the groups (*CATEGORIES*, the labels of Google and Contacts). Groups that don't exist yet are created, and people join them. Granello shows who is in it, and you choose who to add: people already in the list are unticked and get the email and role, if they had none. With a group open, the people you add can join it too. Nothing is added until you press **Add**.

**Settings → People → Export as CSV…** saves the list and the groups in the same format, ready to import again or to open in a spreadsheet.

## Your Mac's contacts

In **Settings → People**, turn on **Suggest people from your contacts** and, the first time, macOS asks for permission. From then on, while you type a participant, Granello also suggests names from your contacts and takes their email. **Fill missing emails** looks up, in your contacts, the people in the list who have no email yet.

Granello reads only the names you search for: your contacts are not copied, and they stay on your Mac. The option is off by default. To stop it, turn it off there or remove the permission in *System Settings → Privacy & Security → Contacts*.
