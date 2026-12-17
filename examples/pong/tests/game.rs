use pong::pong::{aim, app, start, step};
use rustscript_core::{Dom, EventData, MemoryDom};

const FRAME: f64 = 1.0 / 60.0;
const A_MINUTE: usize = 60 * 60;

#[test]
fn the_ball_waits_for_the_serve_then_moves() {
    let mut state = start();
    let served_from = state.ball.x;

    step(&mut state, 0.1, false, false);

    assert_eq!(state.ball.x, served_from);

    for _ in 0..60 {
        step(&mut state, FRAME, false, false);
    }

    assert!(state.ball.x > served_from);
}

#[test]
fn the_keys_and_the_pointer_move_the_paddle() {
    let mut state = start();
    let rested = state.player.y;

    step(&mut state, 0.1, true, false);

    assert!(state.player.y < rested);

    step(&mut state, 0.2, false, true);

    assert!(state.player.y > rested);

    aim(&mut state, 0.0);

    assert_eq!(state.player.y, 0.0);

    aim(&mut state, 10_000.0);

    assert_eq!(state.player.y, state.court.height - state.player.height);
}

#[test]
fn a_minute_of_play_stays_on_the_court_and_keeps_score() {
    let mut state = start();
    let mut bounces = 0;

    for _ in 0..A_MINUTE {
        bounces += usize::from(step(&mut state, FRAME, false, false));

        assert!(state.ball.y >= 0.0);
        assert!(state.ball.y + state.ball.height <= state.court.height);
    }

    assert!(bounces > 10, "only {bounces} bounces");
    assert!(state.lost > 0, "a paddle that never moves should lose points");
}

#[test]
fn a_slow_frame_does_not_let_the_ball_through_a_paddle() {
    let mut state = start();
    let mut returned = false;

    for _ in 0..200 {
        let before = state.ball.x;

        step(&mut state, 0.1, false, false);

        returned |= state.ball.x < before && state.won == 0 && state.lost == 0;
    }

    assert!(returned, "the computer never sent the first serve back");
}

#[test]
fn the_page_draws_the_court_and_follows_the_game() {
    let mut app = app();
    let mut dom = MemoryDom::new();

    app.start(&mut dom).expect("the page should start");

    let body = dom.body();
    let canvas = dom.find_tag("canvas").expect("the page should have a canvas");
    let served = dom.drawing(canvas).unwrap_or_default().to_string();

    assert_eq!(dom.attribute(canvas, "width"), Some("640"));
    assert_eq!(dom.attribute(canvas, "height"), Some("360"));
    assert_eq!(served.lines().count(), 21);
    assert!(served.ends_with("rect\t315\t175\t10\t10\t#eb5221\n"));
    assert!(dom.listening(body, "frame"));

    let frame = EventData {
        dt: 0.5,
        ..EventData::default()
    };

    for _ in 0..3 {
        app.dispatch(&mut dom, body, "frame", &frame)
            .expect("a frame should run");
    }

    assert_ne!(dom.drawing(canvas), Some(served.as_str()));

    let pointer = EventData {
        y: 300.0,
        ..EventData::default()
    };

    app.dispatch(&mut dom, canvas, "pointermove", &pointer)
        .expect("the pointer should move the paddle");

    assert!(
        dom.drawing(canvas)
            .unwrap_or_default()
            .contains("rect\t18\t264\t10\t72\t#ece7dc\n")
    );
}
