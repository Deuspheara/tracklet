//! Demo workspace generator, DB-free: 3 teams, 25 users, 2 agents, N issues, projects, cycles,
//! labels and comments. Deterministic in `(seed, now)` (except Loro peer ids inside rich-text bytes) so benchmarks and tests are comparable;
//! `main.rs` only feeds the result to Postgres through the engine.
use model::*;
use protocol::Op;
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use uuid::Uuid;

const VERBS: &[&str] = &[
    "Fix",
    "Add",
    "Improve",
    "Refactor",
    "Remove",
    "Investigate",
    "Document",
    "Migrate",
    "Optimize",
    "Support",
    "Redesign",
    "Test",
];
const NOUNS: &[&str] = &[
    "login redirect",
    "search index",
    "billing page",
    "onboarding flow",
    "dark mode",
    "keyboard shortcuts",
    "sync latency",
    "image uploads",
    "notification inbox",
    "cycle rollover",
    "board drag and drop",
    "command palette",
    "export to CSV",
    "webhook retries",
    "rate limiter",
    "session expiry",
    "profile avatars",
    "issue relations",
    "label picker",
    "empty states",
];
const FIRST: &[&str] = &[
    "Ada",
    "Alan",
    "Grace",
    "Linus",
    "Margaret",
    "Dennis",
    "Barbara",
    "Ken",
    "Radia",
    "Tim",
    "Hedy",
    "Edsger",
    "Frances",
    "Donald",
    "Katherine",
    "Guido",
    "Anita",
    "Bjarne",
    "Sophie",
    "Yukihiro",
    "Lynn",
    "Brian",
    "Shafi",
    "Vint",
    "Leslie",
];

pub fn det(s: &str) -> Uuid {
    Uuid::new_v5(&NS, format!("seed/{s}").as_bytes())
}

pub struct Person {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub kind: i64,
    pub role: i64,
}

#[derive(Clone, Copy)]
pub struct GenOpts {
    pub issues: usize,
    pub comments: usize,
    pub seed: u64,
    /// Wall clock the relative timestamps hang off (ms).
    pub now: i64,
}

pub struct Dataset {
    pub workspace: Uuid,
    pub teams: Vec<(Uuid, &'static str, &'static str)>,
    pub people: Vec<Person>,
    pub team_members: Vec<Vec<Uuid>>,
    /// Labels, projects, cycles.
    pub catalog_ops: Vec<Op>,
    /// One insert per issue, in creation order.
    pub issue_ops: Vec<Op>,
    pub issue_ids: Vec<(Uuid, usize)>,
    pub comment_ops: Vec<Op>,
}

#[allow(clippy::needless_range_loop)]
pub fn generate(a: GenOpts) -> Dataset {
    let mut rng = ChaCha8Rng::seed_from_u64(a.seed);
    let now = a.now;
    let ws = det("workspace");
    let teams: Vec<(Uuid, &'static str, &'static str)> = vec![
        (det("team/eng"), "Engineering", "ENG"),
        (det("team/des"), "Design", "DES"),
        (det("team/prd"), "Product", "PRD"),
    ];
    // people: user 0 is the owner/admin; 2 agents
    let mut people: Vec<Person> = vec![];
    for i in 0..25 {
        let name = format!(
            "{} {}",
            FIRST[i % FIRST.len()],
            if i < FIRST.len() {
                "Lovelace"
            } else {
                "Hopper"
            }
        );
        let email = format!("{}{}@demo.test", FIRST[i % FIRST.len()].to_lowercase(), i);
        let role = if i == 0 {
            ROLE_OWNER
        } else if i == 1 {
            ROLE_ADMIN
        } else if i == 24 {
            ROLE_GUEST
        } else {
            ROLE_MEMBER
        };
        people.push(Person {
            id: det(&format!("user/{i}")),
            name,
            email,
            kind: USER_HUMAN,
            role,
        });
    }
    for (i, n) in ["triage-bot", "review-bot"].iter().enumerate() {
        people.push(Person {
            id: det(&format!("agent/{i}")),
            name: (*n).to_string(),
            email: format!("agent+{n}@agents.local"),
            kind: USER_AGENT,
            role: ROLE_MEMBER,
        });
    }
    let mut team_members: Vec<Vec<Uuid>> = vec![vec![]; teams.len()];
    for (i, p) in people.iter().enumerate() {
        for (t, _) in teams.iter().enumerate() {
            if i == 0 || p.kind == USER_AGENT || (i + t) % 2 == 0 || i % 3 == t {
                team_members[t].push(p.id);
            }
        }
    }

    // labels, projects, cycles
    let mut ops = vec![];
    let label_names = [
        ("bug", "#d1453b"),
        ("feature", "#3b8ad9"),
        ("improvement", "#8a63d2"),
        ("docs", "#2f9e8f"),
        ("infra", "#d98b2b"),
        ("design", "#d1578a"),
        ("research", "#6a9a3a"),
        ("customer", "#c75a3c"),
        ("security", "#7a2e2e"),
        ("performance", "#2b7a78"),
    ];
    let mut labels = vec![];
    for (i, (n, c)) in label_names.iter().enumerate() {
        let id = det(&format!("label/{i}"));
        labels.push(id);
        ops.push(Op::Insert {
            model: ModelKind::Label,
            id,
            fields: Label {
                id,
                team_id: None,
                name: (*n).into(),
                color: (*c).into(),
            }
            .to_fields(),
        });
    }
    let mut projects = vec![];
    for i in 0..8 {
        let id = det(&format!("project/{i}"));
        projects.push(id);
        let p = Project {
            id,
            name: format!(
                "Project {}",
                [
                    "Atlas", "Beacon", "Comet", "Delta", "Ember", "Flux", "Grove", "Helix"
                ][i]
            ),
            summary: "Seeded project".into(),
            state: (i % 3) as i64,
            lead_id: Some(people[i].id),
            start_date: Some(19_700 + i as i64 * 10),
            target_date: Some(19_800 + i as i64 * 14),
            color: "#5b6ee1".into(),
            archived_at: None,
        };
        ops.push(Op::Insert {
            model: ModelKind::Project,
            id,
            fields: p.to_fields(),
        });
    }
    let day = 19_900i64; // days since epoch, "today" for cycle windows
    let mut cycles: Vec<Vec<Uuid>> = vec![vec![]; teams.len()];
    for (t, (tid, _, _)) in teams.iter().enumerate() {
        for c in 0..4 {
            let id = det(&format!("cycle/{t}/{c}"));
            cycles[t].push(id);
            let starts = day - 14 + c as i64 * 14;
            ops.push(Op::Insert {
                model: ModelKind::Cycle,
                id,
                fields: Cycle {
                    id,
                    team_id: *tid,
                    number: 0,
                    name: format!("Cycle {}", c + 1),
                    starts_at: starts,
                    ends_at: starts + 13,
                }
                .to_fields(),
            });
        }
    }
    let catalog_ops = ops;

    // issues
    let states: Vec<Vec<Uuid>> = teams
        .iter()
        .map(|(tid, _, _)| {
            (0..5)
                .map(|i| Uuid::new_v5(&NS, format!("{tid}/state/{i}").as_bytes()))
                .collect()
        })
        .collect();
    let per_team = a.issues / teams.len() + 1;
    let keys = fracindex::spread(per_team);
    let mut ops = vec![];
    let mut issue_ids: Vec<(Uuid, usize)> = vec![];
    let mut created = 0;
    'outer: for n in 0..per_team {
        for (t, (tid, _, _)) in teams.iter().enumerate() {
            if created >= a.issues {
                break 'outer;
            }
            created += 1;
            let id = det(&format!("issue/{t}/{n}"));
            issue_ids.push((id, t));
            let members = &team_members[t];
            let state = states[t][match rng.random_range(0..100) {
                0..=14 => 0,
                15..=34 => 1,
                35..=49 => 2,
                50..=89 => 3,
                _ => 4,
            }];
            let title = format!(
                "{} {}",
                VERBS[rng.random_range(0..VERBS.len())],
                NOUNS[rng.random_range(0..NOUNS.len())]
            );
            let assignee =
                (rng.random_bool(0.7)).then(|| members[rng.random_range(0..members.len())]);
            let agent = (rng.random_bool(0.03)).then(|| people[25 + rng.random_range(0..2)].id);
            let nlabels = rng.random_range(0..3);
            let lbls: Vec<Uuid> = (0..nlabels)
                .map(|_| labels[rng.random_range(0..labels.len())])
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let desc = if rng.random_bool(0.2) {
                richtext::from_plain(&format!(
                    "{title}.\n\nSteps to reproduce:\n1. Open the app\n2. Try it\n3. Observe the result"
                ))
            } else {
                vec![]
            };
            let issue = Issue {
                id,
                team_id: *tid,
                number: 0,
                title,
                description: LoroBytes(desc),
                state_id: state,
                priority: rng.random_range(0..5),
                assignee_id: assignee,
                delegate_agent_id: agent,
                label_ids: lbls,
                estimate: rng.random_bool(0.4).then(|| rng.random_range(1..9)),
                due_date: rng
                    .random_bool(0.15)
                    .then(|| day + rng.random_range(-10..30)),
                parent_id: None,
                project_id: rng
                    .random_bool(0.5)
                    .then(|| projects[rng.random_range(0..projects.len())]),
                cycle_id: rng
                    .random_bool(0.4)
                    .then(|| cycles[t][rng.random_range(0..4)]),
                sort_key: keys[n].clone(),
                creator_id: members[rng.random_range(0..members.len())],
                created_at: now - rng.random_range(0..90) * 86_400_000,
                archived_at: None,
            };
            ops.push(Op::Insert {
                model: ModelKind::Issue,
                id,
                fields: issue.to_fields(),
            });
        }
    }
    let issue_ops = ops;
    // comments
    let mut ops = vec![];
    for i in 0..a.comments {
        let (iid, t) = issue_ids[rng.random_range(0..issue_ids.len())];
        let id = det(&format!("comment/{i}"));
        let author = team_members[t][rng.random_range(0..team_members[t].len())];
        let c = Comment {
            id,
            team_id: teams[t].0,
            issue_id: iid,
            author_id: author,
            body: LoroBytes(richtext::from_plain(
                "Looks good to me. Let's ship it after the next cycle review.",
            )),
            parent_id: None,
            created_at: now - rng.random_range(0..30) * 86_400_000,
        };
        ops.push(Op::Insert {
            model: ModelKind::Comment,
            id,
            fields: c.to_fields(),
        });
    }

    let comment_ops = ops;

    Dataset {
        workspace: ws,
        teams,
        people,
        team_members,
        catalog_ops,
        issue_ops,
        issue_ids,
        comment_ops,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    const NOW: i64 = 1_750_000_000_000;
    fn mk(issues: usize, comments: usize, seed: u64) -> Dataset {
        generate(GenOpts {
            issues,
            comments,
            seed,
            now: NOW,
        })
    }
    fn ids(ops: &[Op]) -> Vec<Uuid> {
        ops.iter()
            .map(|o| match o {
                Op::Insert { id, .. } => *id,
                _ => panic!("seed only inserts"),
            })
            .collect()
    }
    /// Loro snapshots embed a random peer id, so compare descriptions and comment bodies as plain text.
    fn norm(ops: &[Op]) -> Vec<(Uuid, Fields)> {
        ops.iter()
            .map(|o| {
                let mut f = fields(o).clone();
                for v in f.values_mut() {
                    if let Value::Bytes(b) = v {
                        *v = Value::Str(richtext::to_plain(b));
                    }
                }
                (ids(std::slice::from_ref(o))[0], f)
            })
            .collect()
    }
    fn fields(o: &Op) -> &Fields {
        match o {
            Op::Insert { fields, .. } => fields,
            _ => panic!(),
        }
    }

    #[test]
    fn same_seed_same_output() {
        let (a, b) = (mk(300, 80, 42), mk(300, 80, 42));
        assert_eq!(norm(&a.issue_ops), norm(&b.issue_ops));
        assert_eq!(norm(&a.comment_ops), norm(&b.comment_ops));
        assert_eq!(a.catalog_ops, b.catalog_ops);
        assert_eq!(a.issue_ids, b.issue_ids);
        assert_eq!(a.team_members, b.team_members);
    }

    #[test]
    fn different_seed_changes_content_but_not_ids() {
        let (a, b) = (mk(300, 80, 42), mk(300, 80, 43));
        assert_eq!(ids(&a.issue_ops), ids(&b.issue_ops), "ids are structural");
        assert_ne!(
            norm(&a.issue_ops),
            norm(&b.issue_ops),
            "titles, states and so on differ"
        );
    }

    #[test]
    fn ids_are_stable_across_scales() {
        // a smaller run is a prefix of a larger one (ids derive from team/index, not from the count)
        let (small, big) = (mk(30, 0, 42), mk(300, 0, 42));
        assert_eq!(ids(&small.issue_ops)[..], ids(&big.issue_ops)[..30]);
    }

    #[test]
    fn small_scale_counts() {
        let d = mk(300, 60, 42);
        assert_eq!(d.teams.len(), 3);
        assert_eq!(d.people.iter().filter(|p| p.kind == USER_HUMAN).count(), 25);
        assert_eq!(d.people.iter().filter(|p| p.kind == USER_AGENT).count(), 2);
        assert_eq!(d.issue_ops.len(), 300);
        assert_eq!(d.comment_ops.len(), 60);
        let count = |m: ModelKind| {
            d.catalog_ops
                .iter()
                .filter(|o| matches!(o, Op::Insert { model, .. } if *model == m))
                .count()
        };
        assert_eq!(count(ModelKind::Label), 10);
        assert_eq!(count(ModelKind::Project), 8);
        assert_eq!(count(ModelKind::Cycle), 12);
        // issues round-robin over the teams
        for t in 0..3 {
            assert_eq!(d.issue_ids.iter().filter(|(_, x)| *x == t).count(), 100);
        }
    }

    #[test]
    fn full_scale_is_ten_thousand_issues() {
        let d = mk(10_000, 3000, 42);
        assert_eq!(d.issue_ops.len(), 10_000);
        assert_eq!(d.comment_ops.len(), 3000);
        let t: Vec<usize> = (0..3)
            .map(|t| d.issue_ids.iter().filter(|(_, x)| *x == t).count())
            .collect();
        assert_eq!(t.iter().sum::<usize>(), 10_000);
        assert!(t.iter().max().unwrap() - t.iter().min().unwrap() <= 1);
    }

    #[test]
    fn all_ids_are_unique() {
        let d = mk(500, 100, 42);
        let mut all: Vec<Uuid> = d.people.iter().map(|p| p.id).collect();
        all.extend(d.teams.iter().map(|t| t.0));
        all.extend(ids(&d.catalog_ops));
        all.extend(ids(&d.issue_ops));
        all.extend(ids(&d.comment_ops));
        let set: HashSet<_> = all.iter().collect();
        assert_eq!(set.len(), all.len());
    }

    #[test]
    fn people_and_roles() {
        let d = mk(10, 0, 1);
        assert_eq!(d.people[0].role, ROLE_OWNER);
        assert_eq!(d.people[1].role, ROLE_ADMIN);
        assert_eq!(d.people[24].role, ROLE_GUEST);
        let emails: BTreeSet<_> = d.people.iter().map(|p| p.email.as_str()).collect();
        assert_eq!(emails.len(), 27, "emails are unique");
        assert!(emails.contains("ada0@demo.test"), "README sign-in user");
        // the owner and the agents are in every team
        for tm in &d.team_members {
            assert!(tm.contains(&d.people[0].id));
            assert!(tm.contains(&d.people[25].id) && tm.contains(&d.people[26].id));
        }
    }

    #[test]
    fn references_resolve() {
        let d = mk(600, 150, 42);
        let default_states: Vec<HashSet<Uuid>> = d
            .teams
            .iter()
            .map(|(tid, n, k)| {
                sync_server::default_team_ops(*tid, n, k, NOW, &[])
                    .iter()
                    .filter_map(|o| match o {
                        Op::Insert {
                            model: ModelKind::WorkflowState,
                            id,
                            ..
                        } => Some(*id),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        let team_idx = |tid: Uuid| d.teams.iter().position(|t| t.0 == tid).unwrap();
        let projects: HashSet<Uuid> = d
            .catalog_ops
            .iter()
            .filter_map(|o| match o {
                Op::Insert {
                    model: ModelKind::Project,
                    id,
                    ..
                } => Some(*id),
                _ => None,
            })
            .collect();
        for o in &d.issue_ops {
            let f = fields(o);
            let t = team_idx(f["team_id"].as_id().unwrap());
            assert!(default_states[t].contains(&f["state_id"].as_id().unwrap()));
            for key in ["assignee_id", "creator_id"] {
                if let Some(u) = f.get(key).and_then(Value::as_id) {
                    assert!(d.team_members[t].contains(&u), "{key} is a team member");
                }
            }
            if let Some(p) = f.get("project_id").and_then(Value::as_id) {
                assert!(projects.contains(&p));
            }
            let created = f["created_at"].as_int().unwrap();
            assert!(created <= NOW && created > NOW - 90 * 86_400_000);
        }
        let issues: HashSet<Uuid> = ids(&d.issue_ops).into_iter().collect();
        for o in &d.comment_ops {
            assert!(issues.contains(&fields(o)["issue_id"].as_id().unwrap()));
        }
    }

    #[test]
    fn sort_keys_order_within_a_team() {
        let d = mk(300, 0, 42);
        for t in 0..3 {
            let keys: Vec<&str> = d
                .issue_ops
                .iter()
                .filter(|o| fields(o)["team_id"].as_id() == Some(d.teams[t].0))
                .map(|o| fields(o)["sort_key"].as_str().unwrap())
                .collect();
            assert!(keys.windows(2).all(|w| w[0] < w[1]), "team {t} keys ascend");
        }
    }
}
