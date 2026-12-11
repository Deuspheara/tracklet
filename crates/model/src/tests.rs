use super::*;
use proptest::prelude::*;

#[test]
fn schema_hash_is_stable_within_build() {
    assert_eq!(SCHEMA_HASH, compute_schema_hash(&ALL_METAS));
    assert_ne!(SCHEMA_HASH, 0);
}

#[test]
fn metas_are_ordered_by_kind() {
    for k in ModelKind::ALL {
        assert_eq!(meta(*k).kind, *k);
    }
}

#[test]
fn issue_roundtrip_and_groups() {
    let team = Uuid::now_v7();
    let ws = Uuid::now_v7();
    let issue = Issue {
        id: Uuid::now_v7(),
        team_id: team,
        number: 1,
        title: "Hi".into(),
        description: LoroBytes::default(),
        state_id: Uuid::now_v7(),
        priority: 2,
        assignee_id: None,
        delegate_agent_id: None,
        label_ids: vec![],
        estimate: None,
        due_date: None,
        parent_id: None,
        project_id: None,
        cycle_id: None,
        sort_key: fracindex::first(),
        creator_id: Uuid::now_v7(),
        created_at: 0,
        archived_at: None,
    };
    let row = Row::from_entity(&issue);
    assert_eq!(row.to_entity::<Issue>().unwrap(), issue);
    assert_eq!(
        groups_for(ModelKind::Issue, ws, issue.id, &row.fields),
        vec![team]
    );
    validate_fields(ModelKind::Issue, &row.fields, true).unwrap();
}

#[test]
fn validation_rejects_bad_input() {
    let mut f = Fields::new();
    f.insert("priority".into(), Value::Int(9));
    assert!(validate_fields(ModelKind::Issue, &f, false).is_err());
    let mut f = Fields::new();
    f.insert("title".into(), Value::Str("  ".into()));
    assert!(validate_fields(ModelKind::Issue, &f, false).is_err());
    let mut f = Fields::new();
    f.insert("title".into(), Value::Int(1));
    assert_eq!(
        validate_fields(ModelKind::Issue, &f, false),
        Err(ValidationError::WrongType("title".into()))
    );
    let mut f = Fields::new();
    f.insert("nope".into(), Value::Null);
    assert!(matches!(
        validate_fields(ModelKind::Issue, &f, false),
        Err(ValidationError::UnknownField(..))
    ));
}

#[test]
fn attachment_names_must_be_plain() {
    let check = |name: &str, insert| {
        let mut f = Fields::new();
        f.insert("filename".into(), Value::Str(name.into()));
        if insert {
            f = Attachment {
                id: Uuid::nil(),
                team_id: Uuid::nil(),
                issue_id: Uuid::nil(),
                filename: name.into(),
                size: 1,
                content_type: "text/plain".into(),
                s3_key: String::new(),
                creator_id: Uuid::nil(),
                created_at: 0,
            }
            .to_fields();
        }
        validate_fields(ModelKind::Attachment, &f, insert)
    };
    for bad in [
        "",
        "   ",
        ".",
        "..",
        ".bashrc",
        "../x",
        "a/b",
        "/etc/passwd",
        "a\\b",
        "..\\x",
        "C:x.exe",
        "a\0b",
        "a\nb",
        "a\u{7f}",
        "a\u{85}",
    ] {
        assert!(check(bad, true).is_err(), "insert {bad:?}");
        assert!(check(bad, false).is_err(), "update {bad:?}");
    }
    for good in [
        "pixel.png",
        "My report (final).pdf",
        "zażółć 🥟.txt",
        "Screenshot 12:30.png",
        "a..b",
        "no extension",
    ] {
        assert_eq!(check(good, true), Ok(()), "insert {good:?}");
        assert_eq!(check(good, false), Ok(()), "update {good:?}");
    }
}

#[test]
fn spread_is_sorted_and_short() {
    let keys = fracindex::spread(10_000);
    assert_eq!(keys.len(), 10_000);
    assert!(keys.windows(2).all(|w| w[0] < w[1]));
    assert!(
        keys.iter().all(|k| k.len() <= fracindex::REBALANCE_LEN),
        "max {}",
        keys.iter().map(String::len).max().unwrap()
    );
}

#[test]
fn a_key_fits_between_two_made_by_filing_many_at_the_top() {
    // Hundreds of new first keys reach bytes of zero.
    let mut keys = vec![fracindex::first()];
    for _ in 0..600 {
        let key = fracindex::between(None, keys.first().map(String::as_str));
        keys.insert(0, key);
    }
    for pair in keys.windows(2) {
        let middle = fracindex::between(Some(&pair[0]), Some(&pair[1]));
        assert!(
            pair[0] < middle && middle < pair[1],
            "{pair:?} gave {middle}"
        );
    }
}

proptest! {
    #[test]
    fn fractional_keys_stay_ordered(ops in proptest::collection::vec((0usize..1000, any::<bool>()), 1..80)) {
        let mut keys: Vec<String> = vec![fracindex::first()];
        for (pos, _) in ops {
            let i = pos % (keys.len() + 1);
            let a = if i == 0 { None } else { Some(keys[i - 1].as_str()) };
            let b = keys.get(i).map(String::as_str);
            let k = fracindex::between(a, b);
            keys.insert(i, k);
        }
        let mut sorted = keys.clone();
        sorted.sort();
        prop_assert_eq!(&keys, &sorted);
        sorted.dedup();
        prop_assert_eq!(sorted.len(), keys.len());
    }

    #[test]
    fn loro_merge_commutes(a in "[a-z]{0,8}", b in "[a-z]{0,8}", pa in 0usize..4, pb in 0usize..4) {
        let base = richtext::from_plain("hello");
        let (ua, _) = richtext::edit(&base, pa.min(5), 0, &a);
        let (ub, _) = richtext::edit(&base, pb.min(5), 0, &b);
        let x = richtext::merge(&richtext::merge(&base, &ua), &ub);
        let y = richtext::merge(&richtext::merge(&base, &ub), &ua);
        prop_assert_eq!(richtext::to_plain(&x), richtext::to_plain(&y));
        // idempotent
        let z = richtext::merge(&x, &ua);
        prop_assert_eq!(richtext::to_plain(&z), richtext::to_plain(&x));
    }
}

// ---- rich text marks and blocks ---------------------------------------------------------

mod rich {
    use super::*;
    use crate::richtext::{
        Block, Mark, Mention, MentionKind, RichDoc, block_shortcut, inline_shortcut, mentions,
        new_mentions,
    };

    #[derive(Clone, Debug)]
    enum Op {
        Ins(usize, String),
        Del(usize, usize),
        Fmt(usize, usize, u8, bool),
        Blk(usize, u8),
    }

    fn op_strategy() -> impl Strategy<Value = Op> {
        prop_oneof![
            (0usize..40, "[a-z \n]{1,4}").prop_map(|(p, s)| Op::Ins(p, s)),
            (0usize..40, 1usize..5).prop_map(|(p, l)| Op::Del(p, l)),
            (0usize..40, 1usize..12, 0u8..5, any::<bool>())
                .prop_map(|(p, l, k, on)| Op::Fmt(p, l, k, on)),
            (0usize..40, 0u8..11).prop_map(|(p, b)| Op::Blk(p, b)),
        ]
    }

    const BLOCKS: [Block; 11] = [
        Block::Paragraph,
        Block::H1,
        Block::H2,
        Block::H3,
        Block::Bullet,
        Block::Numbered,
        Block::Todo,
        Block::Done,
        Block::Quote,
        Block::Code,
        Block::Divider,
    ];

    fn apply(d: &mut RichDoc, op: &Op) {
        let n = d.len_chars();
        match op {
            Op::Ins(p, s) => {
                d.edit((*p).min(n), 0, s, None);
            }
            Op::Del(p, l) => {
                let p = (*p).min(n);
                d.edit(p, (*l).min(n - p), "", None);
            }
            Op::Fmt(p, l, k, on) => {
                let p = (*p).min(n);
                let r = p..(p + l).min(n);
                let m = match k {
                    0 => Mark::Bold,
                    1 => Mark::Italic,
                    2 => Mark::Strike,
                    3 => Mark::Code,
                    _ => Mark::Link("https://x.test".into()),
                };
                d.format(r, &m, *on);
            }
            Op::Blk(p, b) => {
                d.set_block((*p).min(n), BLOCKS[*b as usize]);
            }
        }
    }

    fn run(base: &[u8], ops: &[Op]) -> (RichDoc, Vec<u8>) {
        let mut d = RichDoc::from_snapshot(base);
        let upd = d.record(|d| {
            for o in ops {
                apply(d, o);
            }
        });
        (d, upd)
    }

    proptest! {
        // Concurrent edits + marks + block changes converge and merging is idempotent.
        #[test]
        fn rich_marks_and_edits_converge(
            a in proptest::collection::vec(op_strategy(), 0..8),
            b in proptest::collection::vec(op_strategy(), 0..8),
        ) {
            let base = richtext::from_plain("hello world\nsecond line\nthird");
            let (_, ua) = run(&base, &a);
            let (_, ub) = run(&base, &b);
            let mut x = RichDoc::from_snapshot(&base);
            x.import(&ua);
            x.import(&ub);
            let mut y = RichDoc::from_snapshot(&base);
            y.import(&ub);
            y.import(&ua);
            let (lx, ly) = (x.layout(), y.layout());
            prop_assert_eq!(&lx.text, &ly.text);
            prop_assert_eq!(&lx.runs, &ly.runs);
            prop_assert_eq!(&lx.blocks, &ly.blocks);
            // idempotent re-delivery
            x.import(&ua);
            prop_assert_eq!(x.layout(), lx);
            // a snapshot round-trip keeps marks
            let z = RichDoc::from_snapshot(&x.snapshot());
            prop_assert_eq!(z.layout().runs, ly.runs);
        }

        // The server merges raw bytes with `richtext::merge`: same result as a live replica.
        #[test]
        fn rich_server_merge_matches_replica(
            a in proptest::collection::vec(op_strategy(), 0..6),
            b in proptest::collection::vec(op_strategy(), 0..6),
        ) {
            let base = richtext::from_plain("alpha beta\ngamma");
            let (_, ua) = run(&base, &a);
            let (_, ub) = run(&base, &b);
            let s1 = richtext::merge(&richtext::merge(&base, &ua), &ub);
            let s2 = richtext::merge(&richtext::merge(&base, &ub), &ua);
            prop_assert_eq!(richtext::layout_of(&s1), richtext::layout_of(&s2));
        }
    }

    #[test]
    fn concurrent_bold_and_insert_inside_keeps_both() {
        let base = richtext::from_plain("hello world");
        let mut a = RichDoc::from_snapshot(&base);
        let ua = a.format(0..5, &Mark::Bold, true);
        let mut b = RichDoc::from_snapshot(&base);
        let ub = b.edit(2, 0, "XX", None);
        a.import(&ub);
        b.import(&ua);
        let (la, lb) = (a.layout(), b.layout());
        assert_eq!(la, lb);
        assert_eq!(la.text, "heXXllo world");
        assert_eq!(la.runs.len(), 1);
        assert_eq!(
            la.runs[0].range,
            0..7,
            "inserted text lands inside the bold run"
        );
    }

    #[test]
    fn blocks_inherit_on_enter_and_survive_typing() {
        let mut d = RichDoc::from_snapshot(&[]);
        d.edit(0, 0, "title", None);
        d.set_block(0, Block::H1);
        d.edit(5, 0, "\n", None);
        d.edit(6, 0, "body", None);
        d.edit(10, 0, "\n", None);
        d.set_block(11, Block::Bullet);
        d.edit(11, 0, "item", None);
        d.edit(15, 0, "\n", None);
        d.edit(16, 0, "two", None);
        let l = d.layout();
        assert_eq!(l.text, "title\nbody\nitem\ntwo");
        assert_eq!(
            l.blocks,
            vec![Block::H1, Block::Paragraph, Block::Bullet, Block::Bullet]
        );
        // survives a snapshot round trip (what other clients see)
        assert_eq!(richtext::layout_of(&d.snapshot()).blocks, l.blocks);
    }

    #[test]
    fn undo_is_local_and_redo_restores() {
        let mut d = RichDoc::from_snapshot(&richtext::from_plain("abc"));
        d.edit(3, 0, "d", None);
        d.checkpoint();
        d.format(0..2, &Mark::Bold, true);
        // a remote edit arrives
        let mut other = RichDoc::from_snapshot(&d.snapshot());
        let u = other.edit(0, 0, "R", None);
        d.import(&u);
        assert_eq!(d.text(), "Rabcd");
        d.undo().unwrap();
        assert!(d.layout().runs.is_empty(), "bold undone, remote text kept");
        assert_eq!(d.text(), "Rabcd");
        d.undo().unwrap();
        assert_eq!(d.text(), "Rabc");
        d.redo().unwrap();
        assert_eq!(d.text(), "Rabcd");
    }

    #[test]
    fn mentions_roundtrip_and_diff() {
        let u = Uuid::now_v7();
        let i = Uuid::now_v7();
        let mut d = RichDoc::from_snapshot(&[]);
        d.edit(0, 0, "hi @Ann see #ENG-1", None);
        let before = d.snapshot();
        d.mention(
            3..7,
            Mention {
                kind: MentionKind::User,
                id: u,
            },
        );
        d.mention(
            12..18,
            Mention {
                kind: MentionKind::Issue,
                id: i,
            },
        );
        let after = d.snapshot();
        let ms = mentions(&after);
        assert_eq!(ms.len(), 2);
        assert_eq!(ms[0].id, u);
        assert_eq!(new_mentions(&before, &after), ms);
        assert!(new_mentions(&after, &after).is_empty());
    }

    #[test]
    fn markdown_shortcuts() {
        assert_eq!(block_shortcut("##"), Some(Block::H2));
        assert_eq!(block_shortcut("12."), Some(Block::Numbered));
        assert_eq!(block_shortcut("[]"), Some(Block::Todo));
        assert_eq!(block_shortcut("-"), Some(Block::Bullet));
        assert_eq!(block_shortcut("a-"), None);
        let m = inline_shortcut("say **bold*", '*').unwrap();
        assert_eq!((m.open, m.close, m.mark), (4..6, 10..11, Mark::Bold));
        let m = inline_shortcut("an *it", '*').unwrap();
        assert_eq!((m.open, m.mark), (3..4, Mark::Italic));
        let m = inline_shortcut("use `x", '`').unwrap();
        assert_eq!(m.mark, Mark::Code);
        assert!(inline_shortcut("2 * 3", '*').is_none());
        let m = inline_shortcut("~~gone~", '~').unwrap();
        assert_eq!(m.mark, Mark::Strike);
    }
}

#[test]
fn wave_d_entities_roundtrip_and_groups() {
    let ws = Uuid::now_v7();
    let team = Uuid::now_v7();
    let project = Uuid::now_v7();
    let user = Uuid::now_v7();
    let m = Milestone {
        id: Uuid::now_v7(),
        project_id: project,
        name: "Beta".into(),
        description: None,
        target_date: Some(5),
        sort_key: fracindex::first(),
        completed_at: None,
    };
    let row = Row::from_entity(&m);
    assert_eq!(row.to_entity::<Milestone>().unwrap(), m);
    validate_fields(ModelKind::Milestone, &row.fields, true).unwrap();
    assert_eq!(
        groups_for(ModelKind::Milestone, ws, m.id, &row.fields),
        vec![ws]
    );
    let link = IssueMilestone {
        id: issue_milestone_id(m.id),
        team_id: team,
        issue_id: m.id,
        milestone_id: Some(m.id),
    };
    let row = Row::from_entity(&link);
    assert_eq!(
        groups_for(ModelKind::IssueMilestone, ws, link.id, &row.fields),
        vec![team]
    );
    assert_eq!(issue_milestone_id(m.id), issue_milestone_id(m.id));
    let st = NotificationState {
        id: notification_state_id(m.id),
        user_id: user,
        notification_id: m.id,
        snoozed_until: Some(9),
        archived_at: None,
    };
    let row = Row::from_entity(&st);
    assert_eq!(
        groups_for(ModelKind::NotificationState, ws, st.id, &row.fields),
        vec![user]
    );
    assert_eq!(row.to_entity::<NotificationState>().unwrap(), st);
}
