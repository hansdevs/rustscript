use rustscript::{Bundle, Diagnostic};
use rustscript_core::{check, link};
use website::site::{Block, tour};

const PICTURE: &str = "data:image/png;base64,";
const SOUND: &str = "data:audio/wav;base64,";

fn source(block: &Block) -> String {
    let lines: Vec<String> = block
        .lines
        .iter()
        .map(|line| line.tokens.iter().map(|token| token.text.as_str()).collect())
        .collect();

    lines.join("\n")
}

fn problems(source: &str) -> Vec<String> {
    let bundle = Bundle {
        entry: "example.rsx".to_string(),
        files: vec![
            ("example.rsx".to_string(), source.to_string()),
            ("app.css".to_string(), String::new()),
            ("logo.png".to_string(), PICTURE.to_string()),
            ("ship.png".to_string(), PICTURE.to_string()),
            ("hit.wav".to_string(), SOUND.to_string()),
        ],
    };

    let found = match link(&bundle.entry, &bundle) {
        Ok(linked) => check(&linked.program, None),
        Err(problems) => problems,
    };

    found.iter().map(Diagnostic::to_string).collect()
}

#[test]
fn every_page_example_in_the_tour_is_valid() {
    let examples: Vec<String> = tour()
        .iter()
        .flat_map(|feature| &feature.blocks)
        .filter(|block| block.kind == "code" && block.language == "rsx")
        .map(source)
        .collect();

    assert!(examples.len() > 15, "only {} examples were found", examples.len());

    for example in examples {
        assert_eq!(
            problems(&example),
            Vec::<String>::new(),
            "in this example:\n{example}"
        );
    }
}

#[test]
fn a_code_block_copies_exactly_what_it_shows() {
    let blocks: Vec<Block> = tour()
        .into_iter()
        .flat_map(|feature| feature.blocks)
        .filter(|block| block.kind == "code")
        .collect();

    assert!(blocks.len() > 20, "only {} code blocks were found", blocks.len());

    for block in blocks {
        assert_eq!(block.source, source(&block));
    }
}

#[test]
fn install_is_numbered_steps_with_a_link_to_the_downloads() {
    let features = tour();

    let install: Vec<&Block> = features
        .iter()
        .filter(|feature| feature.slug == "install")
        .flat_map(|feature| &feature.blocks)
        .collect();

    let numbers: Vec<&str> = install
        .iter()
        .filter(|block| block.kind == "step")
        .map(|block| block.label.as_str())
        .collect();

    let links: Vec<&str> = install
        .iter()
        .flat_map(|block| &block.spans)
        .filter(|span| !span.link.is_empty())
        .map(|span| span.link.as_str())
        .collect();

    assert_eq!(numbers, ["1", "2", "3"]);
    assert_eq!(
        links,
        ["https://github.com/hansdevs/rustscript/releases", "#commands"]
    );
}

#[test]
fn the_tour_has_the_sections_the_page_links_to() {
    let slugs: Vec<String> = tour().into_iter().map(|feature| feature.slug).collect();

    assert!(slugs.contains(&"install".to_string()));
    assert!(slugs.contains(&"commands".to_string()));
    assert!(slugs.contains(&"version-history".to_string()));
}

fn kinds(source: &str) -> Vec<(String, String)> {
    let wanted = source.trim();

    tour()
        .iter()
        .flat_map(|feature| &feature.blocks)
        .flat_map(|block| &block.lines)
        .find(|line| {
            line.tokens
                .iter()
                .map(|token| token.text.as_str())
                .collect::<String>()
                .trim()
                == wanted
        })
        .map(|line| {
            line.tokens
                .iter()
                .filter(|token| token.kind != "plain")
                .map(|token| (token.text.clone(), token.kind.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn pair(text: &str, kind: &str) -> (String, String) {
    (text.to_string(), kind.to_string())
}

#[test]
fn page_code_is_coloured_piece_by_piece() {
    assert_eq!(
        kinds("let count = 0"),
        [
            pair("let", "declaration"),
            pair("count", "variable"),
            pair("=", "operator"),
            pair("0", "number"),
        ]
    );

    assert_eq!(
        kinds("print(\"Hello, {name}!\")"),
        [
            pair("print", "builtin"),
            pair("(", "bracket"),
            pair("\"Hello, ", "string"),
            pair("{", "brace"),
            pair("name", "variable"),
            pair("}", "brace"),
            pair("!\"", "string"),
            pair(")", "bracket"),
        ]
    );

    assert_eq!(
        kinds("component card(title, note) {"),
        [
            pair("component", "declaration"),
            pair("card", "function"),
            pair("(", "bracket"),
            pair("title", "variable"),
            pair(",", "separator"),
            pair("note", "variable"),
            pair(")", "bracket"),
            pair("{", "bracket"),
        ]
    );

    assert_eq!(
        kinds("import \"ship.png\" as player"),
        [
            pair("import", "declaration"),
            pair("\"ship.png\"", "string"),
            pair("as", "declaration"),
            pair("player", "variable"),
        ]
    );

    assert_eq!(
        kinds("a \"A link\" { href: \"https://example.com\" }"),
        [
            pair("a", "tag"),
            pair("\"A link\"", "string"),
            pair("{", "bracket"),
            pair("href", "attribute"),
            pair(":", "separator"),
            pair("\"https://example.com\"", "string"),
            pair("}", "bracket"),
        ]
    );
}
