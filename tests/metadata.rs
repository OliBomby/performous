use performous_core::charts::{ini_header, stepmania, txt_header};

#[test]
fn ultrastar_consumes_headers_up_to_the_first_note() {
    let source = "#TITLE: : Song\r\n#artist: Artist\n#P1: A\n#duetsingerp2:B\n#GAP:-1500,5 ms\n#BPM:120.5\n#YEAR: +1987x\n#RELATIVE:yEs\n#AUDIO:a\n#MP3:b\n#VOCALS:v\n#INSTRUMENTAL:i\n: 0 2 3 foo\nE";
    let mut line = 0;
    let meta = txt_header(source, &mut line, false, false).unwrap();
    assert_eq!(line, 13);
    assert_eq!(&source[meta.body..], ": 0 2 3 foo\nE");
    assert_eq!(meta.title, "Song");
    assert_eq!(meta.artist, "Artist");
    assert_eq!(meta.first, "A");
    assert_eq!(meta.second, "B");
    assert_eq!(meta.audio, "b");
    assert_eq!(meta.vocals, "v");
    assert_eq!(meta.instrumental, "i");
    assert_eq!(meta.year, 1987);
    assert_eq!(meta.gap, -1500.5 * 1e-3);
    assert_eq!(meta.bpm, 120.5);
    assert!(meta.relative);
    assert!(meta.preview_start.is_nan());
    let full = txt_header(source, &mut 0, true, false).unwrap();
    assert!(full.title.is_empty());
    assert_eq!(full.body, meta.body);
    assert_eq!(full.second, meta.second);
    assert_eq!(full.gap, meta.gap);
}

#[test]
fn malformed_header_keeps_the_line_number() {
    for field in [
        "#BPM:1.0e",
        "#BPM:nan",
        "#BPM:1e90",
        "#RELATIVE:true",
        "#YEAR:2147483648",
        "#BROKEN",
    ] {
        let mut line = 0;
        assert!(txt_header(&format!("#TITLE:X\n\n{field}"), &mut line, false, false).is_err());
        assert_eq!(line, 3);
    }
}

#[test]
fn ini_converts_milliseconds_and_stops_at_another_section() {
    let mut line = 0;
    let h = ini_header("[Song]\nname=<b>Test</b>\nartist=Demo\nfrets=Us\nvideo_start_time=-3700\npreview_start_time=4,5e3\ndelay=750\n[other]\nname=Wrong",&mut line).unwrap();
    assert_eq!(line, 8);
    assert_eq!(h.title, "Test");
    assert_eq!(h.creator, "Us");
    assert_eq!(h.start, 0.75);
    assert_eq!(h.video_gap, -3.7);
    assert_eq!(h.preview_start, 4.5);
}

#[test]
fn stepmania_continuations_repeated_tempos_stops_and_beats() {
    let input = "#TITLE:T;\n#ARTIST:A;\n#OFFSET:-0.125;\n#BPMS:0=120,\n4=240,4=90;\n#STOPS:2=1.5,4=2;\n#NOTES:\ndance-single:\nname:\nEasy:\n1:\n0:\n1000\n0100\n;\n";
    let header = stepmania(input, &mut 0, &[], false).unwrap();
    assert_eq!(header.meta.title, "T");
    assert_eq!(header.tempos.len(), 2);
    assert_eq!(header.tempos[1].step, 0.125);
    assert_eq!(header.stops[0].begin, 1.125);
    assert_eq!(header.stops[1].duration, 2.0);
    let chart = stepmania(input, &mut 0, &header.tempos[..1], true).unwrap();
    assert!(chart.meta.title.is_empty());
    assert_eq!(chart.tracks[0].arrows[0].begin, 0.0);
    assert_eq!(chart.tracks[0].arrows[1].begin, 1.0625);
    assert_eq!(
        chart.beats,
        [0.125, 0.625, 1.125, 1.625, 2.125, 2.625, 3.125, 3.625]
    );
}
