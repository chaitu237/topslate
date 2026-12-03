//! The job schedule comes from the provider's data file.

use topslate_pipeline::schedule_for;

#[test]
fn the_schedule_comes_from_the_providers_data_file() {
    let raw = include_str!("../../../data/providers/gemini.toml");
    let file = topslate_data::parse_provider(&raw.replace(
        "max_timed_minutes = 30\nseconds = 10\nrequests_per_minute = 0",
        "max_timed_minutes = 30\nseconds = 10\nrequests_per_minute = 30",
    ))
    .unwrap();

    let real = schedule_for(&file, "gemini");
    assert_eq!(real.at_once, 8);
    assert_eq!(real.per_minute.get("gemini-3.5-transcribe"), Some(&30));
    assert_eq!(real.per_minute.get("lyria-3.5"), Some(&0));

    // Stand-ins run as many at once, but a real provider's spacing is not theirs.
    let stand_in = schedule_for(&file, "stand-in");
    assert_eq!(stand_in.at_once, 8);
    assert!(stand_in.per_minute.is_empty());
}
