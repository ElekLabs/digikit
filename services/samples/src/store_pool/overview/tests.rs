use super::{Overview, Overviews};

#[test]
fn chunks_share_bins_and_new_generations_invalidate_the_old_overview() {
    let mut wave = Overview::new();
    wave.begin(2, 1, 1024);
    wave.feed(0, &[1], 1);
    wave.feed(1, &[-256], 1);
    wave.feed(2, &[-12], 1);
    assert!(wave.bins(2, 1).is_none(), "not complete yet");
    wave.finish();
    let bins = wave.bins(2, 1).unwrap();
    assert_eq!(bins.len(), 512);
    assert_eq!(&bins[..3], &[[-256, 1], [-12, 0], [0, 0]]);
    assert!(wave.bins(3, 1).is_none(), "another entry");

    wave.begin(2, 2, 2);
    wave.finish();
    assert!(wave.bins(2, 1).is_none());
    assert_eq!(wave.bins(2, 2).unwrap(), &[[0, 0]; 2]);
}

#[test]
fn both_channels_of_a_stereo_frame_count() {
    let mut wave = Overview::new();
    wave.begin(0, 1, 2);
    wave.feed(0, &[100, -300, -5, 7], 2);
    wave.finish();
    assert_eq!(wave.bins(0, 1).unwrap(), &[[-300, 100], [-5, 7]]);
}

#[test]
fn an_overview_counted_by_a_job_answers_as_one_fed_by_a_load() {
    let pcm: std::vec::Vec<i16> = (0..1500).map(|f| (f * 7 % 301) as i16 - 150).collect();
    let mut fed = Overview::new();
    fed.begin(2, 9, 1500);
    fed.feed(0, &pcm, 1);
    fed.finish();
    let fed = fed.bins(2, 9).unwrap().to_vec();
    assert_eq!(fed.len(), 500, "1500 frames in columns of 3");
    let mut all = Overviews::new();
    assert!(all.bins(1, 2, 9).is_none());
    all.client(1).fill(2, 9, 1500, 3, &fed);
    assert_eq!(all.bins(1, 2, 9).unwrap(), &fed[..]);
    assert!(all.bins(1, 2, 8).is_none(), "another load of the entry");
}
