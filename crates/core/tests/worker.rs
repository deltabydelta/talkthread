use serde_json::json;
use std::path::Path;
use std::time::Duration;
use talk_core::worker::Worker;

const LIMIT: Duration = Duration::from_secs(5);

/// A helper made of shell lines. `$$` is its process number, so a test can see whether it is still the same one.
fn helper(folder: &Path, answers: &str) -> Worker {
    let script = format!("echo '{{\"ready\":true}}'; while read -r line; do {answers}; done");
    Worker::new("/bin/bash".into(), vec!["-c".into(), script.into()], folder.join("helper.log"))
}

#[test]
fn it_answers_and_stays_for_the_next_question() {
    let folder = tempfile::tempdir().unwrap();
    let worker = helper(folder.path(), r#"echo "{\"asked\":$line,\"by\":$$}""#);
    let first = worker.ask(&json!({"n": 1}), &[], LIMIT).unwrap();
    let second = worker.ask(&json!({"n": 2}), &[], LIMIT).unwrap();
    assert_eq!((&first["asked"]["n"], &second["asked"]["n"]), (&json!(1), &json!(2)));
    assert_eq!(first["by"], second["by"]);
}

#[test]
fn the_sound_goes_after_the_question() {
    let folder = tempfile::tempdir().unwrap();
    let worker = helper(folder.path(), r#"sound=$(head -c 5); echo "{\"sound\":\"$sound\"}""#);
    assert_eq!(worker.ask(&json!({}), b"hello", LIMIT).unwrap()["sound"], "hello");
}

#[test]
fn one_that_ended_is_started_again() {
    let folder = tempfile::tempdir().unwrap();
    let worker = helper(folder.path(), r#"echo "{\"by\":$$}"; exit"#);
    let first = worker.ask(&json!({}), &[], LIMIT).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let second = worker.ask(&json!({}), &[], LIMIT).unwrap();
    assert_ne!(first["by"], second["by"]);
}

#[test]
fn one_that_hangs_is_ended() {
    let folder = tempfile::tempdir().unwrap();
    let worker = helper(folder.path(), "exec sleep 60");
    let start = std::time::Instant::now();
    let problem = worker.ask(&json!({}), &[], Duration::from_millis(300)).unwrap_err();
    assert!(problem.contains("too long"), "{problem}");
    assert!(start.elapsed() < LIMIT);
}

#[test]
fn it_rests_when_nobody_asks() {
    let folder = tempfile::tempdir().unwrap();
    let worker = helper(folder.path(), r#"echo "{\"by\":$$}""#);
    let first = worker.ask(&json!({}), &[], LIMIT).unwrap();
    worker.rest(Duration::from_secs(60));
    assert_eq!(worker.ask(&json!({}), &[], LIMIT).unwrap()["by"], first["by"]);
    worker.rest(Duration::ZERO);
    assert_ne!(worker.ask(&json!({}), &[], LIMIT).unwrap()["by"], first["by"]);
}

#[test]
fn one_that_cannot_start_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let log = folder.path().join("log");
    let worker = Worker::new("/bin/bash".into(), vec!["-c".into(), "echo no model >&2".into()], log.clone());
    assert!(worker.ask(&json!({}), &[], LIMIT).unwrap_err().contains("no model"));
    let missing = Worker::new("/no/such/helper".into(), Vec::new(), log);
    assert!(missing.warm().is_err());
}
