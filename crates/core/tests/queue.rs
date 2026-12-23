use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use convertergue_core::{ErrorCode, Format, JobState, Options, Queue, Snapshot, Store};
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

fn new_queue(notify: impl Fn(Snapshot) + Send + Sync + 'static) -> Queue {
    Queue::new(Arc::new(Store::in_memory().unwrap()), move |q| {
        notify(q.snapshot())
    })
}

fn states(s: &Snapshot) -> Vec<JobState> {
    s.jobs.iter().map(|j| j.state).collect()
}

#[test]
fn batch_keeps_going_after_a_failure_and_renames_on_conflict() {
    let dir = TempDir::new().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let queue = new_queue(move |s| log.lock().unwrap().push(s));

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
    let queue = new_queue(move |s| drop(tx.send(states(&s))));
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
    let queue = new_queue(|_| {});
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
    let queue = new_queue(|_| {});
    queue.set_output_dir(Some(out.path().to_owned()));
    queue.add([image(&dir, "a.png", 1500), image(&dir, "b.png", 8)]);
    queue
        .start([1, 2].map(|id| (id, Format::Webp, Options::default())))
        .unwrap();
    queue.set_output_dir(None);
    assert!(queue.wait(LONG));
    assert_eq!(queue.output(2).unwrap(), out.path().join("b.webp"));
}

#[test]
fn packing_the_list_and_history() {
    let dir = TempDir::new().unwrap();
    let store = Arc::new(Store::in_memory().unwrap());
    let queue = Queue::new(store.clone(), |_| {});
    let page = dir.path().join("x.html");
    fs::write(&page, "<p>hai</p>").unwrap();
    queue.add([image(&dir, "a.png", 8), page]);
    let states_now = states(&queue.snapshot());
    assert_eq!(states_now, [JobState::Ready, JobState::Unsupported]);

    queue.pack(&[1, 2], Format::Zip).unwrap();
    queue
        .start([(1, Format::Jpeg, Options::default())])
        .unwrap();
    assert!(queue.wait(LONG));
    assert!(dir.path().join("arsip.zip").is_file());
    assert!(queue.pack(&[3], Format::Zip).is_err(), "arsip bukan sumber");

    let history = store.history().unwrap();
    let names: Vec<_> = history.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"arsip.zip") && names.contains(&"a.png"));
    let converted = history.iter().find(|h| h.name == "a.png").unwrap();
    assert_eq!(
        store.history_output(converted.id).unwrap().unwrap(),
        dir.path().join("a.jpg")
    );

    // 0 hari: riwayat lama hilang dan yang baru tidak dicatat.
    let mut settings = store.settings().unwrap();
    settings.history_days = 0;
    store.set_settings(&settings).unwrap();
    queue.start([(1, Format::Bmp, Options::default())]).unwrap();
    assert!(queue.wait(LONG));
    assert!(store.history().unwrap().is_empty());
}

#[test]
fn the_same_path_is_listed_once_even_within_one_drop() {
    let dir = TempDir::new().unwrap();
    let queue = new_queue(|_| {});
    let path = image(&dir, "a.png", 8);
    queue.add([path.clone(), path.clone()]);
    queue.add([path]);
    assert_eq!(queue.snapshot().jobs.len(), 1);
}
