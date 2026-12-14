//! Come si scrive una nota di Granello in Markdown, per chi la scrive da fuori: il server MCP lo
//! dà con `get_slash_command`. Ogni voce è un comando del menu `/` dell'editor (o una sua
//! scorciatoia) con il Markdown che l'editor salva, lo stesso della tabella nel README: un
//! assistente che scrive così ottiene gli stessi blocchi di chi li inserisce a mano.
//!
//! Il testo è in inglese: lo legge il modello.

pub struct Block {
    /// L'id del comando nel menu `/` (`src/editor/plugins`), o della scorciatoia.
    pub id: &'static str,
    /// Il nome del blocco, come nella tabella del README.
    pub name: &'static str,
    /// Quando usarlo.
    pub use_for: &'static str,
    /// Il Markdown, con un esempio.
    pub markdown: &'static str,
}

pub const BLOCKS: &[Block] = &[
    Block {
        id: "heading",
        name: "Heading",
        use_for: "Sections of the note. Start at `##`: the note's title is separate.",
        markdown: "## Next steps\n### Details",
    },
    Block {
        id: "bullet-list",
        name: "List",
        use_for: "Plain points, bulleted or numbered, nested with two spaces.",
        markdown: "- First point\n  - Nested point\n1. Numbered",
    },
    Block {
        id: "task-list",
        name: "Action item",
        use_for: "Something to do. Every checklist item is an action in Granello (list_items, Library, \"Since last time\"). Assign it with a mention at the start; a date pill gives the due date.",
        markdown: "- [ ] @[Elena Rossi]: send the counter-offer by [[2026-12-18]]\n- [x] Work out the margin",
    },
    Block {
        id: "decision",
        name: "Decision",
        use_for: "A decision taken. Only the DECISION callout counts as a decision in Granello; a checklist inside it stays an action.",
        markdown: "> [!DECISION]\n> Counter-offer: 8% over two years, CRM integration included.",
    },
    Block {
        id: "callout",
        name: "Callout",
        use_for: "Something to stand out: NOTE for context, WARNING for a risk, DECISION for a decision. Shortcut `! ` + space.",
        markdown: "> [!NOTE]\n> The board meets on Thursdays.\n\n> [!WARNING]\n> Their CRM fields are undocumented.",
    },
    Block {
        id: "question",
        name: "Open question",
        use_for: "Something to clear up later.",
        markdown: "**To clarify:** who signs for Nord?",
    },
    Block {
        id: "mention",
        name: "Person",
        use_for: "A person or a group, typed with `@`. Use the exact name from list_people: a mention follows a rename and assigns actions.",
        markdown: "@[Marco Bianchi]",
    },
    Block {
        id: "today",
        name: "Date",
        use_for: "A date pill, for deadlines and references to a day.",
        markdown: "[[2026-11-26]]",
    },
    Block {
        id: "note-link",
        name: "Link to a note",
        use_for: "A link to another note by its exact title, typed with `[[`. A title that no note has yet shows as a missing link.",
        markdown: "[[Nord renewal]]  or  [[Nord renewal|the renewal]]",
    },
    Block {
        id: "link",
        name: "Link",
        use_for: "An ordinary link.",
        markdown: "[Offer](https://example.com/offer)",
    },
    Block {
        id: "link-card",
        name: "Link preview",
        use_for: "A link shown as a card with title and preview.",
        markdown: "[Nord's website](https://example.com \"preview\")",
    },
    Block {
        id: "embed",
        name: "Embed",
        use_for: "A page shown inside the note (a video, a map, a document).",
        markdown: "[Demo video](https://www.youtube.com/watch?v=… \"embed\")",
    },
    Block {
        id: "table",
        name: "Table",
        use_for: "Data in rows and columns. Shortcut `| ` + space.",
        markdown: "| Proposal | Discount |\n| --- | --- |\n| A | 8% |\n| B | 10% |",
    },
    Block {
        id: "chart",
        name: "Chart",
        use_for: "Draws the table right above it: the first column is the label, the others are series. `bar` or `line`.",
        markdown: "| Month | Sales |\n| --- | --- |\n| Jan | 12 |\n| Feb | 18 |\n\n[[chart:bar]]",
    },
    Block {
        id: "matrix",
        name: "Decision matrix",
        use_for: "Options scored against weighted criteria: a criterion per row, its weight, then a score per option. Granello computes the totals.",
        markdown: "::: matrix\n| Criterion | Weight | Option A | Option B |\n| --- | --- | --- | --- |\n| Value to clients | 3 | 4 | 5 |\n| Cost | 2 | 4 | 2 |\n:::",
    },
    Block {
        id: "pros-cons",
        name: "Pros and cons",
        use_for: "Arguments for and against, with the verdict.",
        markdown: "::: pros-cons\n+ Margin above 30%\n- Other clients will ask too\n= We offer 8% over two years\n:::",
    },
    Block {
        id: "poll",
        name: "Poll",
        use_for: "A vote: each option with its number of votes in brackets.",
        markdown: "::: poll Day of the weekly meeting\n- [1] Monday morning\n- [3] Thursday afternoon\n:::",
    },
    Block {
        id: "kanban",
        name: "Kanban board",
        use_for: "Cards in columns (to do, in progress, done, or one column per person).",
        markdown: "::: kanban\n## To do\n- Map the custom fields\n## Done\n- First test sync\n:::",
    },
    Block {
        id: "timeline",
        name: "Timeline",
        use_for: "Milestones by date, one per line.",
        markdown: "::: timeline\n- 2026-12-01 Test environment ready\n- 2027-02-15 Go-live\n:::",
    },
    Block {
        id: "progress",
        name: "Progress bar",
        use_for: "Shows how many actions of its section are done; put it above the checklist.",
        markdown: "[[progress]]",
    },
    Block {
        id: "rating",
        name: "Star rating",
        use_for: "A score from 1 to 5, for example in an interview.",
        markdown: "Portfolio: [[rating:4]]",
    },
    Block {
        id: "timer",
        name: "Timer",
        use_for: "A countdown the user starts in the meeting, as minutes:seconds.",
        markdown: "[[timer:10:00]]",
    },
    Block {
        id: "toggle",
        name: "Collapsible section",
        use_for: "Details that stay folded until opened.",
        markdown: "::: details Who decides what\nBudget: Nord's board.\n:::",
    },
    Block {
        id: "columns",
        name: "Columns",
        use_for: "Two or more columns side by side.",
        markdown: ":::: columns\n::: column\nLeft side\n:::\n::: column\nRight side\n:::\n::::",
    },
    Block {
        id: "toc",
        name: "Table of contents",
        use_for: "A live table of contents of the note's headings.",
        markdown: "[[toc]]",
    },
    Block {
        id: "highlight",
        name: "Highlight",
        use_for: "Highlighted text; yellow by default, or a color.",
        markdown: "==important== or ==done=={.green}",
    },
    Block {
        id: "bold",
        name: "Formatting",
        use_for: "Bold, italic, strikethrough, inline code.",
        markdown: "**bold**, *italic*, ~~struck~~, `code`",
    },
    Block {
        id: "math-inline",
        name: "Formula",
        use_for: "LaTeX formulas, inline or as a block.",
        markdown: "$x^2$\n\n$$\nmargin = \\frac{price - cost}{price}\n$$",
    },
    Block {
        id: "code-block",
        name: "Code block",
        use_for: "Code or text to keep as it is.",
        markdown: "```sql\nSELECT * FROM clients;\n```",
    },
    Block {
        id: "diagram",
        name: "Diagram",
        use_for: "A Mermaid diagram (flowchart, sequence, gantt…).",
        markdown: "```mermaid\nflowchart LR\n  Offer --> Board --> Contract\n```",
    },
    Block {
        id: "transcript-quote",
        name: "Transcript quote",
        use_for: "Something said in the meeting, with the minute and who said it (from get_transcript). It shows in list_items as a quote.",
        markdown: "::: quote 11:48 Marco Bianchi\nIf we don't get to 10%, we look elsewhere.\n:::",
    },
    Block {
        id: "moment",
        name: "Moment marker",
        use_for: "A point of the recording worth coming back to, with the minute.",
        markdown: "::: moment 12:34\nElena offers 8% for a two-year contract.\n:::",
    },
    Block {
        id: "live-ai",
        name: "Live AI block",
        use_for: "A request that Granello's own AI answers from the notes and the transcript, and recomputes while recording. Write only the request: the app writes the answer, with the model the user chose in Granello.",
        markdown: "::: ai What are Nord's objections?\n:::",
    },
    Block {
        id: "divider",
        name: "Divider",
        use_for: "A horizontal line between parts.",
        markdown: "---",
    },
    Block {
        id: "image",
        name: "Image, attachment",
        use_for: "Images and files live in the vault's attachments folder and are added in the app (paste, drop or `/`). From here you cannot add one: keep the links already in a note as they are.",
        markdown: "![Whiteboard](attachments/…)  [📎 offer.pdf](attachments/…)",
    },
    Block {
        id: "sketch",
        name: "Whiteboard",
        use_for: "A freehand drawing made in the app. Do not write it by hand; a Mermaid diagram is the way to draw from here.",
        markdown: "```sketch\n(strokes drawn in the app)\n```",
    },
];

/// Il riepilogo di tutti i blocchi, o i dettagli di quello chiesto (id o nome).
pub fn describe(wanted: Option<&str>) -> Result<String, String> {
    let Some(wanted) = wanted.map(|w| w.trim().trim_start_matches('/').to_lowercase()).filter(|w| !w.is_empty()) else {
        let mut out = String::from(
            "Granello notes are Markdown with a few blocks of their own. Everything below is what the editor's `/` menu \
             inserts, written as the editor saves it: write it the same way and the user sees the same blocks.\n\n\
             What Granello reads out of a note: checklist items are actions (assign them with @[Name] at the start, \
             and give the due date as [[YYYY-MM-DD]]), the DECISION callout is a decision, `::: quote` is a quote.\n\n",
        );
        for block in BLOCKS {
            let first = block.markdown.lines().next().unwrap_or_default();
            let more = if block.markdown.contains('\n') { " …" } else { "" };
            out.push_str(&format!("- {} (`{}`): {} `{first}`{more}\n", block.name, block.id, block.use_for));
        }
        out.push_str("\nCall get_slash_command with `name` for the full Markdown of one block.");
        return Ok(out);
    };
    let found = BLOCKS.iter().find(|b| b.id == wanted || b.name.to_lowercase() == wanted).or_else(|| {
        // anche una parte del nome: «kanban», «matrix», «quote»
        BLOCKS.iter().find(|b| b.id.contains(&wanted) || b.name.to_lowercase().contains(&wanted))
    });
    let Some(block) = found else {
        let names = BLOCKS.iter().map(|b| b.id).collect::<Vec<_>>().join(", ");
        return Err(format!("There is no block \"{wanted}\". The blocks are: {names}."));
    };
    Ok(format!("# {} (`/{}`)\n\n{}\n\n```markdown\n{}\n```", block.name, block.id, block.use_for, block.markdown))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{of_meeting, ItemKind};

    /// Ogni blocco della tabella nel README ha la sua voce: un blocco nuovo dell'editor va
    /// spiegato anche agli assistenti.
    #[test]
    fn every_block_of_the_readme_is_described() {
        let readme = include_str!("../../README.md");
        let table = readme.split("| Block | Shortcut | In Markdown |").nth(1).expect("la tabella dei blocchi nel README");
        let rows = table.lines().skip(2).take_while(|l| l.trim_start().starts_with('|'));
        for row in rows {
            let name = row.trim_start().trim_start_matches('|').split('|').next().unwrap().trim();
            assert!(BLOCKS.iter().any(|b| b.name == name), "manca «{name}» in note_syntax::BLOCKS");
        }
        let ids: std::collections::HashSet<&str> = BLOCKS.iter().map(|b| b.id).collect();
        assert_eq!(ids.len(), BLOCKS.len(), "id ripetuti");
    }

    /// Gli esempi di azioni, decisioni e citazioni sono quelli che Granello legge come tali.
    #[test]
    fn examples_are_read_as_items() {
        let of = |id: &str| BLOCKS.iter().find(|b| b.id == id).unwrap().markdown;
        let kinds = |md: &str| of_meeting("m", md, None).iter().map(|i| i.kind).collect::<Vec<_>>();
        assert_eq!(kinds(of("task-list")), [ItemKind::Action, ItemKind::Action]);
        assert_eq!(kinds(of("decision")), [ItemKind::Decision]);
        assert_eq!(kinds(of("transcript-quote")), [ItemKind::Quote]);
    }

    #[test]
    fn describes_all_or_one() {
        let all = describe(None).unwrap();
        assert!(all.contains("- Kanban board (`kanban`)") && all.contains("`name`"));
        assert!(describe(Some("/kanban")).unwrap().contains("::: kanban\n## To do"));
        assert!(describe(Some("Decision matrix")).unwrap().starts_with("# Decision matrix (`/matrix`)"));
        assert!(describe(Some("quote")).unwrap().contains("::: quote 11:48"));
        assert!(describe(Some("idea")).unwrap_err().contains("kanban"));
    }
}
