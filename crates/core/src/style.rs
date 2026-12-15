pub const BASE: &str = "\
* { box-sizing: border-box; margin: 0; padding: 0; }
body {
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, sans-serif;
  background: #0d1117;
  color: #e6edf3;
  min-height: 100vh;
}
a { color: #58a6ff; }
";

const RENAMED: &[(&str, &str)] = &[
    ("size", "font-size"),
    ("font", "font-family"),
    ("weight", "font-weight"),
    ("spacing", "letter-spacing"),
    ("lh", "line-height"),
    ("align", "text-align"),
    ("indent", "text-indent"),
    ("bg", "background"),
    ("fg", "color"),
    ("pad", "padding"),
    ("pt", "padding-top"),
    ("pb", "padding-bottom"),
    ("pl", "padding-left"),
    ("pr", "padding-right"),
    ("m", "margin"),
    ("mt", "margin-top"),
    ("mb", "margin-bottom"),
    ("ml", "margin-left"),
    ("mr", "margin-right"),
    ("w", "width"),
    ("h", "height"),
    ("minw", "min-width"),
    ("maxw", "max-width"),
    ("minh", "min-height"),
    ("maxh", "max-height"),
    ("radius", "border-radius"),
    ("shadow", "box-shadow"),
    ("items", "align-items"),
    ("justify", "justify-content"),
    ("grow", "flex-grow"),
    ("shrink", "flex-shrink"),
    ("basis", "flex-basis"),
    ("wrap", "flex-wrap"),
    ("cols", "grid-template-columns"),
    ("rows", "grid-template-rows"),
    ("z", "z-index"),
    ("pos", "position"),
    ("backdrop", "backdrop-filter"),
    ("bold", "font-weight"),
    ("italic", "font-style"),
    ("underline", "text-decoration"),
    ("strike", "text-decoration"),
    ("uppercase", "text-transform"),
    ("lowercase", "text-transform"),
    ("capitalize", "text-transform"),
];

const PAIRED: &[(&str, [&str; 2])] = &[
    ("px", ["padding-left", "padding-right"]),
    ("py", ["padding-top", "padding-bottom"]),
    ("mx", ["margin-left", "margin-right"]),
    ("my", ["margin-top", "margin-bottom"]),
];

const FLAGS: &[(&str, &[(&str, &str)])] = &[
    ("bold", &[("font-weight", "bold")]),
    ("italic", &[("font-style", "italic")]),
    ("underline", &[("text-decoration", "underline")]),
    ("strike", &[("text-decoration", "line-through")]),
    ("uppercase", &[("text-transform", "uppercase")]),
    ("lowercase", &[("text-transform", "lowercase")]),
    ("capitalize", &[("text-transform", "capitalize")]),
    ("row", &[("display", "flex"), ("flex-direction", "row")]),
    ("col", &[("display", "flex"), ("flex-direction", "column")]),
    (
        "center",
        &[
            ("display", "flex"),
            ("justify-content", "center"),
            ("align-items", "center"),
        ],
    ),
    ("hidden", &[("display", "none")]),
    ("pointer", &[("cursor", "pointer")]),
    ("nowrap", &[("white-space", "nowrap")]),
    ("clip", &[("overflow", "hidden")]),
    ("scroll", &[("overflow", "auto")]),
    ("fixed", &[("position", "fixed")]),
    ("absolute", &[("position", "absolute")]),
    ("relative", &[("position", "relative")]),
    ("sticky", &[("position", "sticky")]),
    ("inline", &[("display", "inline")]),
    ("block", &[("display", "block")]),
    ("grid", &[("display", "grid")]),
];

pub fn is_flag(name: &str) -> bool {
    FLAGS.iter().any(|(flag, _)| *flag == name)
}

pub fn flag_names() -> Vec<&'static str> {
    FLAGS.iter().map(|(flag, _)| *flag).collect()
}

pub fn expand(name: &str, value: Option<&str>) -> Vec<(String, String)> {
    match value {
        Some(value) => with_value(name, value),
        None => flag(name),
    }
}

fn flag(name: &str) -> Vec<(String, String)> {
    FLAGS
        .iter()
        .find(|(flag, _)| *flag == name)
        .map(|(_, declarations)| {
            declarations
                .iter()
                .map(|(property, value)| (property.to_string(), value.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn with_value(name: &str, value: &str) -> Vec<(String, String)> {
    if let Some((_, properties)) = PAIRED.iter().find(|(short, _)| *short == name) {
        return properties
            .iter()
            .map(|property| (property.to_string(), value.to_string()))
            .collect();
    }

    let property = RENAMED
        .iter()
        .find(|(short, _)| *short == name)
        .map(|(_, property)| *property)
        .unwrap_or(name);

    vec![(property.to_string(), value.to_string())]
}

pub fn inline(declarations: &[(String, String)]) -> String {
    let declarations: Vec<String> = declarations
        .iter()
        .map(|(property, value)| format!("{property}: {value}"))
        .collect();

    declarations.join("; ")
}
