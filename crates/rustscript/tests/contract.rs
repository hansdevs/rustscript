use rustscript_core::{EventData, FunctionKind, MemoryDom, Type};

#[rustscript::app("tests/pages/cart.rsx")]
mod cart {
    #[derive(Clone)]
    pub struct Item {
        pub name: String,
        pub price: i64,
    }

    pub struct State {
        pub items: Vec<Item>,
        audit: Vec<String>,
    }

    pub fn start() -> State {
        State {
            items: vec![Item {
                name: "ink".to_string(),
                price: 120,
            }],
            audit: Vec::new(),
        }
    }

    pub fn add(state: &mut State, name: &str, price: i64) {
        state.audit.push(format!("added {name}"));
        state.items.push(Item {
            name: name.to_string(),
            price,
        });
    }

    pub fn clear(state: &mut State) {
        state.audit.push("cleared".to_string());
        state.items.clear();
    }

    pub fn count_over(state: &State, limit: i64) -> i64 {
        state.items.iter().filter(|item| item.price > limit).count() as i64
    }

    pub fn label(text: String) -> String {
        text.to_uppercase()
    }

    pub fn cheapest(items: Vec<Item>) -> Option<Item> {
        items.into_iter().min_by_key(|item| item.price)
    }
}

fn click(app: &mut rustscript::App, dom: &mut MemoryDom, text: &str) {
    let button = dom.find("button", text).expect("the button should exist");

    app.dispatch(dom, button, "click", &EventData::default())
        .expect("the click should succeed");
}

#[test]
fn the_contract_is_read_from_the_rust_module() {
    let app = cart::app();
    let contract = app.contract();

    assert_eq!(contract.state.as_deref(), Some("State"));

    let state = contract.record("State").expect("State is shared");
    let names: Vec<&str> = state.fields.iter().map(|field| field.name.as_str()).collect();

    assert_eq!(names, ["items"]);
    assert_eq!(state.fields[0].kind, Type::list(Type::Record("Item".to_string())));

    let kind = |name: &str| contract.function(name).map(|function| function.kind);

    assert_eq!(kind("add"), Some(FunctionKind::Action));
    assert_eq!(kind("count_over"), Some(FunctionKind::Query));
    assert_eq!(kind("label"), Some(FunctionKind::Pure));
    assert_eq!(kind("start"), None);

    let cheapest = contract.function("cheapest").expect("cheapest is shared");

    assert_eq!(
        cheapest.returns,
        Type::Optional(Box::new(Type::Record("Item".to_string())))
    );
}

#[test]
fn actions_queries_and_records_cross_both_ways() {
    let mut app = cart::app();
    let mut dom = MemoryDom::new();

    app.start(&mut dom).expect("the app should start");

    assert_eq!(
        dom.html(),
        "<p>1 items, 1 pricey, best INK</p><li>ink: 120</li>\
         <button>Add tea</button><button>Add pen</button><button>Clear</button>"
    );

    click(&mut app, &mut dom, "Add tea");
    click(&mut app, &mut dom, "Add pen");

    assert!(
        dom.html().starts_with(
            "<p>3 items, 2 pricey, best PEN</p><li>ink: 120</li><li>tea: 250</li><li>pen: 40</li>"
        )
    );

    click(&mut app, &mut dom, "Clear");

    assert_eq!(dom.find_tag("li"), None);
    assert!(
        dom.html()
            .starts_with("<p>nothing here</p><button>Add tea</button>")
    );
}
