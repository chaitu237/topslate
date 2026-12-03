use topslate_spec::VideoSpec;

const PROTO: &str = include_str!("fixtures/prototype.video.spec.md");

#[test]
fn narration_edit_changes_script_not_brief() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone();
    b.front.scenes[0].narration.push('!');
    assert_ne!(a.script_digest(), b.script_digest());
    assert_eq!(a.brief_digest(), b.brief_digest());
}

#[test]
fn thesis_edit_changes_brief_not_script() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone();
    b.front.creator_thesis.push_str(" More.");
    assert_ne!(a.brief_digest(), b.brief_digest());
    assert_eq!(a.script_digest(), b.script_digest());
}

#[test]
fn schedule_and_platforms_change_neither() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone();
    b.front.schedule.cron = "0 9 * * *".into();
    b.front.target_platforms.pop();
    assert_eq!(
        (a.brief_digest(), a.script_digest()),
        (b.brief_digest(), b.script_digest())
    );
}

#[test]
fn digests_are_64_lowercase_hex() {
    let d = VideoSpec::parse(PROTO).unwrap().script_digest();
    assert_eq!(d.as_str().len(), 64);
    assert!(
        d.as_str()
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    );
}

#[test]
fn approval_pins_the_script_and_goes_stale_on_edit() {
    let mut s = VideoSpec::parse(PROTO).unwrap();
    assert!(!s.is_approved());
    let before = s.script_digest();
    s.approve("producer@example.com", "2026-11-12T10:00:00Z");
    assert_eq!(s.script_digest(), before);
    assert!(s.is_approved());
    let again = VideoSpec::parse(&s.to_markdown()).unwrap();
    assert!(again.is_approved());
    s.front.scenes[0].narration.push('!');
    assert!(!s.is_approved());
}

#[test]
fn approved_status_without_a_pin_does_not_count() {
    let raw = PROTO.replace("status: pending", "status: approved");
    assert!(!VideoSpec::parse(&raw).unwrap().is_approved());
}

#[test]
fn sign_off_not_required_counts_as_approved() {
    let raw = PROTO.replace(
        "require_human_signoff: true",
        "require_human_signoff: false",
    );
    assert!(VideoSpec::parse(&raw).unwrap().is_approved());
}
