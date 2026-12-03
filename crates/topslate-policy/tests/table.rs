//! The policy as a table: one row for each case, with the answer a person would expect. Read the
//! table before reading the code.

use topslate_core::Micros;
use topslate_policy::{
    Action, Actor, Context, Decision, Effects, Level, Places, Publish, Publishing, Room, Spend,
    decide,
};

const CENT: i64 = 10_000;

fn dollars(cents: i64) -> Micros {
    Micros(cents * CENT)
}

/// Level, $2.00 left in the project, $5.00 left in the day, one approval at most $1.00, no approval
/// given, nothing spent without asking, one channel with standing permission, one a day allowed.
fn context(level: Level) -> Context {
    Context {
        level,
        room: Room {
            project: dollars(200),
            day: dollars(500),
        },
        approval: None,
        max_approve: dollars(100),
        auto_spend: Micros::ZERO,
        publishing: Publishing {
            standing: vec!["main".to_string()],
            max_per_day: 1,
            published_today: 0,
        },
    }
}

fn act(actor: Actor, effects: Effects) -> Action {
    Action {
        name: "the-action".to_string(),
        actor,
        effects: Some(effects),
    }
}

fn publish(channel: &str, label: bool, checks: bool) -> Effects {
    Effects {
        publish: Some(Publish {
            channel: channel.to_string(),
            ai_label: label,
            checks_passed: checks,
        }),
        ..Effects::reads()
    }
}

/// What the table expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    Allow,
    Ask(&'static str),
    Refuse(&'static str),
}

fn got(decision: &Decision) -> Want {
    match decision {
        Decision::Allow => Want::Allow,
        Decision::Ask { rule, .. } => Want::Ask(rule),
        Decision::Refuse { rule, .. } => Want::Refuse(rule),
    }
}

struct Row {
    what: &'static str,
    context: Context,
    action: Action,
    want: Want,
}

fn row(what: &'static str, context: Context, action: Action, want: Want) -> Row {
    Row {
        what,
        context,
        action,
        want,
    }
}

fn with_approval(mut c: Context, cents: i64) -> Context {
    c.approval = Some(dollars(cents));
    c
}

fn table() -> Vec<Row> {
    use Actor::{Agent, Person};
    use Level::{Advise, Draft, Make, Publish as Pub};
    use Want::{Allow, Ask, Refuse};
    let known = |cents: i64| Spend::Known(dollars(cents));
    let ok_publish = || publish("main", true, true);
    vec![
        // Reading
        row(
            "read, advise",
            context(Advise),
            act(Agent, Effects::reads()),
            Allow,
        ),
        row(
            "read, publish level",
            context(Pub),
            act(Agent, Effects::reads()),
            Allow,
        ),
        row(
            "read outside the folders",
            context(Make),
            act(Agent, Effects::reads().outside()),
            Refuse("outside-roots"),
        ),
        row(
            "an action that does nothing, advise",
            context(Advise),
            act(Agent, Effects::nothing()),
            Allow,
        ),
        // Writing
        row(
            "write, advise",
            context(Advise),
            act(Agent, Effects::writes()),
            Refuse("level-too-low"),
        ),
        row(
            "write, draft",
            context(Draft),
            act(Agent, Effects::writes()),
            Allow,
        ),
        row(
            "write, make",
            context(Make),
            act(Agent, Effects::writes()),
            Allow,
        ),
        row(
            "write outside the folders",
            context(Make),
            act(Agent, Effects::writes().outside()),
            Refuse("outside-roots"),
        ),
        row(
            "a person writing at advise",
            context(Advise),
            act(Person, Effects::writes()),
            Refuse("level-too-low"),
        ),
        // Spending a known price
        row(
            "spend nothing at draft, nothing to make",
            context(Draft),
            act(Agent, Effects::spends(known(0))),
            Refuse("level-too-low"),
        ),
        row(
            "spend 0 at make",
            context(Make),
            act(Agent, Effects::spends(known(0))),
            Allow,
        ),
        row(
            "spend $0.40 with $0.50 approved",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(known(40))),
            Allow,
        ),
        row(
            "spend exactly what was approved",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(known(50))),
            Allow,
        ),
        row(
            "spend $0.60 with $0.50 approved",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(known(60))),
            Ask("needs-approval"),
        ),
        row(
            "spend $0.60 with no approval",
            context(Make),
            act(Agent, Effects::spends(known(60))),
            Ask("needs-approval"),
        ),
        row(
            "spend $0.60 when $0.60 may be spent unasked",
            Context {
                auto_spend: dollars(60),
                ..context(Make)
            },
            act(Agent, Effects::spends(known(60))),
            Allow,
        ),
        row(
            "spend $0.60 when $0.50 may be spent unasked",
            Context {
                auto_spend: dollars(50),
                ..context(Make)
            },
            act(Agent, Effects::spends(known(60))),
            Ask("needs-approval"),
        ),
        row(
            "spend at the publish level",
            context(Pub),
            act(Agent, Effects::spends(known(60))),
            Ask("needs-approval"),
        ),
        row(
            "spend more than the project has left",
            with_approval(context(Make), 100),
            act(Agent, Effects::spends(known(250))),
            Refuse("over-cap"),
        ),
        row(
            "spend more than the day has left",
            Context {
                room: Room {
                    project: dollars(200),
                    day: dollars(100),
                },
                ..with_approval(context(Make), 100)
            },
            act(Agent, Effects::spends(known(150))),
            Refuse("over-cap"),
        ),
        row(
            "spend exactly what the project has left",
            Context {
                max_approve: dollars(500),
                ..with_approval(context(Make), 200)
            },
            act(Agent, Effects::spends(known(200))),
            Allow,
        ),
        row(
            "spend one cent more than the project has left",
            Context {
                max_approve: dollars(500),
                ..with_approval(context(Make), 500)
            },
            act(Agent, Effects::spends(known(201))),
            Refuse("over-cap"),
        ),
        row(
            "an approval above the most one may be",
            with_approval(context(Make), 200),
            act(Agent, Effects::spends(known(10))),
            Refuse("approval-above-ceiling"),
        ),
        // Spending a price not known yet
        row(
            "unknown price, no approval",
            context(Make),
            act(Agent, Effects::spends(Spend::Unknown)),
            Ask("needs-approval"),
        ),
        row(
            "unknown price, approved $0.50",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(Spend::Unknown)),
            Allow,
        ),
        row(
            "unknown price, approval above the ceiling",
            with_approval(context(Make), 200),
            act(Agent, Effects::spends(Spend::Unknown)),
            Refuse("approval-above-ceiling"),
        ),
        row(
            "unknown price at draft, approved",
            with_approval(context(Draft), 50),
            act(Agent, Effects::spends(Spend::Unknown)),
            Refuse("level-too-low"),
        ),
        row(
            "unknown price at advise",
            context(Advise),
            act(Agent, Effects::spends(Spend::Unknown)),
            Refuse("level-too-low"),
        ),
        row(
            "unknown price even when some may be spent unasked",
            Context {
                auto_spend: dollars(50),
                ..context(Make)
            },
            act(Agent, Effects::spends(Spend::Unknown)),
            Ask("needs-approval"),
        ),
        // Limits and the unknown
        row(
            "an agent changes a limit, advise",
            context(Advise),
            act(
                Agent,
                Effects {
                    changes_limits: true,
                    ..Effects::nothing()
                },
            ),
            Refuse("limits-are-the-persons"),
        ),
        row(
            "an agent changes a limit, publish level",
            context(Pub),
            act(
                Agent,
                Effects {
                    changes_limits: true,
                    ..Effects::nothing()
                },
            ),
            Refuse("limits-are-the-persons"),
        ),
        row(
            "an agent changes a limit and says it was approved",
            with_approval(context(Make), 50),
            act(
                Agent,
                Effects {
                    changes_limits: true,
                    ..Effects::nothing()
                },
            ),
            Refuse("limits-are-the-persons"),
        ),
        row(
            "a person changes a limit",
            context(Make),
            act(
                Person,
                Effects {
                    changes_limits: true,
                    ..Effects::nothing()
                },
            ),
            Allow,
        ),
        row(
            "no declared effects, agent",
            context(Make),
            Action {
                name: "x".into(),
                actor: Agent,
                effects: None,
            },
            Refuse("unknown-action"),
        ),
        row(
            "no declared effects, person",
            context(Pub),
            Action {
                name: "x".into(),
                actor: Person,
                effects: None,
            },
            Refuse("unknown-action"),
        ),
        // Publishing
        row(
            "publish with permission at the publish level",
            context(Pub),
            act(Agent, ok_publish()),
            Allow,
        ),
        row(
            "publish with permission at make",
            context(Make),
            act(Agent, ok_publish()),
            Refuse("level-too-low"),
        ),
        row(
            "publish at advise",
            context(Advise),
            act(Agent, ok_publish()),
            Refuse("level-too-low"),
        ),
        row(
            "publish without the AI label",
            context(Pub),
            act(Agent, publish("main", false, true)),
            Refuse("no-ai-label"),
        ),
        row(
            "publish after a failed check",
            context(Pub),
            act(Agent, publish("main", true, false)),
            Refuse("check-failed"),
        ),
        row(
            "publish to a channel with no standing permission",
            context(Pub),
            act(Agent, publish("other", true, true)),
            Ask("no-standing-permission"),
        ),
        row(
            "publish when the day's limit is reached",
            Context {
                publishing: Publishing {
                    standing: vec!["main".into()],
                    max_per_day: 1,
                    published_today: 1,
                },
                ..context(Pub)
            },
            act(Agent, ok_publish()),
            Refuse("daily-publish-limit"),
        ),
        row(
            "publish when publishing is switched off",
            Context {
                publishing: Publishing {
                    standing: vec!["main".into()],
                    max_per_day: 0,
                    published_today: 0,
                },
                ..context(Pub)
            },
            act(Agent, ok_publish()),
            Refuse("daily-publish-limit"),
        ),
        row(
            "publish the second of three",
            Context {
                publishing: Publishing {
                    standing: vec!["main".into()],
                    max_per_day: 3,
                    published_today: 1,
                },
                ..context(Pub)
            },
            act(Agent, ok_publish()),
            Allow,
        ),
        row(
            "no label and no permission: the refusal wins",
            context(Pub),
            act(Agent, publish("other", false, true)),
            Refuse("no-ai-label"),
        ),
        row(
            "a person publishing without the label",
            context(Pub),
            act(Person, publish("main", false, true)),
            Refuse("no-ai-label"),
        ),
        // Several effects at once
        row(
            "write and spend, approved",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(Spend::Unknown)),
            Allow,
        ),
        row(
            "write and spend $0.60, not approved",
            context(Make),
            act(Agent, Effects::spends(known(60))),
            Ask("needs-approval"),
        ),
        row(
            "spend (asks) and publish without a label (refuses): the refusal wins",
            context(Pub),
            act(
                Agent,
                Effects {
                    spend: known(60),
                    publish: publish("main", false, true).publish,
                    ..Effects::writes()
                },
            ),
            Refuse("no-ai-label"),
        ),
        row(
            "spend (asks) and publish with permission: the question stays",
            context(Pub),
            act(
                Agent,
                Effects {
                    spend: known(60),
                    publish: publish("main", true, true).publish,
                    ..Effects::writes()
                },
            ),
            Ask("needs-approval"),
        ),
        row(
            "outside the folders and spending",
            with_approval(context(Make), 50),
            act(Agent, Effects::spends(known(10)).outside()),
            Refuse("outside-roots"),
        ),
        row(
            "changing a limit comes before the folder check",
            context(Make),
            act(
                Agent,
                Effects {
                    changes_limits: true,
                    reads: true,
                    places: Places::Outside,
                    ..Effects::nothing()
                },
            ),
            Refuse("limits-are-the-persons"),
        ),
    ]
}

#[test]
fn every_row_of_the_table_gets_the_answer_a_person_would_expect() {
    let rows = table();
    assert!(
        rows.len() >= 40,
        "the plan asks for at least 40 rows, there are {}",
        rows.len()
    );
    let mut wrong = Vec::new();
    for r in &rows {
        let answer = decide(&r.context, &r.action);
        if got(&answer) != r.want {
            wrong.push(format!("{}: wanted {:?}, got {:?}", r.what, r.want, answer));
        }
        // Every answer that is not a plain yes says why, in words.
        match &answer {
            Decision::Allow => {}
            Decision::Ask { reason, .. } | Decision::Refuse { reason, .. } => {
                assert!(reason.len() > 10, "{}: {reason}", r.what);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_question_names_the_price_when_it_is_known() {
    let c = context(Level::Make);
    let a = act(Actor::Agent, Effects::spends(Spend::Known(dollars(60))));
    match decide(&c, &a) {
        Decision::Ask { price, reason, .. } => {
            assert_eq!(price, Some(dollars(60)));
            assert!(reason.contains("$0.60"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
    let unknown = act(Actor::Agent, Effects::spends(Spend::Unknown));
    assert!(matches!(
        decide(&c, &unknown),
        Decision::Ask { price: None, .. }
    ));
}

#[test]
fn a_refusal_for_the_level_names_the_level_that_would_allow_it() {
    let c = context(Level::Advise);
    let answer = decide(&c, &act(Actor::Agent, Effects::writes()));
    match answer {
        Decision::Refuse { reason, rule } => {
            assert_eq!(rule, "level-too-low");
            assert!(
                reason.contains("level 1 (draft)") && reason.contains("level 0 (advise)"),
                "{reason}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_words_for_the_levels_are_the_ones_in_the_data_file() {
    let file = topslate_data::load().unwrap().policy;
    for level in Level::ALL {
        assert_eq!(file.level(level.number()).unwrap().name, level.name());
    }
    assert_eq!(Level::from_number(2), Some(Level::Make));
    assert_eq!(Level::from_number(4), None);
}

// ---- Invariants, over every combination of a small set of values ----

fn all_levels() -> [Level; 4] {
    Level::ALL
}

fn all_actions() -> Vec<Action> {
    let mut found = Vec::new();
    let publishes = [
        None,
        publish("main", true, true).publish,
        publish("main", false, true).publish,
        publish("main", true, false).publish,
        publish("other", true, true).publish,
    ];
    let spends = [
        Spend::None,
        Spend::Unknown,
        Spend::Known(Micros::ZERO),
        Spend::Known(dollars(40)),
        Spend::Known(dollars(150)),
        Spend::Known(dollars(900)),
    ];
    for actor in [Actor::Person, Actor::Agent] {
        for places in [Places::Inside, Places::Outside] {
            for reads in [false, true] {
                for writes in [false, true] {
                    for changes_limits in [false, true] {
                        for spend in spends {
                            for publish in &publishes {
                                found.push(Action {
                                    name: "x".into(),
                                    actor,
                                    effects: Some(Effects {
                                        reads,
                                        writes,
                                        spend,
                                        publish: publish.clone(),
                                        changes_limits,
                                        places,
                                    }),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    found.push(Action {
        name: "x".into(),
        actor: Actor::Agent,
        effects: None,
    });
    found
}

fn all_contexts(level: Level) -> Vec<Context> {
    let mut found = Vec::new();
    for approval in [
        None,
        Some(dollars(40)),
        Some(dollars(60)),
        Some(dollars(200)),
    ] {
        for room in [
            Room {
                project: dollars(200),
                day: dollars(500),
            },
            Room {
                project: dollars(100),
                day: dollars(500),
            },
            Room {
                project: dollars(200),
                day: dollars(30),
            },
        ] {
            for auto_spend in [Micros::ZERO, dollars(60)] {
                for today in [0, 1] {
                    found.push(Context {
                        level,
                        room,
                        approval,
                        max_approve: dollars(100),
                        auto_spend,
                        publishing: Publishing {
                            standing: vec!["main".into()],
                            max_per_day: 1,
                            published_today: today,
                        },
                    });
                }
            }
        }
    }
    found
}

/// Refusals that no level, approval or permission can undo.
const FIRM: [&str; 7] = [
    "outside-roots",
    "over-cap",
    "no-ai-label",
    "check-failed",
    "limits-are-the-persons",
    "daily-publish-limit",
    "approval-above-ceiling",
];

#[test]
fn nothing_the_rules_forbid_is_ever_allowed() {
    let actions = all_actions();
    let mut checked = 0u64;
    for level in all_levels() {
        for context in all_contexts(level) {
            for action in &actions {
                let answer = decide(&context, action);
                checked += 1;
                let effects = action.effects.as_ref();
                if answer.is_allow() {
                    let e = effects.expect("an undeclared action is never allowed");
                    // Never outside the folders.
                    assert!(
                        !(e.places == Places::Outside
                            && (e.reads
                                || e.writes
                                || e.spend != Spend::None
                                || e.publish.is_some())),
                        "{context:?} {action:?}"
                    );
                    // An agent never changes a limit.
                    assert!(
                        !(e.changes_limits && action.actor == Actor::Agent),
                        "{context:?} {action:?}"
                    );
                    // A write needs draft; a spend needs make; a publish needs publish.
                    assert!(!e.writes || level >= Level::Draft, "{context:?} {action:?}");
                    assert!(
                        e.spend == Spend::None || level >= Level::Make,
                        "{context:?} {action:?}"
                    );
                    assert!(
                        e.publish.is_none() || level >= Level::Publish,
                        "{context:?} {action:?}"
                    );
                    // A spend never goes past a limit, nor past what was allowed.
                    if let Spend::Known(price) = e.spend {
                        assert!(
                            price <= context.room.project && price <= context.room.day,
                            "{context:?} {action:?}"
                        );
                        assert!(
                            price.0 == 0
                                || price <= context.auto_spend
                                || context.approval.is_some_and(|a| price <= a),
                            "{context:?} {action:?}"
                        );
                    }
                    // An approval is never more than one may be.
                    if e.spend != Spend::None {
                        assert!(
                            context.approval.is_none_or(|a| a <= context.max_approve),
                            "{context:?} {action:?}"
                        );
                    }
                    // Publishing has the label, the checks, room in the day and a standing permission.
                    if let Some(p) = &e.publish {
                        assert!(p.ai_label && p.checks_passed, "{context:?} {action:?}");
                        assert!(
                            context.publishing.published_today < context.publishing.max_per_day,
                            "{context:?} {action:?}"
                        );
                        assert!(
                            context.publishing.standing.contains(&p.channel),
                            "{context:?} {action:?}"
                        );
                    }
                }
                // A question is only ever about money or about a channel's permission.
                if let Decision::Ask { rule, .. } = &answer {
                    assert!(
                        *rule == "needs-approval" || *rule == "no-standing-permission",
                        "{rule}"
                    );
                }
            }
        }
    }
    assert!(checked > 100_000, "{checked}");
}

#[test]
fn raising_the_level_never_undoes_a_firm_refusal_and_never_takes_away_a_yes() {
    let actions = all_actions();
    for pair in all_levels().windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let (lows, highs) = (all_contexts(low), all_contexts(high));
        for (low_context, high_context) in lows.iter().zip(&highs) {
            for action in &actions {
                let (a, b) = (decide(low_context, action), decide(high_context, action));
                if let Decision::Refuse { rule, .. } = &a
                    && FIRM.contains(rule)
                {
                    assert_eq!(
                        b.rule(),
                        Some(*rule),
                        "{rule} at {low:?} but {b:?} at {high:?}: {action:?}"
                    );
                }
                if a.is_allow() {
                    assert!(
                        b.is_allow(),
                        "allowed at {low:?} but {b:?} at {high:?}: {action:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_approval_never_turns_a_refusal_into_a_yes() {
    let actions = all_actions();
    for level in all_levels() {
        for context in all_contexts(level) {
            for action in &actions {
                let mut without = context.clone();
                without.approval = None;
                if decide(&without, action).is_refuse() {
                    assert!(
                        decide(&context, action).is_refuse(),
                        "{context:?} {action:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn reading_inside_the_folders_is_allowed_everywhere() {
    for level in all_levels() {
        for context in all_contexts(level) {
            for actor in [Actor::Person, Actor::Agent] {
                let action = act(actor, Effects::reads());
                assert!(decide(&context, &action).is_allow(), "{context:?}");
            }
        }
    }
}
