use super::*;

#[derive(Default)]
struct Drawn(Cell<u32>);

impl Screen for Drawn {
    fn redraw(&self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn many_changes_in_a_pass_draw_once_and_a_quiet_pass_draws_nothing() {
    let (refresh, screen) = (PageRefresh::new(), Drawn::default());
    refresh.flush(&screen);
    assert_eq!(screen.0.get(), 0);
    refresh.ask();
    refresh.ask();
    refresh.flush(&screen);
    refresh.flush(&screen);
    assert_eq!(screen.0.get(), 1);
}
