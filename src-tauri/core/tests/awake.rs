//! This test has its own file because the tests of one file share the list of what the app asks the computer to do.

mod desk;

use desk::{Desk, asked, until};
use ytdlp_core::types::*;

#[test]
fn the_computer_stays_awake_only_while_it_downloads() {
    let said = |what: &str| until(what, || (asked() == what).then_some(()));
    let desk = Desk::new(|_| {});
    let film = desk.start("film");
    desk.wait(&film, State::Done);
    said("stay awake\nrest again\n");

    // A second download keeps the computer awake again, and each start and stop is asked for once.
    let long = desk.start("long");
    desk.child(&long);
    said("stay awake\nrest again\nstay awake\n");
    desk.core.save_settings(Settings { awake: false, ..desk.core.settings() });
    said("stay awake\nrest again\nstay awake\nrest again\n");
    desk.core.remove(&long);
    until("nothing works", || (!desk.core.is_busy()).then_some(()));
    said("stay awake\nrest again\nstay awake\nrest again\n");
}
