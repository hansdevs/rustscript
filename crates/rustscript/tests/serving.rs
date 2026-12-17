use std::sync::mpsc::channel;

use rustscript::server::{Caller, Reply, Sessions};

#[rustscript::app("tests/pages/fuse.rsx")]
mod fuse {
    pub struct State {
        pub ticks: i64,
        pub longest: f64,
    }

    pub fn start() -> State {
        State {
            ticks: 0,
            longest: 0.0,
        }
    }

    pub fn tick(state: &mut State, passed: f64) {
        state.ticks += 1;
        state.longest = state.longest.max(passed);
    }

    pub fn blow(_state: &mut State) {
        panic!("the fuse blew");
    }
}

const NOBODY: Caller = Caller {
    cookies: "",
    secure: false,
};

const BODY: &str = "0";

struct Visit {
    session: String,
    button: String,
}

fn join(sessions: &Sessions) -> (Reply, Option<Visit>) {
    let (sender, reply) = channel();

    sessions.join("/", NOBODY, move |reply| drop(sender.send(reply)));

    let reply = reply.recv().expect("the server should answer a join");

    let between = |start: &str, end: &str| {
        let after = reply.body.split_once(start)?.1;

        Some(after.split_once(end)?.0.to_string())
    };

    let button = reply
        .body
        .split("],[")
        .find(|operation| operation.starts_with("\"listen\"") && operation.contains("\"click\""))
        .and_then(|operation| operation.split(',').nth(1))
        .map(str::to_string);

    let visit = between("[\"session\",\"", "\"").zip(button);
    let visit = visit.map(|(session, button)| Visit { session, button });

    (reply, visit)
}

fn seated(sessions: &Sessions) -> Visit {
    let (reply, visit) = join(sessions);

    assert_eq!(reply.status, 200, "{}", reply.body);

    visit.expect("a join should name the session and the button")
}

fn event(sessions: &Sessions, session: &str, node: &str, name: &str, passed: &str) -> Reply {
    let (sender, reply) = channel();
    let body = [session, node, name, "", "0", "0", "0", passed, "", ""].join("\n");

    sessions.event(&body, NOBODY, move |reply| drop(sender.send(reply)));

    reply.recv().expect("the server should answer an event")
}

#[test]
fn a_server_holds_up_against_a_rude_visitor() {
    unsafe {
        std::env::set_var("RUSTSCRIPT_CORES", "1");
        std::env::set_var("RUSTSCRIPT_VISITORS", "3");
    }

    let sessions = Sessions::new(fuse::app, "Fuse");

    let honest = seated(&sessions);
    let framed = event(&sessions, &honest.session, BODY, "frame", "5000");

    assert_eq!(framed.status, 200);
    assert!(framed.body.contains("1 ticks, longest 0.1"), "{}", framed.body);

    let backwards = event(&sessions, &honest.session, BODY, "frame", "-3");

    assert!(
        backwards.body.contains("2 ticks, longest 0.1"),
        "{}",
        backwards.body
    );

    let rude = seated(&sessions);
    let blown = event(&sessions, &rude.session, &rude.button, "click", "0");

    assert_eq!(blown.status, 500);
    assert!(!blown.body.contains("fuse"), "{}", blown.body);

    assert_eq!(event(&sessions, &rude.session, BODY, "frame", "0").status, 410);
    assert_eq!(event(&sessions, &honest.session, BODY, "frame", "0").status, 200);

    let idle = seated(&sessions);
    let second_idle = seated(&sessions);
    let newcomer = seated(&sessions);

    assert_eq!(event(&sessions, &idle.session, BODY, "frame", "0").status, 410);
    assert_eq!(event(&sessions, &honest.session, BODY, "frame", "0").status, 200);
    assert_eq!(
        event(&sessions, &second_idle.session, BODY, "frame", "0").status,
        200
    );
    assert_eq!(
        event(&sessions, &newcomer.session, BODY, "frame", "0").status,
        200
    );

    let (turned_away, _) = join(&sessions);

    assert_eq!(turned_away.status, 503);
}
