use rustscript_core::{App, Bundle, Host};
use rustscript_native::{Headless, Size};

const SIZE: Size = Size {
    width: 320,
    height: 200,
};

fn headless(files: &[(&str, &str)]) -> Headless {
    let bundle = Bundle {
        entry: files[0].0.to_string(),
        files: files
            .iter()
            .map(|(path, content)| (path.to_string(), content.to_string()))
            .collect(),
    };

    let app = App::from_bundle(&bundle, Host::new()).expect("the page should load");

    Headless::new(app, SIZE).expect("the page should start")
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * SIZE.width + x) * 4) as usize;
    [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
}

#[test]
fn styles_from_the_page_and_from_css_files_are_painted() {
    let mut page = headless(&[
        (
            "app.rsx",
            "import \"app.css\"\npage {\n    style { bg: \"rgb(10, 20, 30)\" }\n    div { class: \"banner\" }\n    div { style { h: \"30px\" bg: \"rgb(0, 0, 255)\" } }\n}\n",
        ),
        ("app.css", ".banner { background: rgb(255, 0, 0); height: 40px; }"),
    ]);

    let pixels = page.pixels();

    assert_eq!(pixel(&pixels, 5, 5), [255, 0, 0]);
    assert_eq!(pixel(&pixels, 5, 55), [0, 0, 255]);
    assert_eq!(pixel(&pixels, 5, 150), [10, 20, 30]);
}

#[test]
fn a_real_click_runs_the_handler_and_repaints() {
    let mut page = headless(&[(
        "app.rsx",
        r#"
let lit = false

fn colour(flag) {
    if flag { return "rgb(0, 200, 0)" }
    return "rgb(200, 0, 0)"
}

page {
    button "Switch" {
        style { w: "200px" h: "50px" border: "none" }
        on click { lit = not lit }
    }
    div { style { h: "40px" bg: "{colour(lit)}" } }
}
"#,
    )]);

    assert_eq!(pixel(&page.pixels(), 20, 70), [200, 0, 0]);

    page.click(20.0, 20.0);

    assert_eq!(pixel(&page.pixels(), 20, 70), [0, 200, 0]);

    page.click(20.0, 20.0);

    assert_eq!(pixel(&page.pixels(), 20, 70), [200, 0, 0]);
}

#[test]
fn text_is_drawn() {
    let mut page = headless(&[(
        "app.rsx",
        "page {\n    style { bg: \"rgb(0, 0, 0)\" fg: \"rgb(255, 255, 255)\" }\n    h1 \"RustScript\" { style { size: \"40px\" } }\n}\n",
    )]);

    let pixels = page.pixels();
    let lit = pixels.chunks(4).filter(|pixel| pixel[0] > 200).count();

    assert!(
        lit > 500,
        "only {lit} bright pixels, so the heading was not drawn"
    );

    let png = page.png().expect("the image should encode");

    assert_eq!(&png[1..4], b"PNG");

    if let Ok(path) = std::env::var("RUSTSCRIPT_SHOT") {
        std::fs::write(path, png).expect("the screenshot should be written");
    }
}
