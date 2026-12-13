use performous_core::profiles::new_profiles;

#[test]
fn filter_keeps_the_first_matching_name_or_returns_to_the_start() {
    let mut players = new_profiles();
    for (id, name) in [(4, "A"), (6, "B"), (5, "B")] {
        players.add(name.into(), String::new(), true, id);
    }
    assert!(players.dirty());
    players.apply_filter(&players.ordered());
    assert_eq!(players.advance(-1), 2);
    assert_eq!(players.at(-1)[0].id, 6);
    assert_eq!(players.apply_filter(&[0, 2, 1]), 1);
    assert_eq!(players.apply_filter(&[0, usize::MAX]), 0);
    assert_eq!(players.count(), 1);
    assert_eq!(players.at(isize::MIN)[0].id, 4);
    assert_eq!(players.advance(isize::MAX), 0);
    assert_eq!(players.apply_filter(&[]), 0);
    assert!(players.at(0).is_empty());
    assert!(!players.dirty());
}
