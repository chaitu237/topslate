use crate::{Action, Actor, Context, Decision, Level, Places, Spend};

fn refuse(rule: &'static str, reason: String) -> Decision {
    Decision::Refuse { reason, rule }
}

fn needs(action: &Action, level: Level, now: Level) -> Decision {
    refuse(
        "level-too-low",
        format!(
            "`{}` needs level {} ({}); this is level {} ({})",
            action.name,
            level.number(),
            level.name(),
            now.number(),
            now.name()
        ),
    )
}

/// Decides one action. The rules, in order; a refusal at any stage is final, and an ask is kept
/// while the later stages are checked for a refusal:
///
/// 1. no declared effects: refuse. An agent that changes limits: refuse.
/// 2. a place outside the folders: refuse.
/// 3. a write below `Draft`, a spend below `Make`, a publish below `Publish`: refuse.
/// 4. spending (see `spend`).
/// 5. publishing (see `publish`).
/// 6. otherwise allow.
pub fn decide(context: &Context, action: &Action) -> Decision {
    let Some(effects) = &action.effects else {
        return refuse(
            "unknown-action",
            format!(
                "`{}` has no declared effects, so it is not allowed",
                action.name
            ),
        );
    };
    if effects.changes_limits && action.actor == Actor::Agent {
        return refuse(
            "limits-are-the-persons",
            format!(
                "`{}` would change a limit, a level or a folder; only the person does that, on the command line",
                action.name
            ),
        );
    }
    if effects.places == Places::Outside && effects.touches_a_place() {
        return refuse(
            "outside-roots",
            format!("`{}` is not inside a folder that may be used", action.name),
        );
    }
    if effects.writes && context.level < Level::Draft {
        return needs(action, Level::Draft, context.level);
    }
    if effects.spend != Spend::None && context.level < Level::Make {
        return needs(action, Level::Make, context.level);
    }
    if effects.publish.is_some() && context.level < Level::Publish {
        return needs(action, Level::Publish, context.level);
    }

    let mut asked: Option<Decision> = None;
    for stage in [spend(context, action), publish(context, action)] {
        match stage {
            Decision::Refuse { .. } => return stage,
            Decision::Ask { .. } if asked.is_none() => asked = Some(stage),
            _ => {}
        }
    }
    asked.unwrap_or(Decision::Allow)
}

fn spend(context: &Context, action: &Action) -> Decision {
    let Some(effects) = &action.effects else {
        return Decision::Allow;
    };
    if effects.spend == Spend::None {
        return Decision::Allow;
    }
    if let Spend::Known(price) = effects.spend
        && (price > context.room.project || price > context.room.day)
    {
        return refuse(
            "over-cap",
            format!(
                "`{}` would cost {price}, which is more than the {} left under the project limit and the {} left under the day limit; no approval raises a limit",
                action.name, context.room.project, context.room.day
            ),
        );
    }
    if let Some(approval) = context.approval
        && approval > context.max_approve
    {
        return refuse(
            "approval-above-ceiling",
            format!(
                "an approval of {approval} is more than the {} one approval may be",
                context.max_approve
            ),
        );
    }
    match effects.spend {
        Spend::Known(price) => {
            let covered = price.0 == 0
                || price <= context.auto_spend
                || context.approval.is_some_and(|a| price <= a);
            if covered {
                Decision::Allow
            } else {
                Decision::Ask {
                    price: Some(price),
                    reason: format!(
                        "`{}` would spend about {price}; a person must approve it",
                        action.name
                    ),
                    rule: "needs-approval",
                }
            }
        }
        _ => {
            if context.approval.is_some() {
                Decision::Allow
            } else {
                Decision::Ask {
                    price: None,
                    reason: format!(
                        "`{}` may spend money and its price is not known yet; it needs an approval",
                        action.name
                    ),
                    rule: "needs-approval",
                }
            }
        }
    }
}

fn publish(context: &Context, action: &Action) -> Decision {
    let Some(publish) = action.effects.as_ref().and_then(|e| e.publish.as_ref()) else {
        return Decision::Allow;
    };
    if !publish.ai_label {
        return refuse(
            "no-ai-label",
            format!(
                "`{}` would publish to {} without the AI-content label",
                action.name, publish.channel
            ),
        );
    }
    if !publish.checks_passed {
        return refuse(
            "check-failed",
            format!(
                "`{}` would publish after a failed research, voice or sameness check",
                action.name
            ),
        );
    }
    if context.publishing.published_today >= context.publishing.max_per_day {
        return refuse(
            "daily-publish-limit",
            format!(
                "{} of {} items have been published today",
                context.publishing.published_today, context.publishing.max_per_day
            ),
        );
    }
    if !context.publishing.standing.contains(&publish.channel) {
        return Decision::Ask {
            price: None,
            reason: format!(
                "there is no standing permission to publish to {}; a person must confirm",
                publish.channel
            ),
            rule: "no-standing-permission",
        };
    }
    Decision::Allow
}
