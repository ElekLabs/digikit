use super::{Overview, Overviews};

#[test]
fn chunks_share_bins_and_new_generations_invalidate_the_old_overview() {
    let mut wave = Overview::new();
    wave.begin(0, 2, 1, 1024);
    wave.feed(0, &[1], 1);
    wave.feed(1, &[-256], 1);
    wave.feed(2, &[-12], 1);
    assert!(wave.bins(0, 2, 1).is_none(), "not complete yet");
    wave.finish();
    let bins = wave.bins(0, 2, 1).unwrap();
    assert_eq!(bins.len(), 512);
    assert_eq!(&bins[..3], &[[-256, 1], [-12, 0], [0, 0]]);
    assert!(wave.bins(0, 3, 1).is_none(), "another entry");
    assert!(wave.bins(1, 2, 1).is_none(), "another client");

    wave.begin(0, 2, 2, 2);
    wave.finish();
    assert!(wave.bins(0, 2, 1).is_none());
    assert_eq!(wave.bins(0, 2, 2).unwrap(), &[[0, 0]; 2]);
}

#[test]
fn both_channels_of_a_stereo_frame_count() {
    let mut wave = Overview::new();
    wave.begin(0, 0, 1, 2);
    wave.feed(0, &[100, -300, -5, 7], 2);
    wave.finish();
    assert_eq!(wave.bins(0, 0, 1).unwrap(), &[[-300, 100], [-5, 7]]);
}

#[test]
fn an_overview_counted_by_a_job_answers_as_one_fed_by_a_load() {
    let pcm: std::vec::Vec<i16> = (0..1500).map(|f| (f * 7 % 301) as i16 - 150).collect();
    let mut fed = Overview::new();
    fed.begin(1, 2, 9, 1500);
    fed.feed(0, &pcm, 1);
    fed.finish();
    let fed = fed.bins(1, 2, 9).unwrap().to_vec();
    assert_eq!(fed.len(), 500, "1500 frames in columns of 3");
    let mut all = Overviews::new();
    assert!(all.bins(1, 2, 9).is_none());
    all.fill(1, 2, 9, 1500, 3, &fed);
    assert_eq!(all.bins(1, 2, 9).unwrap(), &fed[..]);
    assert!(all.bins(1, 2, 8).is_none(), "another load of the entry");
}

#[test]
fn a_load_feeds_only_the_entry_on_screen_or_any_while_none_was_asked() {
    let mut all = Overviews::new();
    // nothing asked yet: a load of entry 0 is the overview
    all.begin(0, 0, 5, 2);
    all.feed(0, 0, 5, 0, &[7, -7], 1);
    all.finish(0, 0, 5);
    assert_eq!(all.bins(0, 0, 5).unwrap(), &[[0, 7], [-7, 0]]);
    // entry 0 is on screen now: loads of other entries (of any client) leave it alone
    for (c, k, token) in [(0, 1, 6), (1, 0, 7)] {
        all.begin(c, k, token, 2);
        all.feed(c, k, token, 0, &[100, 100], 1);
        all.finish(c, k, token);
    }
    assert_eq!(all.bins(0, 0, 5).unwrap(), &[[0, 7], [-7, 0]]);
    // a reload of the entry on screen replaces it, and its chunks are taken only for that load
    all.begin(0, 0, 8, 2);
    assert!(all.bins(0, 0, 5).is_none() && all.bins(0, 0, 8).is_none());
    all.feed(0, 0, 3, 0, &[55, 55], 1);
    all.feed(0, 0, 8, 0, &[1, 2], 1);
    all.finish(0, 0, 8);
    assert_eq!(all.bins(0, 0, 8).unwrap(), &[[0, 1], [0, 2]]);
    // another entry is asked for (not ready), then counted by a job: the load of a third one does not take it
    assert!(all.bins(1, 3, 9).is_none());
    all.begin(0, 0, 10, 2);
    all.fill(1, 3, 9, 4, 1, &[[1, 2], [3, 4], [0, 0], [0, 0]]);
    assert_eq!(all.bins(1, 3, 9).unwrap().len(), 4);
}
