mod common;

use std::any::Any;

use common::Session;
use rustscript_core::{Bundle, Field, FunctionKind, Host, RecordSchema, Signature, ToValue, Type, Value};

const COUNTER: &str = r#"
let count = 0

fn accent(n) {
    if n % 2 == 0 { return "orange" }
    return "blue"
}

page {
    style { bg: "black" fg: "white" }

    h1 "Clicked {count} times" {
        style { fg: "{accent(count)}" size: "2rem" }
    }

    button "Click me" {
        on click { count += 1 }
    }
}
"#;

#[test]
fn a_page_renders_to_html() {
    let session = Session::start(COUNTER);

    assert_eq!(
        session.html(),
        "<h1 style=\"color: orange; font-size: 2rem\">Clicked 0 times</h1><button>Click me</button>"
    );
    assert_eq!(
        session.dom.body_attribute("style"),
        Some("background: black; color: white")
    );
}

#[test]
fn a_click_changes_only_what_moved() {
    let mut session = Session::start(COUNTER);
    let nodes_before = session.dom.node_count();

    let changes = session.click("button", "Click me");

    assert_eq!(changes, 2);
    assert_eq!(session.dom.node_count(), nodes_before);
    assert!(
        session
            .html()
            .starts_with("<h1 style=\"color: blue; font-size: 2rem\">Clicked 1 times</h1>")
    );
}

#[test]
fn an_event_that_changes_nothing_touches_nothing() {
    let mut session = Session::start(
        r#"
        let count = 0
        page {
            p "static"
            button "Idle" { on click { count = count } }
        }
        "#,
    );

    assert_eq!(session.click("button", "Idle"), 0);
}

const TODO: &str = r#"
let items = ["Ship", "Write docs", "Tell people"]
let draft = ""

fn without(list, target) {
    let kept = []
    for item in list {
        if item != target { kept = push(kept, item) }
    }
    return kept
}

page {
    for item in items {
        div {
            span "{item}"
            button "remove {item}" {
                on click { items = without(items, item) }
            }
        }
    }

    input {
        value: "{draft}"
        on input { draft = event.value }
    }

    button "Add" {
        on click {
            items = push(items, draft)
            draft = ""
        }
    }

    p "{len(items)} left"
}
"#;

#[test]
fn handlers_inside_a_loop_see_their_own_row() {
    let mut session = Session::start(TODO);

    session.click("button", "remove Write docs");

    let html = session.html();

    assert!(html.contains("<span>Ship</span>"));
    assert!(html.contains("<span>Tell people</span>"));
    assert!(!html.contains("Write docs"));
    assert!(html.contains("<p>2 left</p>"));
}

#[test]
fn typing_keeps_the_same_input_element() {
    let mut session = Session::start(TODO);
    let input = session.dom.find_tag("input");

    let changes = session.type_into("input", "Sleep");

    assert_eq!(changes, 1);
    assert_eq!(session.dom.find_tag("input"), input);
    assert_eq!(session.dom.attribute(input.unwrap(), "value"), Some("Sleep"));

    session.click("button", "Add");

    assert!(session.html().contains("<span>Sleep</span>"));
    assert!(session.html().contains("<p>4 left</p>"));
    assert_eq!(session.dom.attribute(input.unwrap(), "value"), Some(""));
}

#[test]
fn nested_loops_render_every_row() {
    let session = Session::start(
        r#"
        page {
            for row in [1, 2] {
                div {
                    for column in [1, 2, 3] {
                        span "{row}-{column}"
                    }
                }
            }
        }
        "#,
    );

    assert_eq!(
        session.html(),
        "<div><span>1-1</span><span>1-2</span><span>1-3</span></div>\
         <div><span>2-1</span><span>2-2</span><span>2-3</span></div>"
    );
}

#[test]
fn conditions_swap_elements_in_place() {
    let mut session = Session::start(
        r#"
        let open = false
        page {
            button "Toggle" { on click { open = not open } }
            if open {
                p "Details"
            } else {
                span "Closed"
            }
        }
        "#,
    );

    assert!(session.html().ends_with("<span>Closed</span>"));

    session.click("button", "Toggle");

    assert!(session.html().ends_with("<p>Details</p>"));
}

#[test]
fn attributes_follow_booleans() {
    let session = Session::start(
        r#"
        let locked = true
        let hidden = false
        page {
            button "Save" { disabled: locked  hidden: hidden  class: "primary"  aria-label: "Save file" }
        }
        "#,
    );

    assert_eq!(
        session.html(),
        "<button disabled=\"\" class=\"primary\" aria-label=\"Save file\">Save</button>"
    );
}

#[test]
fn text_is_escaped_in_html() {
    let session = Session::start("let risky = \"<b>&\"\npage { p \"{risky}\" }\n");

    assert_eq!(session.html(), "<p>&lt;b&gt;&amp;</p>");
}

#[test]
fn a_reload_swaps_the_page_and_keeps_the_values() {
    let mut session = Session::start(COUNTER);

    session.click("button", "Click me");
    session.click("button", "Click me");

    let edited = COUNTER.replace("Clicked {count} times", "Count is {count}");

    session
        .app
        .reload(&Bundle::single("app.rsx", &edited), &mut session.dom)
        .unwrap();

    assert!(session.html().contains(">Count is 2</h1>"));
}

struct Cart {
    items: Vec<String>,
    secret: u32,
}

fn cart_host() -> Host {
    let mut host = Host::new();

    host.add_record(RecordSchema {
        name: "Cart".to_string(),
        fields: vec![
            Field::new("items", Type::list(Type::Str)),
            Field::new("total", Type::Int),
        ],
    });

    host.set_state(
        "Cart",
        Cart {
            items: vec!["tea".to_string()],
            secret: 7,
        },
        |cart: &Cart| {
            Value::record(vec![
                ("items", cart.items.to_value()),
                ("total", (cart.items.len() + cart.secret as usize - 7).to_value()),
            ])
        },
    );

    let signature = |name: &str, parameters: Vec<Field>, returns: Type| Signature {
        name: name.to_string(),
        kind: FunctionKind::Pure,
        parameters,
        returns,
    };

    host.add_action(
        signature("add", vec![Field::new("item", Type::Str)], Type::None),
        |state: &mut dyn Any, arguments: &[Value]| {
            let cart = state.downcast_mut::<Cart>().ok_or("wrong state")?;
            cart.items.push(arguments[0].to_string());
            Ok(Value::None)
        },
    );

    host.add_pure(
        signature("shout", vec![Field::new("text", Type::Str)], Type::Str),
        |arguments: &[Value]| Ok(Value::text(arguments[0].to_string().to_uppercase())),
    );

    host
}

#[test]
fn rust_state_and_actions_drive_the_page() {
    let mut session = Session::with_host(
        r#"
        use rust { state, add, shout }

        page {
            for item in state.items {
                li "{shout(item)}"
            }
            p "{state.total} in cart"
            button "Add milk" { on click { add("milk") } }
        }
        "#,
        cart_host(),
    );

    assert_eq!(
        session.html(),
        "<li>TEA</li><p>1 in cart</p><button>Add milk</button>"
    );

    session.click("button", "Add milk");

    assert_eq!(
        session.html(),
        "<li>TEA</li><li>MILK</li><p>2 in cart</p><button>Add milk</button>"
    );
}

#[test]
fn style_and_attribute_names_may_contain_keywords_and_dashes() {
    let session = Session::start(
        r#"
        page {
            p "note" {
                data-for: "intro"
                style {
                    font-style: "italic"
                    -webkit-line-clamp: "2"
                    page-break-after: "avoid"
                }
            }
        }
        "#,
    );

    assert_eq!(
        session.html(),
        "<p data-for=\"intro\" style=\"font-style: italic; -webkit-line-clamp: 2; page-break-after: avoid\">note</p>"
    );
}

#[test]
fn a_page_can_name_itself() {
    let mut session = Session::start(
        r#"
        let unread = 2
        page {
            title: "Inbox ({unread})"
            button "Read one" { on click { unread -= 1 } }
        }
        "#,
    );

    assert_eq!(session.dom.title(), "Inbox (2)");
    assert_eq!(session.html(), "<button>Read one</button>");

    session.click("button", "Read one");

    assert_eq!(session.dom.title(), "Inbox (1)");
}

#[test]
fn copy_puts_text_on_the_clipboard() {
    let mut session = Session::start(
        r#"
        let command = "rustscript dev"
        let copied = false

        page {
            if copied {
                p "Copied"
            }

            button "Copy" {
                on click {
                    copy(command)
                    copied = true
                }
            }
        }
        "#,
    );

    assert_eq!(session.copied(), Vec::<String>::new());

    session.click("button", "Copy");

    assert_eq!(session.copied(), ["rustscript dev"]);
    assert_eq!(session.html(), "<p>Copied</p><button>Copy</button>");
}

#[test]
fn a_page_can_be_sent_as_messages() {
    let bundle = Bundle::single(
        "app.rsx",
        r#"
        let count = 0
        page {
            button "Add \"one\"" { on click { count += 1 } }
            p "{count}"
        }
        "#,
    );

    let mut app = rustscript_core::App::from_bundle(&bundle, Host::new()).unwrap();
    let mut dom = rustscript_core::RemoteDom::new();

    app.start(&mut dom).unwrap();

    let first = dom.take();

    assert!(first.starts_with("[[\"stylesheet\","));
    assert!(first.contains("[\"element\",1,\"button\"]"));
    assert!(first.contains("\"Add \\\"one\\\"\""));
    assert!(first.contains("[\"listen\",1,\"click\"]"));

    app.dispatch(
        &mut dom,
        rustscript_core::NodeId(1),
        "click",
        &rustscript_core::EventData::default(),
    )
    .unwrap();

    assert_eq!(dom.take(), "[[\"set_text\",4,\"1\"]]");
    assert_eq!(dom.take(), "[]");
}

#[test]
fn an_app_can_have_several_pages() {
    let mut session = Session::start(
        r#"
        let visits = 0

        page "/" {
            h1 "Home"
            button "Count" { on click { visits += 1 } }
        }

        page "/about" {
            title: "About"
            h1 "About {visits}"
        }

        page {
            h1 "Nothing here"
        }
        "#,
    );

    assert_eq!(session.html(), "<h1>Home</h1><button>Count</button>");
    assert_eq!(session.app.paths(), ["/", "/about"]);

    session.click("button", "Count");
    session
        .app
        .navigate(&mut session.dom, "/about/?from=home")
        .unwrap();

    assert_eq!(session.html(), "<h1>About 1</h1>");
    assert_eq!(session.dom.title(), "About");

    session.app.navigate(&mut session.dom, "/missing").unwrap();

    assert_eq!(session.html(), "<h1>Nothing here</h1>");
}

#[test]
fn pages_cannot_share_an_address() {
    let shared = common::problems("page \"/a\" { p \"one\" }\npage \"/a\" { p \"two\" }");
    let bare = common::problems("page { p \"one\" }\npage { p \"two\" }");
    let relative = common::problems("page \"about\" { p \"one\" }");

    assert!(
        shared[0].contains("two pages have the address '/a'"),
        "{shared:?}"
    );
    assert!(
        bare[0].contains("only one page can go without an address"),
        "{bare:?}"
    );
    assert!(relative[0].contains("starts with '/'"), "{relative:?}");
}

#[test]
fn a_page_address_can_carry_values() {
    let mut session = Session::start(
        r#"
        let opened = ""

        page "/notes/{id}" {
            h1 "Note {id}"
            p "Tab {query("tab")} of {query("missing")}."
            button "Open" { on click { opened = id } }
        }

        page "/notes/new" {
            h1 "New note"
        }

        page {
            h1 "Opened {opened}"
        }
        "#,
    );

    session
        .app
        .navigate(&mut session.dom, "/notes/a%20b?tab=two+three&x=1")
        .unwrap();

    assert_eq!(
        session.html(),
        "<h1>Note a b</h1><p>Tab two three of .</p><button>Open</button>"
    );

    session.click("button", "Open");
    session.app.navigate(&mut session.dom, "/notes/new").unwrap();

    assert_eq!(session.html(), "<h1>New note</h1>");

    session.app.navigate(&mut session.dom, "/notes/7/edit").unwrap();

    assert_eq!(session.html(), "<h1>Opened a b</h1>");
    assert_eq!(session.app.paths(), ["/notes/{id}", "/notes/new"]);

    let uneven = common::problems("page \"/notes/x{id}\" { p \"one\" }");
    let unknown = common::problems("page \"/notes/{id}\" { p \"{other}\" }");

    assert!(uneven[0].contains("a name in braces"), "{uneven:?}");
    assert!(unknown[0].contains("other"), "{unknown:?}");
}

#[test]
fn a_page_can_tick_without_anyone_clicking() {
    let mut session = Session::start(
        r#"
        let seconds = 0

        page {
            p "{seconds}" { on second { seconds += 1 } }
        }
        "#,
    );

    let clock = session.dom.find_tag("p").unwrap();

    session.fire(clock, "second", rustscript_core::EventData::default());
    session.fire(clock, "second", rustscript_core::EventData::default());

    assert_eq!(session.html(), "<p>2</p>");
}

#[test]
fn an_address_that_would_run_javascript_is_made_harmless() {
    let session = Session::start(
        r#"
        let wicked = " JaVa
script:alert(1)"
        let fine = "/notes"

        page {
            a "bad" { href: wicked }
            a "good" { href: fine }
        }
        "#,
    );

    let html = session.html();

    assert!(html.contains("href=\"#\""), "{html}");
    assert!(html.contains("href=\"/notes\""), "{html}");
    assert!(!html.to_lowercase().contains("script:"), "{html}");
}

#[test]
fn the_page_shell_only_allows_its_own_script() {
    let shell = rustscript_core::bridge::page("A <b> & \"c\"", "data:,", "data-app=\"app.wasm\"");
    let digest = rustscript_core::safe::sha256(b"abc");
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();

    assert_eq!(
        hex,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(shell.contains("script-src 'sha256-"));
    assert!(shell.contains("<title>A &lt;b&gt; &amp; &quot;c&quot;</title>"));
}

#[test]
fn a_component_is_placed_with_its_own_values() {
    let session = Session::start(
        r#"
        component card(title, note) {
            div {
                class: "card"
                h3 "{title}"
                p "{note}"
            }
        }

        page {
            card("Tea", "Green")
            card("Ink", "Black")
        }
        "#,
    );

    assert_eq!(
        session.html(),
        "<div class=\"card\"><h3>Tea</h3><p>Green</p></div>\
         <div class=\"card\"><h3>Ink</h3><p>Black</p></div>"
    );
}

#[test]
fn a_component_can_change_the_page_and_hold_other_components() {
    let mut session = Session::start(
        r#"
        let cart = []

        component price(amount) {
            span "{amount} coins"
        }

        component product(name, amount) {
            p "{name}"
            price(amount)
            button "Add {name}" { on click { cart = push(cart, name) } }
        }

        page {
            for item in [{ name: "Tea", cost: 4 }, { name: "Ink", cost: 9 }] {
                product(item.name, item.cost)
            }

            p "In the cart: {cart.join(", ")}"
        }
        "#,
    );

    assert!(
        session.html().contains("<p>Ink</p><span>9 coins</span>"),
        "{}",
        session.html()
    );

    session.click("button", "Add Ink");
    session.click("button", "Add Tea");

    assert!(
        session.html().contains("<p>In the cart: Ink, Tea</p>"),
        "{}",
        session.html()
    );
}

#[test]
fn a_component_that_keeps_placing_itself_is_stopped() {
    let endless = common::runtime_error(
        r#"
        component echo(depth) {
            p "{depth}"
            echo(depth + 1)
        }

        page {
            echo(1)
        }
        "#,
    );

    assert!(
        endless.contains("echo() is placed inside itself too many times"),
        "{endless}"
    );

    let counted = Session::start(
        r#"
        component steps(left) {
            if left > 0 {
                span "{left}"
                steps(left - 1)
            }
        }

        page {
            steps(3)
        }
        "#,
    );

    assert_eq!(counted.html(), "<span>3</span><span>2</span><span>1</span>");
}

#[test]
fn a_dropdown_keeps_its_summary_and_starts_open_when_asked() {
    let session = Session::start(
        r#"
        page {
            details {
                summary "Closed"
                p "Hidden until clicked"
            }

            details {
                open: true
                summary "Open"
                p "Shown from the start"
            }
        }
        "#,
    );

    assert_eq!(
        session.html(),
        "<details><summary>Closed</summary><p>Hidden until clicked</p></details>\
         <details open=\"\"><summary>Open</summary><p>Shown from the start</p></details>"
    );
}
