use talk_core::pieces::{FRAMES_A_SECOND, end_of_piece};

fn talk(parts: &[(f32, f32)]) -> Vec<f32> {
    parts.iter().flat_map(|&(seconds, loud)| vec![loud; (seconds * FRAMES_A_SECOND as f32) as usize]).collect()
}

fn seconds(end: Option<usize>) -> Option<f32> {
    end.map(|frame| frame as f32 / FRAMES_A_SECOND as f32)
}

#[test]
fn a_piece_ends_in_the_first_pause_after_ten_seconds() {
    let sound = talk(&[(4.0, 0.7), (1.0, 0.1), (7.0, 0.7), (1.0, 0.1), (2.0, 0.7)]);
    let end = seconds(end_of_piece(&sound)).unwrap();
    assert!((12.0..13.0).contains(&end), "{end}");
}

#[test]
fn it_waits_as_long_as_nobody_pauses() {
    assert_eq!(end_of_piece(&talk(&[(9.0, 0.7), (0.9, 0.1)])), None, "too short");
    assert_eq!(end_of_piece(&talk(&[(20.0, 0.7)])), None, "no pause yet");
    assert_eq!(end_of_piece(&talk(&[(12.0, 0.7), (0.2, 0.1), (3.0, 0.7)])), None, "a breath is no pause");
}

#[test]
fn after_twenty_five_seconds_the_quietest_moment_has_to_do() {
    let sound = talk(&[(17.0, 0.7), (0.3, 0.5), (7.8, 0.7)]);
    let end = seconds(end_of_piece(&sound)).unwrap();
    assert!((16.8..17.5).contains(&end), "{end}");
}

#[test]
fn a_noisy_room_has_pauses_too_and_silence_ends_after_ten_seconds() {
    let noisy = talk(&[(11.0, 0.8), (0.8, 0.35), (1.0, 0.8)]);
    assert!((11.0..11.8).contains(&seconds(end_of_piece(&noisy)).unwrap()));
    assert!((10.0..11.0).contains(&seconds(end_of_piece(&talk(&[(12.0, 0.0)]))).unwrap()));
}

#[test]
fn it_waits_until_the_pause_is_really_there() {
    // In a recording the frames come one by one, so at first only the beginning of a pause is there.
    for pause in [8, 12, 40] {
        let mut whole = vec![0.8; 11 * FRAMES_A_SECOND];
        whole.extend(vec![0.0; pause]);
        whole.extend(vec![0.8; 11 * FRAMES_A_SECOND]);
        let cut = (1..=whole.len()).find_map(|now| end_of_piece(&whole[..now])).unwrap();
        let quiet = 11 * FRAMES_A_SECOND + 2..11 * FRAMES_A_SECOND + pause - 2;
        assert!(quiet.contains(&cut), "a pause of {pause} frames is cut at {cut}, not in {quiet:?}");
    }
}
