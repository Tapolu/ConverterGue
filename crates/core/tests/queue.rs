use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use convertergue_core::{ErrorCode, Format, JobState, Options, Queue, Snapshot};
use tempfile::TempDir;

const LONG: Duration = Duration::from_secs(30);

fn image(dir: &TempDir, name: &str, side: u32) -> PathBuf {
    let path = dir.path().join(name);
    image::RgbImage::from_fn(side, side, |x, y| {
        image::Rgb([(x * 7) as u8, (y * 13) as u8, (x ^ y) as u8])
    })
    .save(&path)
    .unwrap();
    path
}

fn states(s: &Snapshot) -> Vec<JobState> {
    s.jobs.iter().map(|j| j.state).collect()
}

#[test]
fn batch_keeps_going_after_a_failure_and_renames_on_conflict() {
    let dir = TempDir::new().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let queue = Queue::new(move |s| log.lock().unwrap().push(s));

    let first = image(&dir, "a.png", 8);
    let broken = image(&dir, "b.png", 8);
    let bytes = fs::read(&broken).unwrap();
    fs::write(&broken, &bytes[..50]).unwrap();
    let note = dir.path().join("c.xyz");
    fs::write(&note, "halo").unwrap();
    fs::write(dir.path().join("a.jpg"), "punya user").unwrap();
    queue.add([first.clone(), broken, image(&dir, "d.png", 8), note, first]);
    assert_eq!(queue.snapshot().jobs.len(), 4, "duplikat dilewati");

    // File ke-4 tidak dikenali; tiga lainnya tetap jalan.
    let err = queue
        .start((1..=4).map(|id| (id, Format::Jpeg, Options::default())))
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::UnsupportedFormat);
    assert!(queue.wait(LONG));

    let end = queue.snapshot();
    use JobState::{Completed, Failed, Unsupported};
    assert_eq!(states(&end), [Completed, Failed, Completed, Unsupported]);
    assert_eq!(end.jobs[0].output_name.as_deref(), Some("a (1).jpg"));
    assert_eq!(fs::read(dir.path().join("a.jpg")).unwrap(), b"punya user");
    assert_eq!(
        end.jobs[1].error.as_ref().unwrap().code,
        ErrorCode::CorruptInput
    );
    assert!(queue.output(3).unwrap().is_file());

    let mut revisions: Vec<_> = seen.lock().unwrap().iter().map(|s| s.revision).collect();
    let count = revisions.len();
    revisions.sort_unstable();
    revisions.dedup();
    assert_eq!(revisions.len(), count);

    // Pekerjaan gagal atau selesai bisa dijalankan lagi, lalu dihapus dari daftar.
    queue
        .start([(1, Format::Webp, Options::default())])
        .unwrap();
    assert!(queue.wait(LONG));
    assert_eq!(
        queue.snapshot().jobs[0].output_name.as_deref(),
        Some("a.webp")
    );
    queue.remove(&[1, 2, 3, 4]);
    assert!(queue.snapshot().jobs.is_empty());
}

#[test]
fn cancelling_stops_running_and_queued_jobs_without_leftovers() {
    let dir = TempDir::new().unwrap();
    let out = TempDir::new().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let queue = Queue::new(move |s| drop(tx.send(states(&s))));
    queue.set_output_dir(Some(out.path().to_owned()));
    queue.add([image(&dir, "besar.png", 3000), image(&dir, "b.png", 8)]);
    queue
        .start([1, 2].map(|id| (id, Format::Webp, Options::default())))
        .unwrap();
    while rx.recv_timeout(LONG).unwrap().first() != Some(&JobState::Running) {}
    assert!(queue.shutdown(LONG));

    assert_eq!(states(&queue.snapshot()), [JobState::Cancelled; 2]);
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn invalid_options_do_not_change_the_job() {
    let dir = TempDir::new().unwrap();
    let queue = Queue::new(|_| {});
    queue.add([image(&dir, "a.png", 8)]);
    let options = Options {
        quality: Some(0),
        ..Options::default()
    };
    let err = queue.start([(1, Format::Jpeg, options)]).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidOptions);
    assert_eq!(states(&queue.snapshot()), [JobState::Ready]);
}

#[test]
fn changing_the_folder_does_not_move_requested_jobs() {
    let dir = TempDir::new().unwrap();
    let out = TempDir::new().unwrap();
    let queue = Queue::new(|_| {});
    queue.set_output_dir(Some(out.path().to_owned()));
    queue.add([image(&dir, "a.png", 1500), image(&dir, "b.png", 8)]);
    queue
        .start([1, 2].map(|id| (id, Format::Webp, Options::default())))
        .unwrap();
    queue.set_output_dir(None);
    assert!(queue.wait(LONG));
    assert_eq!(queue.output(2).unwrap(), out.path().join("b.webp"));
}
