mod common;

use common::Session;
use rustscript_core::{App, Bundle, Diagnostic, Host};

fn project(files: &[(&str, &str)]) -> Bundle {
    Bundle {
        entry: files[0].0.to_string(),
        files: files
            .iter()
            .map(|(path, content)| (path.to_string(), content.to_string()))
            .collect(),
    }
}

fn problems(bundle: &Bundle) -> Vec<String> {
    match App::from_bundle(bundle, Host::new()) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.iter().map(Diagnostic::to_string).collect(),
    }
}

#[test]
fn imports_pull_in_code_styles_and_images() {
    let bundle = project(&[
        (
            "app.rsx",
            "import \"lib/theme.rsx\"\nimport \"app.css\"\nimport \"art/logo.png\"\npage {\n    p \"{accent}\"\n    img { src: \"{logo}\" }\n}\n",
        ),
        (
            "lib/theme.rsx",
            "import \"../shared.rsx\"\nlet accent = base + \"!\"\n",
        ),
        ("shared.rsx", "let base = \"purple\"\n"),
        ("app.css", "p { margin: 0 }"),
        ("art/logo.png", "data:image/png;base64,AAAA"),
    ]);

    let session = Session::launch(App::from_bundle(&bundle, Host::new()).unwrap());

    assert_eq!(
        session.html(),
        "<p>purple!</p><img src=\"data:image/png;base64,AAAA\">"
    );
    assert!(session.dom.stylesheet().ends_with("p { margin: 0 }"));
}

#[test]
fn files_that_import_each_other_load_once() {
    let bundle = project(&[
        ("app.rsx", "import \"other.rsx\"\nlet a = 1\n"),
        ("other.rsx", "import \"app.rsx\"\nlet b = 2\n"),
    ]);

    assert_eq!(problems(&bundle), Vec::<String>::new());
}

#[test]
fn problems_in_imported_files_name_that_file() {
    let bundle = project(&[
        ("app.rsx", "import \"parts/list.rsx\"\n"),
        ("parts/list.rsx", "let ok = 1\nprint(nope)\n"),
    ]);

    assert_eq!(problems(&bundle), ["parts/list.rsx:2:7: 'nope' is not defined"]);
}

#[test]
fn a_missing_import_points_at_the_import_line() {
    let bundle = project(&[("app.rsx", "let a = 1\nimport \"gone.rsx\"\n")]);

    assert_eq!(
        problems(&bundle),
        ["app.rsx:2:1: 'gone.rsx' is not part of this app"]
    );
}

#[test]
fn a_bundle_survives_being_written_and_read_back() {
    let bundle = project(&[
        ("app.rsx", "let text = \"line one\nline two\"\n"),
        ("styles/app.css", "p::after { content: \"→\" }\n"),
        ("empty.rsx", ""),
    ]);

    assert_eq!(Bundle::decode(&bundle.encode()), Ok(bundle));
    assert!(Bundle::decode("something else").is_err());
}

#[test]
fn font_imports_move_ahead_of_every_other_rule() {
    let bundle = project(&[
        ("app.rsx", "import \"app.css\"\npage { p \"hi\" }\n"),
        (
            "app.css",
            "@import url(\"https://example.com/font.css\");\np { margin: 0 }",
        ),
    ]);

    let session = Session::launch(App::from_bundle(&bundle, Host::new()).unwrap());
    let stylesheet = session.dom.stylesheet();

    assert!(stylesheet.starts_with("@import url(\"https://example.com/font.css\");"));
    assert!(stylesheet.ends_with("p { margin: 0 }"));
}

#[test]
fn an_imported_file_can_be_given_a_name() {
    let bundle = project(&[
        (
            "app.rsx",
            "import \"art/logo.png\" as badge\nimport \"art/logo.png\" as badge\npage {\n    img { src: \"{badge}\" }\n}\n",
        ),
        ("art/logo.png", "data:image/png;base64,AAAA"),
    ]);

    let session = Session::launch(App::from_bundle(&bundle, Host::new()).unwrap());

    assert_eq!(session.html(), "<img src=\"data:image/png;base64,AAAA\">");
}

#[test]
fn two_files_cannot_take_the_same_name() {
    let bundle = project(&[
        ("app.rsx", "import \"logo.png\"\nimport \"logo.svg\"\n"),
        ("logo.png", "data:image/png;base64,AAAA"),
        ("logo.svg", "data:image/svg+xml;base64,BBBB"),
    ]);

    assert_eq!(
        problems(&bundle),
        [
            "app.rsx:2:1: 'logo' is already 'logo.png'; give this file its own name with: import \"logo.svg\" as other_logo"
        ]
    );

    let renamed = project(&[
        ("app.rsx", "import \"logo.png\"\nimport \"logo.svg\" as outline\n"),
        ("logo.png", "data:image/png;base64,AAAA"),
        ("logo.svg", "data:image/svg+xml;base64,BBBB"),
    ]);

    assert_eq!(problems(&renamed), Vec::<String>::new());
}

#[test]
fn a_file_name_that_cannot_be_a_name_asks_for_one() {
    let bundle = project(&[
        ("app.rsx", "import \"2x.png\"\n"),
        ("2x.png", "data:image/png;base64,AAAA"),
    ]);

    assert_eq!(
        problems(&bundle),
        [
            "app.rsx:1:1: '2x.png' would be called '2x', which cannot be a name; pick one with: import \"2x.png\" as picture"
        ]
    );
}

#[test]
fn only_pictures_and_sounds_take_a_name() {
    let bundle = project(&[
        ("app.rsx", "import \"app.css\" as styles\n"),
        ("app.css", "p { margin: 0 }"),
    ]);

    assert_eq!(
        problems(&bundle),
        ["app.rsx:1:1: 'as' names an image or a sound, and 'app.css' is neither"]
    );

    let unknown = project(&[("app.rsx", "import \"notes.txt\"\n"), ("notes.txt", "hello")]);

    assert_eq!(
        problems(&unknown),
        ["app.rsx:1:1: '.txt' files cannot be imported; use .rsx, .css, an image or a sound"]
    );
}

#[test]
fn a_sound_is_imported_and_played() {
    let bundle = project(&[
        (
            "app.rsx",
            "import \"hit.wav\"\npage {\n    button \"Hit\" { on click { play(hit) } }\n}\n",
        ),
        ("hit.wav", "data:audio/wav;base64,AAAA"),
    ]);

    let mut session = Session::launch(App::from_bundle(&bundle, Host::new()).unwrap());

    session.click("button", "Hit");
    session.click("button", "Hit");

    assert_eq!(
        session.played(),
        ["data:audio/wav;base64,AAAA", "data:audio/wav;base64,AAAA"]
    );
}
