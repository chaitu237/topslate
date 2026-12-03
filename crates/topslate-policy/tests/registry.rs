//! What each command declares it does.

use topslate_policy::{Effects, Places, Spend, declared, declared_commands, describe_effects};

fn effects(command: &str) -> Effects {
    declared(command).unwrap_or_else(|| panic!("`{command}` declares nothing"))
}

#[test]
fn the_commands_that_spend_say_so_and_the_ones_that_only_look_do_not() {
    for spender in ["research", "generate", "run"] {
        let e = effects(spender);
        assert_eq!(e.spend, Spend::Unknown, "{spender}");
        assert!(e.writes, "{spender}");
    }
    for reader in ["status", "estimate", "doctor", "spec check"] {
        let e = effects(reader);
        assert!(
            e.reads && !e.writes && e.spend == Spend::None,
            "{reader}: {e:?}"
        );
    }
    let render = effects("render");
    assert!(render.writes && render.spend == Spend::None);
    assert_eq!(effects("commands"), Effects::nothing());
    assert!(effects("new").writes && effects("new").spend == Spend::None);
}

#[test]
fn nothing_that_publishes_exists_yet_and_everything_is_declared_inside_its_places() {
    for command in declared_commands() {
        let e = effects(command);
        assert!(e.publish.is_none(), "{command}");
        assert_eq!(e.places, Places::Inside, "{command}");
    }
}

#[test]
fn the_key_commands_are_the_persons_alone_because_they_change_what_the_program_may_spend() {
    for command in ["key set", "key test", "key delete"] {
        assert!(effects(command).changes_limits, "{command}");
    }
    for other in ["generate", "render", "status", "spec check", "mcp"] {
        assert!(!effects(other).changes_limits, "{other}");
    }
}

#[test]
fn the_declarations_are_listed_once_each_and_described_in_words() {
    let all = declared_commands();
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), all.len(), "a command is declared twice");
    assert!(all.len() >= 14, "{all:?}");
    let spends = describe_effects(&effects("generate"));
    assert!(
        spends.contains("SPENDS MONEY") && spends.contains("approval"),
        "{spends}"
    );
    assert!(
        describe_effects(&effects("status")).contains("Reads"),
        "status"
    );
    assert!(!describe_effects(&effects("status")).contains("SPENDS"));
    assert!(
        describe_effects(&effects("key set")).contains("only the person"),
        "key set"
    );
    assert!(describe_effects(&Effects::nothing()).contains("nothing"));
}
