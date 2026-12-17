use rustscript_core::{EventData, MemoryDom};

#[rustscript::app("tests/pages/door.rsx")]
mod door {
    pub struct State {
        pub inside: bool,
    }

    pub fn start() -> State {
        State { inside: false }
    }

    pub fn enter(state: &mut State, key: &str) -> Result<(), String> {
        if key.is_empty() {
            return Err("The door is locked.".to_string());
        }

        state.inside = true;

        Ok(())
    }
}

fn click(app: &mut rustscript::App, dom: &mut MemoryDom, text: &str) {
    let button = dom.find("button", text).expect("the button should exist");

    app.dispatch(dom, button, "click", &EventData::default())
        .expect("the click should succeed");
}

#[test]
fn a_page_can_show_why_rust_refused() {
    let mut app = door::app();
    let mut dom = MemoryDom::new();

    app.start(&mut dom).expect("the page should start");
    click(&mut app, &mut dom, "Knock");

    assert!(dom.html().contains("<h1>Inside: false</h1>"), "{}", dom.html());
    assert!(
        dom.html().contains("<p>The door is locked.</p>"),
        "{}",
        dom.html()
    );

    click(&mut app, &mut dom, "Use the key");

    assert!(dom.html().contains("<h1>Inside: true</h1>"), "{}", dom.html());
    assert!(!dom.html().contains("locked"), "{}", dom.html());
}

#[test]
fn cookies_are_kept_for_the_visitor_being_served() {
    use rustscript::visitor;

    visitor::enter("theme=dark; name=Ada%20L", false);

    assert_eq!(visitor::cookie("name").as_deref(), Some("Ada L"));
    assert_eq!(visitor::cookie("missing"), None);

    visitor::set_cookie("name", "Grace H");
    visitor::clear_cookie("theme");

    assert_eq!(visitor::cookie("name").as_deref(), Some("Grace H"));
    assert_eq!(visitor::cookie("theme"), None);

    let changes = visitor::leave();

    assert!(
        changes[0].starts_with("name=Grace%20H; Path=/; HttpOnly"),
        "{changes:?}"
    );
    assert!(
        changes[1].starts_with("theme=; ") && changes[1].ends_with("Max-Age=0"),
        "{changes:?}"
    );
}

#[test]
fn cookies_set_over_https_never_travel_over_http() {
    use rustscript::visitor;

    visitor::enter("", true);
    visitor::set_cookie("login", "ada");

    let changes = visitor::leave();

    assert!(changes[0].ends_with("; Secure"), "{changes:?}");
}
