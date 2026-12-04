//! A file dated by its file time stores the local wall clock, as EXIF
//! dates do, not the UTC instant: otherwise it sits hours (here, a day)
//! away from the photos taken beside it. Its own test binary, because it
//! sets TZ for the process.

#![cfg(unix)]

#[test]
fn a_file_dated_by_its_mtime_stores_the_local_wall_clock() {
    // This test binary runs this one test, so no other thread reads the
    // environment while it changes. New York is UTC-4 in June.
    std::env::set_var("TZ", "America/New_York");
    let dir = std::env::temp_dir().join(format!("lumina_wall_clock_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let photo = dir.join("no-exif.png");
    image::RgbImage::from_pixel(4, 4, image::Rgb([200, 100, 50]))
        .save(&photo)
        .expect("write png");
    // 2021-06-01T03:00:00Z: 23:00 on 31 May in New York.
    let instant = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_622_516_400);
    std::fs::File::options()
        .write(true)
        .open(&photo)
        .and_then(|file| file.set_modified(instant))
        .expect("set mtime");

    let (tx, _rx) = crossbeam_channel::unbounded();
    let item = lumina_core::Scanner::new(dir.clone(), tx).inspect_media_file(&photo);
    let _ = std::fs::remove_dir_all(&dir);
    let item = item.expect("the png is catalogued");

    let wall = chrono::NaiveDate::from_ymd_opt(2021, 5, 31)
        .and_then(|d| d.and_hms_opt(23, 0, 0))
        .expect("date")
        .and_utc()
        .timestamp_millis();
    assert_eq!(
        item.timestamp_epoch_ms, wall,
        "the capture time is the wall clock where the file was made, as an EXIF date is"
    );
    assert_eq!(
        (item.year, item.month, item.day),
        (2021, 5, 31),
        "the timeline files it on the local day"
    );
}
