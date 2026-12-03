//! Our own icon set (E10): small line drawings on a 24 by 24 grid, kept as data in
//! `data/ui/icons.toml`. This checks that each one is a well-formed path inside the grid, that
//! none is empty or a copy of another, and that every icon the app asks for exists.

const ICONS: &str = include_str!("../../../data/ui/icons.toml");

/// The icons the shell and screens use. Add a name here when the app starts using it.
const USED: [&str; 27] = [
    "home", "create", "generate", "studio", "library", "models", "queue", "settings", "search",
    "coin", "play", "pause", "plus", "x", "check", "undo", "redo", "loader", "key", "command",
    "mic", "scissors", "alert", "bulb", "script", "photo", "link",
];

fn table() -> toml::Table {
    ICONS
        .parse::<toml::Table>()
        .expect("icons.toml is valid TOML")
}

/// The numbers of a path, checked to lie on the grid: a number after an absolute command (capital
/// letter) is a place on the grid; after a relative one (lower case) it is a step, at most the grid's
/// own size. (Arc flags are single digits and pass either way.)
fn numbers_in_grid(name: &str, path: &str) {
    let mut number = String::new();
    let mut relative = false;
    let check = |number: &mut String, relative: bool| {
        if !number.is_empty() {
            let value: f64 = number
                .parse()
                .unwrap_or_else(|_| panic!("{name}: {number:?} is not a number"));
            let (low, high) = if relative {
                (-24.0, 24.0)
            } else {
                (-1.0, 25.0)
            };
            assert!(
                (low..=high).contains(&value),
                "{name}: {value} is off the 24 by 24 grid"
            );
            number.clear();
        }
    };
    for c in path.chars() {
        match c {
            '0'..='9' | '.' => number.push(c),
            '-' => {
                check(&mut number, relative);
                number.push(c);
            }
            ' ' | ',' => check(&mut number, relative),
            'M' | 'L' | 'H' | 'V' | 'C' | 'S' | 'Q' | 'A' | 'Z' => {
                check(&mut number, relative);
                relative = false;
            }
            'm' | 'l' | 'h' | 'v' | 'c' | 's' | 'q' | 'a' | 'z' => {
                check(&mut number, relative);
                relative = true;
            }
            other => panic!("{name}: {other:?} is not path syntax"),
        }
    }
    check(&mut number, relative);
}

#[test]
fn every_icon_the_app_uses_exists() {
    let icons = table();
    let icons = icons["icon"].as_table().expect("an [icon] table");
    for name in USED {
        assert!(
            icons.contains_key(name),
            "icon {name:?} is missing from icons.toml"
        );
    }
}

#[test]
fn every_icon_is_a_well_formed_path_on_the_grid_and_none_is_a_copy() {
    let icons = table();
    let icons = icons["icon"].as_table().expect("an [icon] table");
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (name, value) in icons {
        let path = value
            .as_str()
            .unwrap_or_else(|| panic!("{name} is not a string"));
        assert!(
            path.trim_start().starts_with(['M', 'm']),
            "{name} must start with a move"
        );
        assert!(path.len() > 8, "{name} is empty");
        numbers_in_grid(name, path);
        if let Some((other, _)) = seen.iter().find(|(_, p)| *p == path) {
            panic!("{name} is the same drawing as {other}");
        }
        seen.push((name, path));
    }
}
