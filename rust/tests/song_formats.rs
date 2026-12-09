use performous::songs::{SongFormat, detect_format};

#[test]
fn detects_supported_song_headers() {
    assert_eq!(
        detect_format("#TITLE:Example\n#ARTIST:Band\n"),
        SongFormat::UltraStar
    );
    assert_eq!(
        detect_format("#TITLE:Example;\n#NOTES:\n"),
        SongFormat::StepMania
    );
    assert_eq!(
        detect_format("[song]\nname = Example\n"),
        SongFormat::FretsOnFire
    );
    assert_eq!(
        detect_format("<?xml version=\"1.0\"?><MELODY/>"),
        SongFormat::SingStar
    );
    assert_eq!(
        detect_format("#TITLE:ambiguous;\n#ARTIST:Band;"),
        SongFormat::StepMania
    );
    assert_eq!(
        detect_format("; comment\n[song] ; exported\nname=Test"),
        SongFormat::FretsOnFire
    );
}

#[test]
fn ultrastar_parses_header_and_timed_notes() {
    use performous::songs::{LoadStatus, Song};
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-song-{id}.txt"));
    let audio = path.with_extension("mp3");
    fs::write(&audio, b"audio").unwrap();
    fs::write(
        &path,
        format!("#TITLE:Example\n#ARTIST:Band\n#MP3:{}\n#BPM:120\n#GAP:500\n: 0 4 60 hello\n: 4 4 61  world\nE\n",audio.display()),
    )
    .unwrap();
    let mut song = Song::from_path(&path).unwrap();
    assert_eq!(song.status, LoadStatus::Header);
    assert!(song.has_vocals());
    assert!(song.vocal_tracks.get("Vocals").unwrap().notes.is_empty());
    song.load_notes().unwrap();
    let track = song.vocal_tracks.get("Vocals").unwrap();
    assert_eq!(track.notes.len(), 2);
    assert_eq!(track.notes[0].pitch, 60);
    assert_eq!(track.notes[0].syllable, "hello");
    assert_eq!(track.notes[1].pitch, 61);
    assert_eq!(track.notes[1].syllable, " world");
    assert_eq!(track.notes[0].begin, 0.5);
    assert_eq!(track.notes[0].end, 1.0);
    assert_eq!(track.notes[1].begin, 1.0);
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(audio);
}

#[test]
fn ultrastar_flags_a_missing_required_audio_file() {
    use performous::songs::{LoadStatus, Song};
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-missing-audio-{id}.txt"));
    fs::write(
        &path,
        "#TITLE:Missing\n#ARTIST:Band\n#MP3:missing.mp3\n#BPM:120\n",
    )
    .unwrap();
    let mut song = Song::from_path(&path).unwrap();
    assert_eq!(song.status, LoadStatus::ParserError);
    song.load_notes().unwrap();
    assert_eq!(song.status, LoadStatus::ParserError);
    let _ = fs::remove_file(path);
}

#[test]
fn song_text_decoding_is_independent_of_host_locale() {
    use performous::songs::Song;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-cp1252-{id}.txt"));
    let audio = path.with_extension("mp3");
    fs::write(&audio, b"audio").unwrap();
    let mut bytes = format!(
        "#TITLE:Caf\u{e9}\n#ARTIST:Band\n#MP3:{}\n#BPM:120\n",
        audio.display()
    )
    .into_bytes();
    // Replace the UTF-8 `é` with its Windows-1252 single-byte encoding.
    let utf8 = [0xc3, 0xa9];
    let pos = bytes.windows(2).position(|w| w == utf8).unwrap();
    bytes.splice(pos..pos + 2, [0xe9]);
    fs::write(&path, bytes).unwrap();
    let song = Song::from_path(&path).unwrap();
    assert_eq!(song.title, "Café");
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(audio);
}

#[test]
fn stepmania_decodes_holds_and_stops() {
    use performous::songs::Song;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-sm-{id}.sm"));
    fs::write(&path, "#TITLE:Steps;\n#ARTIST:Band;\n#OFFSET:0.5;\n#BPMS:0=120,4=240;\n#STOPS:2=1.25;\n#NOTES:dance-single::Hard:1:0,0,0,0,0:\n2000\n0000\n3000\n0000;\n").unwrap();
    let mut song = Song::from_path(&path).unwrap();
    let chart = song.dance_tracks.values().next().unwrap();
    assert!(chart.notes.is_empty());
    song.load_notes().unwrap();
    let chart = song.dance_tracks.values().next().unwrap();
    assert_eq!(chart.notes.len(), 1);
    assert_eq!(chart.notes[0].kind, performous::songs::NoteKind::HoldBegin);
    assert_eq!(chart.notes[0].begin, -0.5);
    assert!(chart.notes[0].end > chart.notes[0].begin);
    assert_eq!(song.stops.len(), 1);
    let _ = fs::remove_file(path);
}

#[test]
fn frets_on_fire_midi_parses_notes_and_big_rock_ending() {
    use performous::songs::Song;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("performous-midi-{id}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("song.ini"), "[song]\nname=Test\nartist=Band\n").unwrap();
    let mut track = Vec::new();
    track.extend([0, 0xff, 0x03, 11]);
    track.extend(b"PART GUITAR");
    let section = b"[section big_rock_ending]";
    track.extend([0, 0xff, 0x01, section.len() as u8]);
    track.extend(section);
    track.extend([0, 0x90, 60, 100]);
    track.extend([0x83, 0x60, 0x80, 60, 0]);
    track.extend([0, 0xff, 0x2f, 0]);
    let mut conductor = vec![0, 0xff, 0x2f, 0];
    let mut midi = b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0".to_vec();
    for data in [&mut conductor, &mut track] {
        midi.extend(b"MTrk");
        midi.extend((data.len() as u32).to_be_bytes());
        midi.append(data);
    }
    fs::write(dir.join("notes.mid"), midi).unwrap();
    let mut song = Song::from_path(dir.join("song.ini")).unwrap();
    song.load_notes().unwrap();
    assert!(song.has_bre);
    let chart = song.instrument_tracks.get("Guitar").unwrap();
    assert_eq!(chart.notes.len(), 1);
    assert_eq!(chart.notes[0].pitch, 60);
    assert!((chart.notes[0].end - 0.5).abs() < 0.001);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn ultrastar_duet_merges_tracks_in_source_order() {
    use performous::songs::Song;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-duet-{id}.txt"));
    let audio = path.with_extension("mp3");
    fs::write(&audio, b"audio").unwrap();
    fs::write(&path, format!("#TITLE:Prisoner\n#ARTIST:Miley Cyrus and Dua Lipa\n#MP3:{}\n#BPM:253.37\n#GAP:4257\n#DUETSINGERP1:Miley Cyrus\n#DUETSINGERP2:Dua Lipa\nP 1\n: 0 2 5 Pris\n: 4 2 5 on\n: 7 5 3 er\n- 20\nP 2\n: 20 2 6 Strung\n: 24 3 6  out\n- 40\nE\n",audio.display())).unwrap();
    let mut song = Song::from_path(&path).unwrap();
    song.load_notes().unwrap();
    assert_eq!(song.vocal_tracks["Vocals"].name, "Miley Cyrus");
    assert_eq!(song.vocal_tracks["Vocals backing"].name, "Dua Lipa");
    let together = &song.vocal_tracks["Together"].notes;
    assert_eq!(
        together
            .iter()
            .filter(|n| n.kind == performous::songs::NoteKind::Normal)
            .count(),
        5
    );
    assert_eq!(together.first().unwrap().pitch, 5);
    assert_eq!(
        together
            .iter()
            .rfind(|n| n.kind == performous::songs::NoteKind::Normal)
            .unwrap()
            .pitch,
        6
    );
    assert!(
        together
            .windows(2)
            .all(|pair| !performous::songs::note_lt_begin(&pair[1], &pair[0]))
    );
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(audio);
}

#[test]
fn singstar_parses_nested_comments_timing_sections_and_lyrics() {
    use performous::songs::{NoteKind, Song};
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-singstar-{id}.xml"));
    let xml = "<?xml version=\"1.0\"?><ROOT><MELODY Resolution=\"Semiquaver\" Tempo=\"120\"><!--Artist: The Singer--><!--Title: Example--><TRACK Name=\"Player1\" Artist=\"Singer One\"><SENTENCE Part=\"Verse 1\" Singer=\"Solo 1\"><NOTE MidiNote=\"60\" Duration=\"4\" Lyric=\"hello-\"/><NOTE MidiNote=\"62\" Duration=\"4\" Lyric=\"world -\"/></SENTENCE></TRACK></MELODY></ROOT>";
    fs::write(&path, xml).unwrap();
    let mut song = Song::from_path(&path).unwrap();
    assert_eq!(song.title, "Example");
    assert_eq!(song.artist, "The Singer");
    song.load_notes().unwrap();
    let track = &song.vocal_tracks["Player1"].notes;
    assert_eq!(track.len(), 2);
    assert_eq!(track[0].kind, NoteKind::Normal);
    assert_eq!(track[0].begin, 0.0);
    assert_eq!(track[0].end, 0.5);
    assert_eq!(track[0].syllable, "hello~");
    assert_eq!(track[1].syllable, "world");
    assert_eq!(song.sections[0], ("Verse 1".into(), 0.0));
    let _ = fs::remove_file(path);
}

#[test]
fn singstar_missing_tempo_is_a_parse_error() {
    use performous::songs::Song;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("performous-no-tempo-{id}.xml"));
    fs::write(
        &path,
        "<?xml version=\"1.0\"?><!--Artist: a--><!--Title: b--><MELODY Resolution=\"Semiquaver\"/>",
    )
    .unwrap();
    assert!(Song::from_path(&path).is_err());
    let _ = fs::remove_file(path);
}

#[test]
fn legacy_song_cache_reuses_current_entries_and_reparses_stale_ones() {
    use performous::songs::SongLibrary;
    use std::{fs, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("performous-cache-{id}"));
    fs::create_dir_all(&root).unwrap();
    let song_path = root.join("song.txt");
    let audio = root.join("song.mp3");
    let cache = root.join("songs.json");
    fs::write(&audio, b"audio").unwrap();
    fs::write(
        &song_path,
        format!(
            "#TITLE:Disk Title\n#ARTIST:Band\n#MP3:{}\n#BPM:120\n: 0 1 60 word\nE\n",
            audio.display()
        ),
    )
    .unwrap();
    let original = SongLibrary::discover([root.clone()]);
    assert_eq!(original.songs.len(), 1);
    original.write_cache(&cache).unwrap();
    original.write_cache(&cache).unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
    json[0]["title"] = "Cached Title".into();
    fs::write(&cache, serde_json::to_vec(&json).unwrap()).unwrap();
    let cached = SongLibrary::discover_cached([root.clone()], &cache);
    assert_eq!(cached.songs[0].title, "Cached Title");
    json[0]["mtime"] = 1.into();
    json[0]["title"] = "Stale Title".into();
    fs::write(&cache, serde_json::to_vec(&json).unwrap()).unwrap();
    let fresh = SongLibrary::discover_cached([root.clone()], &cache);
    assert_eq!(fresh.songs[0].title, "Disk Title");
    let _ = fs::remove_dir_all(root);
}
