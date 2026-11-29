use super::*;
use crate::richtext::layout_of;

fn lines(md: &str) -> Vec<(Block, String)> {
    let l = layout_of(&from_markdown(md));
    l.text
        .split('\n')
        .map(str::to_string)
        .zip(&l.blocks)
        .map(|(t, b)| (*b, t))
        .collect()
}

fn run<'a>(l: &'a RichLayout, text: &str) -> &'a Attrs {
    let at = l.text.find(text).expect("the text");
    &l.runs
        .iter()
        .find(|r| r.range == (at..at + text.len()))
        .unwrap_or_else(|| panic!("no run over {text:?}: {:?}", l.runs))
        .attrs
}

#[test]
fn a_ticket_becomes_headings_lists_and_checks() {
    let got = lines("## Goal\nShip it.\n\n## Work\n- one\n- [ ] two\n- [x] three\n\n1. a\n2. b");
    use Block::*;
    let want = [
        (H2, "Goal"),
        (Paragraph, "Ship it."),
        (Paragraph, ""),
        (H2, "Work"),
        (Bullet, "one"),
        (Todo, "two"),
        (Done, "three"),
        (Paragraph, ""),
        (Numbered, "a"),
        (Numbered, "b"),
    ];
    assert_eq!(got, want.map(|(b, t)| (b, t.to_string())));
}

#[test]
fn inline_marks_cover_their_words() {
    let l = layout_of(&from_markdown(
        "é **bold** and *it* `code` ~~gone~~ [docs](https://x.y/a) **both *nested***",
    ));
    assert_eq!(l.text, "é bold and it code gone docs both nested");
    assert!(run(&l, "bold").bold);
    assert!(run(&l, "it").italic);
    assert!(run(&l, "code").code);
    assert!(run(&l, "gone").strike);
    assert_eq!(run(&l, "docs").link.as_deref(), Some("https://x.y/a"));
    assert!(run(&l, "nested").bold && run(&l, "nested").italic);
    assert!(run(&l, "both ").bold && !run(&l, "both ").italic);
}

#[test]
fn code_quotes_rules_breaks_and_nesting() {
    use Block::*;
    let got = lines("```rust\nfn a() {}\n\n  b\n```\n> said\n> twice\n***\nx\ny\n- a\n  - b\n");
    let want = [
        (Code, "fn a() {}"),
        (Code, ""),
        (Code, "  b"),
        (Quote, "said"),
        (Quote, "twice"),
        (Divider, ""),
        (Paragraph, "x"),
        (Paragraph, "y"),
        (Bullet, "a"),
        (Bullet, "  b"),
    ];
    assert_eq!(got, want.map(|(b, t)| (b, t.to_string())));
}

#[test]
fn paragraphs_keep_a_blank_line_and_a_final_rule_survives() {
    use Block::*;
    assert_eq!(
        lines("one\n\ntwo"),
        [(Paragraph, "one"), (Paragraph, ""), (Paragraph, "two")].map(|(b, t)| (b, t.to_string()))
    );
    let end = lines("a\n\n***");
    assert_eq!(end[1], (Paragraph, String::new()));
    assert_eq!(end[2], (Divider, String::new()));
}

#[test]
fn a_table_keeps_a_row_per_line_and_a_tab_between_cells() {
    let got = lines("| a | b |\n|---|---|\n| 1 | |");
    assert_eq!(got[0], (Block::Table, "a\tb".into()));
    assert_eq!(got[1], (Block::Table, "1\t".into()));
}

#[test]
fn what_is_read_back_parses_the_same() {
    let samples = [
        "## Goal\nMake **it** work with `ids` and [a link](https://a.b).\n\n## Work\n- one *two*\n    - nested\n- [ ] check\n- [x] done\n\n1. first\n2. second\n\nAfter the list.\n\n> quoted\n\nplain\nlines\n\n```\ncode **not bold**\n```\n\n***\n\nsnake_case stays, 2 * 3 = 6, [brackets]",
        "\\# not a heading\n\n1\\. not a list",
        "",
    ];
    for md in samples {
        let first = parse(md);
        let written = to_markdown(&first);
        assert_eq!(parse(&written), first, "via {written:?}");
    }
}

#[test]
fn replacing_keeps_one_history() {
    let old = from_markdown("# Old");
    let update = replace_markdown(&old, "- new");
    let merged = richtext::merge(&old, &update);
    let l = layout_of(&merged);
    assert_eq!((l.text.as_str(), l.blocks[0]), ("new", Block::Bullet));
}

#[test]
fn plain_prose_is_not_taken_for_markdown() {
    for plain in [
        "Ship it today. Version 2.0 is out - finally.",
        "Steps:\n1. open it\n2. close it",
        "- milk\n- bread",
    ] {
        assert!(!looks_like_markdown(plain), "{plain}");
    }
    for md in [
        "## Goal",
        "- [ ] a thing",
        "```\nx\n```",
        "use `cargo`",
        "**bold**",
    ] {
        assert!(looks_like_markdown(md), "{md}");
    }
}

#[test]
fn only_plain_markdown_is_formatted_after_the_fact() {
    let stored = layout_of(&richtext::from_plain("## Goal\n- ship"));
    let formatted = unformatted(&stored).expect("markdown");
    assert_eq!(formatted.blocks, [Block::H2, Block::Bullet]);
    assert!(unformatted(&formatted).is_none(), "once");
    assert!(unformatted(&layout_of(&richtext::from_plain("Ship it."))).is_none());
}

#[test]
fn tables_sections_diagrams_and_images_survive_the_round_trip() {
    use Block::*;
    let id = "00000000-0000-0000-0000-000000000007";
    let md = format!(
        "| Name | Size |\n| --- | --- |\n| a\\|b | **2** |\n\nafter\n>>> Why\n>>| Because.\n>>|\n\
         ```mermaid\ngraph TD\nA --> B\n```\n![shot](attachment:{id}#50)"
    );
    let got = lines(&md);
    let want = [
        (Table, "Name\tSize"),
        (Table, "a|b\t2"),
        (Paragraph, "after"),
        (Toggle, "Why"),
        (Detail, "Because."),
        (Detail, ""),
        (Diagram, "graph TD"),
        (Diagram, "A --> B"),
        (Image, "shot"),
    ];
    assert_eq!(got, want.map(|(b, t)| (b, t.to_string())));
    let l = layout_of(&from_markdown(&md));
    assert!(run(&l, "2").bold);
    assert_eq!(
        run(&l, "shot").link.as_deref(),
        Some(format!("attachment:{id}#50").as_str())
    );
    let again = to_markdown(&l);
    assert_eq!(parse(&again), parse(&md), "{again}");
    // Text that only looks like a section stays text.
    let plain = parse("\\>>> not a section\n```\n>>> code\n```");
    assert_eq!(plain.blocks, [Paragraph, Code]);
}
