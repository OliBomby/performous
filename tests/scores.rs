use performous_core::scores::{
    self,
    ffi::{Award, Category, Entry, Filter, ResultItem},
};

fn entry(score: u32, player: u32) -> Entry {
    Entry {
        score,
        player,
        song: 0,
        level: 1,
        track: "vocals".into(),
        timestamp: 0,
    }
}

#[test]
fn top_sixteen_controls_admission_without_discarding_history() {
    let mut scores = scores::history();
    for player in 0..16 {
        scores.insert(entry(5000, player), 2000).unwrap();
    }
    assert!(!scores.qualifies(5000, 0, 1, "vocals", 2000).unwrap());
    assert!(scores.qualifies(5000, 0, 1, "Vocals", 2000).unwrap());
    assert!(scores.qualifies(5000, 0, 2, "vocals", 2000).unwrap());
    assert!(scores.qualifies(5000, 1, 1, "vocals", 2000).unwrap());
    scores.insert(entry(5000, 16), 2000).unwrap();
    scores.insert(entry(5001, 17), 2000).unwrap();
    assert_eq!(scores.entries().len(), 17);
    assert_eq!(scores.for_song(0, 1)[0], 16);
    assert_eq!(scores.for_song(0, 1)[16], 15);
    assert_eq!(scores.top(0, 1), 5001);
    assert_eq!(scores.top(0, 2), 0);
    assert!(scores.insert(entry(u32::MAX, 0), 0).is_err());
}

#[test]
fn global_order_and_optional_query_fields() {
    let mut history = scores::history();
    for (song, player, score) in [(0, 1, 5000), (1, 0, 7000), (1, 1, 5000), (2, 1, 9000)] {
        history
            .insert(
                Entry {
                    song,
                    ..entry(score, player)
                },
                0,
            )
            .unwrap();
    }
    assert_eq!(history.sorted(), [3, 1, 0, 2]);
    let mut filter = Filter {
        level: 1,
        by_player: true,
        player: 1,
        ..Default::default()
    };
    assert_eq!(history.query(filter, "vocals"), [3, 0, 2]);
    filter.maximum = 2;
    assert_eq!(history.query(filter, ""), [3]);
    filter.by_song = true;
    assert_eq!(history.query(filter, ""), [0]);
    filter.maximum = 1;
    assert!(history.query(filter, "").is_empty());
}

#[test]
fn awards_use_strict_thresholds_and_the_first_winner_of_a_tie() {
    for (category, score, expected) in [
        (Category::Singing, 499, Award::NoPlayer),
        (Category::Singing, 500, Award::ToneDeaf),
        (Category::Dancing, 99, Award::NoPlayer),
        (Category::Dancing, 100, Award::Loser),
        (Category::Band, 2000, Award::ToneDeaf),
        (Category::Dancing, 2001, Award::Amateur),
        (Category::Band, 4000, Award::Amateur),
        (Category::Singing, 4001, Award::RisingStar),
        (Category::Dancing, 6000, Award::RisingStar),
        (Category::Singing, 6001, Award::LeadSinger),
        (Category::Dancing, 8000, Award::Hoofer),
        (Category::Band, 8000, Award::Rocker),
        (Category::Singing, 8001, Award::HitSinger),
        (Category::Dancing, 8001, Award::Maniac),
        (Category::Band, 10000, Award::Virtuoso),
    ] {
        assert_eq!(
            scores::results(&[ResultItem { category, score }]).award,
            expected
        );
    }
    let results = scores::results(&[
        ResultItem {
            category: Category::Dancing,
            score: 4000,
        },
        ResultItem {
            category: Category::Singing,
            score: 8100,
        },
        ResultItem {
            category: Category::Band,
            score: 8100,
        },
        ResultItem {
            category: Category::Band,
            score: 0,
        },
    ]);
    assert_eq!(results.order, [1, 2, 0]);
    assert_eq!(results.award, Award::HitSinger);
    assert_eq!(scores::results(&[]).award, Award::NoPlayer);
    assert_eq!(scores::bar(5000, 0, 1).fraction, 0.5);
    assert_eq!(scores::bar(5000, 0, 1).x, 0.0);
    assert_eq!(scores::bar(5000, 0, 3).x, -scores::bar(5000, 2, 3).x);
}

#[test]
fn browser_groups_eight_tracks_without_limiting_players_or_reordering_ties() {
    let mut history = scores::history();
    for (track, score, player) in [
        ("Vocals", 5000, 3),
        ("Bass", 3000, 4),
        ("Vocals", 9000, 7),
        ("Vocals", 5000, 2),
    ] {
        history
            .insert(
                Entry {
                    track: track.into(),
                    timestamp: if player == 7 { 123 } else { 0 },
                    ..entry(score, player)
                },
                0,
            )
            .unwrap();
    }
    let mut text = String::new();
    for line in history.panel(0, 1) {
        let item = &history.entries()[line.index];
        line.append(
            &mut text,
            item,
            &format!("{:>10}", item.score),
            item.player == 7,
            "Zoë 夏",
            "10:30  25 Dec",
        );
    }
    assert_eq!(
        text,
        "Bass:\n      3000\tUnknown player ID: 4\n\nVocals:\n      9000\tZoë 夏 \t10:30\t\t25\tDec\n      5000\tUnknown player ID: 3\n      5000\tUnknown player ID: 2\n\n"
    );
    for i in 1..=7 {
        history
            .insert(
                Entry {
                    track: format!("Guitar {i}"),
                    ..entry(6000, 1)
                },
                0,
            )
            .unwrap();
    }
    let rows = history.panel(0, 1);
    assert_eq!(rows.len(), 8);
    assert_eq!(history.entries()[rows[7].index].track, "Guitar 7");
    assert!(history.panel(0, 2).is_empty());
}
