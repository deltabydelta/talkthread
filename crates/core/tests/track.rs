use talk_core::pieces::{Bit, FRAMES_A_SECOND, Track, both};

/// Sound as a device gives it: bits of a tenth of a second, each with its time on the clock of the computer.
fn feed(track: &mut Track, from: f64, to: f64, value: f32) {
    let long = track.rate as usize / 10 * track.channels;
    for n in 0..((to - from) * 10.0).round() as usize {
        let at = from + n as f64 / 10.0;
        track.hear(&[Bit { at, samples: vec![value; long] }], at + 0.1);
    }
}

/// When the sound becomes loud, in seconds since the piece began.
fn begins(sound: &[f32], track: &Track) -> f64 {
    sound.iter().position(|&s| s > 0.0).unwrap() as f64 / (track.rate as usize * track.channels) as f64
}

#[test]
fn a_side_that_gives_nothing_for_a_while_stays_in_step() {
    let mut mac = Track::new(2, 48000, 100.0);
    for tenth in 1..=50 {
        mac.hear(&[], 100.0 + f64::from(tenth) / 10.0); // the Mac plays nothing, and gives nothing
    }
    assert!(mac.loudness().len() >= 4 * FRAMES_A_SECOND, "the pause can be seen before anything comes");
    feed(&mut mac, 105.013, 107.013, 0.5);
    let sound = mac.cut(usize::MAX);
    assert!((begins(&sound, &mac) - 5.013).abs() < 0.001, "{}", begins(&sound, &mac));
}

#[test]
fn a_late_delivery_is_no_gap() {
    let mut track = Track::new(1, 44100, 0.0);
    track.hear(&[], 0.4);
    feed(&mut track, 0.0, 0.5, 0.5);
    let sound = track.cut(usize::MAX);
    assert!(sound.len() == 22050 && sound.iter().all(|&s| s == 0.5));
}

#[test]
fn a_device_whose_clock_is_fast_does_not_run_away() {
    let mut track = Track::new(1, 16000, 0.0);
    for n in 0..1000 {
        let at = f64::from(n) / 10.0;
        track.hear(&[Bit { at, samples: vec![0.5; 1601] }], at + 0.1); // one of 1600 too much
    }
    let long = track.cut(usize::MAX).len();
    assert!(long.abs_diff(1_600_000) < 500, "{long}");
}

#[test]
fn sound_from_before_the_piece_is_left_out() {
    let mut track = Track::new(1, 16000, 10.0);
    track.hear(&[Bit { at: 9.95, samples: vec![0.5; 1600] }], 10.05);
    assert_eq!(track.cut(usize::MAX).len(), 800);
}

#[test]
fn cutting_leaves_the_rest_for_the_next_piece() {
    for rate in [16000, 22050, 44100, 48000] {
        let mut track = Track::new(1, rate, 7.0);
        feed(&mut track, 7.0, 9.0, 0.5);
        feed(&mut track, 9.0, 10.0, 0.0);
        let first = track.cut(FRAMES_A_SECOND);
        assert!(first.len().abs_diff(rate as usize) <= 1, "{rate}");
        assert_eq!(track.loudness().len(), 2 * FRAMES_A_SECOND);
        assert!(track.loudness()[0] > 0.9 && *track.loudness().last().unwrap() < 0.1);
        feed(&mut track, 10.0, 11.0, 0.5); // the time goes on in the rest
        let rest = track.cut(usize::MAX);
        assert!(rest.len().abs_diff(3 * rate as usize) <= rate as usize / 50, "{rate}: {}", rest.len());
        assert!(track.loudness().is_empty() && track.cut(usize::MAX).is_empty());
    }
}

#[test]
fn a_pause_is_only_where_both_sides_are_quiet() {
    assert_eq!(both(&[0.1, 0.8, 0.2], &[0.7, 0.1]), [0.7, 0.8]);
}
