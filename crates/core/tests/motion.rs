mod common;

use common::Session;
use rustscript_core::{App, Bundle, Dom, EventData, Host};

const GAME: &str = r#"
let paddle = 100.0
let ball = { x: 50.0, y: 20.0 }

page {
    on frame {
        if held("w") { paddle -= 200 * event.dt }
        if held("s") { paddle += 200 * event.dt }

        ball.x += 60 * event.dt
    }

    on keydown {
        if event.key == "r" { ball.x = 50.0 }
    }

    canvas {
        width: 320
        height: 200

        on pointermove { paddle = event.y }

        draw {
            rect(10, paddle, 8, 40, "white")
            circle(ball.x, ball.y, 5, "orange")
        }
    }
}
"#;

fn project(files: &[(&str, &str)]) -> Session {
    let bundle = Bundle {
        entry: files[0].0.to_string(),
        files: files
            .iter()
            .map(|(path, content)| (path.to_string(), content.to_string()))
            .collect(),
    };

    Session::launch(App::from_bundle(&bundle, Host::new()).unwrap())
}

#[test]
fn a_canvas_shows_what_its_draw_block_draws() {
    let session = Session::start(GAME);

    assert_eq!(session.html(), "<canvas width=\"320\" height=\"200\"></canvas>");
    assert_eq!(
        session.canvas(),
        "rect\t10\t100\t8\t40\twhite\ncircle\t50\t20\t5\torange\n"
    );
}

#[test]
fn the_page_itself_listens_for_keys_and_frames() {
    let mut session = Session::start(GAME);
    let body = session.dom.body();

    assert!(session.dom.listening(body, "frame"));
    assert!(session.dom.listening(body, "keydown"));

    session.frame(1.0);

    let key = EventData {
        key: "r".to_string(),
        ..EventData::default()
    };

    session.fire(body, "keydown", key);

    assert!(session.canvas().contains("circle\t50\t20"));
}

#[test]
fn a_frame_moves_things_by_the_time_that_passed() {
    let mut session = Session::start(GAME);

    session.hold(&["s"]);

    let changes = session.frame(0.5);

    assert_eq!(changes, 1);
    assert_eq!(
        session.canvas(),
        "rect\t10\t200\t8\t40\twhite\ncircle\t80\t20\t5\torange\n"
    );

    session.hold(&["w"]);
    session.frame(0.25);

    assert!(session.canvas().starts_with("rect\t10\t150\t"));
}

#[test]
fn a_frame_that_moves_nothing_draws_nothing() {
    let mut session = Session::start(GAME);

    assert_eq!(session.frame(0.0), 0);
}

#[test]
fn the_pointer_says_where_it_is() {
    let mut session = Session::start(GAME);
    let canvas = session.dom.find_tag("canvas").unwrap();

    let pointer = EventData {
        x: 12.0,
        y: 42.5,
        ..EventData::default()
    };

    session.fire(canvas, "pointermove", pointer);

    assert!(session.canvas().starts_with("rect\t10\t42.5\t8\t40\twhite\n"));
}

#[test]
fn held_keys_go_by_their_plain_names() {
    let mut session = Session::start(
        r#"
        page {
            p "{held("W")} {held("Space")} {held("ArrowUp")}"
            button "Again" { on click { } }
        }
        "#,
    );

    session.hold(&["w", " "]);
    session.click("button", "Again");

    assert!(session.html().starts_with("<p>true true false</p>"));
}

#[test]
fn a_picture_is_sent_once_and_drawn_by_its_number() {
    let mut session = project(&[
        (
            "app.rsx",
            r#"
            import "ship.png"
            import "rock.png"

            let x = 0

            page {
                on click { x += 10 }

                canvas {
                    draw {
                        image(rock, 0, 0)
                        image(ship, x, 5, 32, 32)
                        image(rock, 9, 9)
                    }
                }
            }
            "#,
        ),
        ("ship.png", "data:image/png;base64,SHIP"),
        ("rock.png", "data:image/png;base64,ROCK"),
    ]);

    let pictures = ["data:image/png;base64,ROCK", "data:image/png;base64,SHIP"];

    assert_eq!(session.dom.pictures(), pictures);
    assert_eq!(
        session.canvas(),
        "image\t0\t0\t0\nimage\t1\t0\t5\t32\t32\nimage\t0\t9\t9\n"
    );

    let body = session.dom.body();

    session.fire(body, "click", EventData::default());

    assert_eq!(session.dom.pictures(), pictures);
    assert!(session.canvas().contains("image\t1\t10\t5\t32\t32\n"));
}

#[test]
fn lines_and_words_have_a_usual_size() {
    let session = Session::start(
        r#"
        page {
            canvas {
                draw {
                    line(0, 0, 10, 10, "white")
                    line(0, 0, 10, 10, "white", 3)
                    text("3 : 2", 100, 8, "white")
                    text("GAME	OVER", 100, 40, "red", 32.5)
                }
            }
        }
        "#,
    );

    assert_eq!(
        session.canvas(),
        "line\t0\t0\t10\t10\twhite\t1\n\
         line\t0\t0\t10\t10\twhite\t3\n\
         text\t100\t8\twhite\t16\t3 : 2\n\
         text\t100\t40\tred\t32.5\tGAME OVER\n"
    );
}

#[test]
fn resizing_a_canvas_draws_it_again() {
    let mut session = Session::start(
        r#"
        let size = 100

        page {
            button "Grow" { on click { size += 50 } }

            canvas {
                width: size

                draw { rect(0, 0, 10, 10, "white") }
            }
        }
        "#,
    );

    assert_eq!(session.click("button", "Grow"), 2);
}

#[test]
fn a_page_that_stops_listening_is_left_alone() {
    let mut session = Session::start(
        r#"
        let ticks = 0

        page "/" {
            on frame { ticks += 1 }
            p "{ticks}"
        }

        page "/about" {
            p "Nothing moves here."
        }
        "#,
    );

    let body = session.dom.body();

    assert!(session.dom.listening(body, "frame"));

    session.app.navigate(&mut session.dom, "/about").unwrap();

    assert!(!session.dom.listening(body, "frame"));

    session.app.navigate(&mut session.dom, "/").unwrap();

    assert!(session.dom.listening(body, "frame"));
}
