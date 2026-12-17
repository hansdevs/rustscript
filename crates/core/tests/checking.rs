mod common;

use common::{problems, problems_with};
use rustscript_core::{Contract, Field, FunctionKind, RecordSchema, Signature, Type};

#[test]
fn a_clean_program_has_no_problems() {
    let found = problems(
        r#"
        let count = 0

        fn double(n) {
            return n * 2
        }

        page {
            p "{double(count)}"
            button "More" { on click { count += 1 } }
        }
        "#,
    );

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn unknown_names_are_reported_before_the_page_runs() {
    assert_eq!(
        problems("let total = 1\nprint(totl)\n"),
        ["app.rsx:2:7: 'totl' is not defined"]
    );

    assert_eq!(
        problems("page {\n    p \"{missing}\"\n}\n"),
        ["app.rsx:2:9: 'missing' is not defined"]
    );

    assert_eq!(
        problems("count = 1\n"),
        ["app.rsx:1:1: 'count' is not defined; declare it with 'let'"]
    );
}

#[test]
fn calls_are_checked_for_existence_and_argument_count() {
    assert_eq!(
        problems("fn add(a, b) {\n    return a + b\n}\nprint(add(1))\n"),
        ["app.rsx:4:7: add() takes 2 arguments, got 1"]
    );

    assert_eq!(
        problems("print(lenn([1]))\n"),
        ["app.rsx:1:7: there is no function named 'lenn'"]
    );

    assert_eq!(
        problems("print(range(1, 2, 3))\n"),
        ["app.rsx:1:7: range() takes 1 to 2 arguments, got 3"]
    );
}

#[test]
fn methods_and_operators_are_checked_when_types_are_known() {
    assert_eq!(
        problems("print(\"abc\".shout())\n"),
        [
            "app.rsx:1:12: str has no method .shout(); it has: upper, lower, trim, contains, starts_with, ends_with, replace, split"
        ]
    );

    assert_eq!(
        problems("print(true - 1)\n"),
        ["app.rsx:1:12: '-' does not work between bool and int"]
    );

    assert_eq!(
        problems("for item in 5 {\n    print(item)\n}\n"),
        ["app.rsx:1:13: 'for' needs a list to loop over, got int"]
    );
}

#[test]
fn control_flow_must_be_in_the_right_place() {
    assert_eq!(
        problems("return 1\n"),
        ["app.rsx:1:1: 'return' is only allowed inside a function"]
    );

    assert_eq!(
        problems("break\n"),
        ["app.rsx:1:1: 'break' and 'continue' are only allowed inside a loop"]
    );
}

#[test]
fn style_flags_must_exist() {
    let found = problems("page {\n    div { style { centre } }\n}\n");

    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("app.rsx:2:19: 'centre' needs a value"),
        "{}",
        found[0]
    );
}

#[test]
fn unknown_elements_are_rejected() {
    assert_eq!(
        problems("page {\n    dvi \"hello\"\n}\n"),
        ["app.rsx:2:5: 'dvi' is not an element; use one such as div, p, h1 or button"]
    );
}

fn shop() -> Contract {
    let function = |name: &str, kind: FunctionKind, parameters: Vec<Field>, returns: Type| Signature {
        name: name.to_string(),
        kind,
        parameters,
        returns,
    };

    Contract {
        state: Some("Shop".to_string()),
        records: vec![
            RecordSchema {
                name: "Shop".to_string(),
                fields: vec![
                    Field::new("query", Type::Str),
                    Field::new("items", Type::list(Type::Record("Item".to_string()))),
                ],
            },
            RecordSchema {
                name: "Item".to_string(),
                fields: vec![Field::new("name", Type::Str), Field::new("price", Type::Int)],
            },
        ],
        functions: vec![
            function(
                "search",
                FunctionKind::Action,
                vec![Field::new("query", Type::Str)],
                Type::None,
            ),
            function(
                "price_label",
                FunctionKind::Pure,
                vec![Field::new("cents", Type::Int)],
                Type::Str,
            ),
        ],
    }
}

#[test]
fn a_page_that_fits_its_rust_side_passes() {
    let found = problems_with(
        r#"
        use rust { state, search, price_label }

        page {
            input { value: "{state.query}" on input { search(event.value) } }
            for item in state.items {
                p "{item.name}: {price_label(item.price)}"
            }
        }
        "#,
        &shop(),
    );

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_page_cannot_ask_rust_for_something_it_does_not_offer() {
    assert_eq!(
        problems_with("use rust { state, serch }\n", &shop()),
        ["app.rsx:1:19: Rust does not offer 'serch'; it offers: state, search, price_label"]
    );

    assert_eq!(
        problems("use rust { state }\n"),
        ["app.rsx:1:12: this page asks Rust for 'state', but no Rust is attached to it"]
    );
}

#[test]
fn rust_calls_are_checked_against_the_rust_signature() {
    assert_eq!(
        problems_with("use rust { search }\nsearch(\"tea\", 5)\n", &shop()),
        ["app.rsx:2:1: search() is called with 2 arguments, but the Rust function is search(query: str)"]
    );

    assert_eq!(
        problems_with(
            "use rust { price_label }\nprint(price_label(\"cheap\"))\n",
            &shop()
        ),
        [
            "app.rsx:2:7: price_label() is given str for 'cents', but the Rust function is price_label(cents: int)"
        ]
    );

    assert_eq!(
        problems_with("print(price_label(5))\n", &shop()),
        ["app.rsx:1:7: price_label() comes from Rust; add it to 'use rust { ... }' at the top"]
    );
}

#[test]
fn rust_records_are_checked_field_by_field() {
    let found = problems_with(
        r#"use rust { state }
page {
    for item in state.items {
        p "{item.nmae}"
    }
    p "{state.total}"
}
"#,
        &shop(),
    );

    assert_eq!(
        found,
        [
            "app.rsx:4:17: Item has no field 'nmae'; its fields are: name, price",
            "app.rsx:6:14: Shop has no field 'total'; its fields are: query, items",
        ]
    );
}

#[test]
fn rust_state_is_read_only_in_the_page() {
    assert_eq!(
        problems_with("use rust { state }\nstate.query = \"x\"\n", &shop()),
        ["app.rsx:2:1: state belongs to Rust and cannot be changed here; call one of its functions"]
    );
}

fn scoreboard() -> Contract {
    Contract {
        state: Some("State".to_string()),
        records: vec![RecordSchema {
            name: "State".to_string(),
            fields: vec![Field::new("points", Type::Int)],
        }],
        functions: vec![
            Signature {
                name: "score".to_string(),
                kind: FunctionKind::Action,
                parameters: Vec::new(),
                returns: Type::None,
            },
            Signature {
                name: "level".to_string(),
                kind: FunctionKind::Query,
                parameters: Vec::new(),
                returns: Type::Int,
            },
        ],
    }
}

#[test]
fn draw_belongs_to_a_canvas() {
    assert_eq!(
        problems("page {\n    div { draw { } }\n}\n"),
        ["app.rsx:2:11: draw only works on a canvas, and this is a div"]
    );

    assert_eq!(
        problems("page {\n    canvas {\n        draw { }\n        draw { }\n    }\n}\n"),
        ["app.rsx:4:9: a canvas takes one draw block; put all of the drawing in it"]
    );

    assert_eq!(
        problems("page {\n    button \"x\" { on click { rect(0, 0, 1, 1, \"red\") } }\n}\n"),
        ["app.rsx:2:29: rect() draws on a canvas; put it inside draw { } on a canvas"]
    );

    assert_eq!(
        problems("page {\n    canvas { draw { rect(1, 2) } }\n}\n"),
        ["app.rsx:2:21: rect() takes 5 arguments, got 2"]
    );
}

#[test]
fn draw_only_draws() {
    assert_eq!(
        problems("let count = 0\npage {\n    canvas { draw { count += 1 } }\n}\n"),
        ["app.rsx:3:21: draw only draws; change 'count' inside an event, not here"]
    );

    assert_eq!(
        problems_with(
            "use rust { state, score, level }\npage {\n    canvas { draw { score() } }\n}\n",
            &scoreboard()
        ),
        ["app.rsx:3:21: draw only draws, and score() changes the state; call it from an event"]
    );

    let found = problems_with(
        r#"
        use rust { state, score, level }

        fn bar(width) {
            rect(0, 0, width, 4, "white")
        }

        page {
            on keydown { score() }

            canvas {
                draw {
                    let width = state.points * 2

                    width += level()
                    bar(width)

                    for step in range(3) {
                        circle(step * 10, 10, 2, "white")
                    }
                }
            }
        }
        "#,
        &scoreboard(),
    );

    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn what_a_draw_block_declares_stays_inside_it() {
    assert_eq!(
        problems("page {\n    canvas { draw { let inner = 5 } }\n    p \"{inner}\"\n}\n"),
        ["app.rsx:3:9: 'inner' is not defined"]
    );
}

#[test]
fn an_event_knows_where_and_when_it_happened() {
    let found = problems(
        r#"
        let total = 0.0

        page {
            on frame { total += event.dt }
            canvas { on pointermove { total = event.x + event.y } }
        }
        "#,
    );

    assert_eq!(found, Vec::<String>::new());

    assert_eq!(
        problems("page {\n    on click { print(event.z) }\n}\n"),
        ["app.rsx:2:27: event has no field 'z'; its fields are: value, key, checked, x, y, dt"]
    );
}

#[test]
fn a_page_cannot_carry_javascript() {
    assert_eq!(
        problems("page {\n    script \"alert(1)\"\n}\n"),
        ["app.rsx:2:5: 'script' is not an element; use one such as div, p, h1 or button"]
    );

    assert_eq!(
        problems("page {\n    button \"Go\" { onclick: \"alert(1)\" }\n}\n"),
        ["app.rsx:2:5: 'onclick' would run JavaScript; handle it with: on click { }"]
    );
}

#[test]
fn a_component_is_checked_where_it_is_written_and_where_it_is_placed() {
    assert_eq!(
        problems(
            "component card(title) {\n    p \"{title}\"\n}\n\npage {\n    card()\n    crad(\"x\")\n    card(missing)\n}\n"
        ),
        [
            "app.rsx:6:5: card() takes 1 argument, got 0",
            "app.rsx:7:5: there is no component named 'crad'; define one with: component crad() { }",
            "app.rsx:8:10: 'missing' is not defined",
        ]
    );

    assert_eq!(
        problems("component row() {\n    p \"{item}\"\n}\n\npage {\n    for item in [1] { row() }\n}\n"),
        ["app.rsx:2:9: 'item' is not defined"]
    );

    assert_eq!(
        problems("component div(x) {\n    p \"{x}\"\n}\n"),
        ["app.rsx:1:1: 'div' is already an element; give the component another name"]
    );

    assert_eq!(
        problems("page {\n    p(\"x\")\n}\n"),
        ["app.rsx:2:5: 'p' is an element; give it text or a block, not values in brackets"]
    );

    assert_eq!(
        problems("fn card() {\n    return 1\n}\n\ncomponent card() {\n    p \"x\"\n}\n"),
        ["app.rsx:5:1: 'card' is already a function; give the component another name"]
    );
}

#[test]
fn component_is_still_free_to_be_a_name() {
    assert_eq!(
        problems("let component = 1\nprint(component)\n"),
        Vec::<String>::new()
    );
}

#[test]
fn values_given_to_a_component_are_checked_against_rust() {
    let place = RecordSchema {
        name: "Place".to_string(),
        fields: vec![Field::new("name", Type::Str)],
    };

    let contract = Contract {
        records: vec![place],
        functions: vec![Signature {
            name: "places".to_string(),
            kind: FunctionKind::Pure,
            parameters: Vec::new(),
            returns: Type::list(Type::Record("Place".to_string())),
        }],
        ..Contract::default()
    };

    let found = problems_with(
        "use rust { places }\n\ncomponent row(place) {\n    p \"{place.nmae}\"\n}\n\npage {\n    for place in places() { row(place) }\n}\n",
        &contract,
    );

    assert_eq!(
        found,
        ["app.rsx:4:14: Place has no field 'nmae'; its fields are: name"]
    );
}
