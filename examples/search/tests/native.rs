#![cfg(feature = "native")]

use rustscript::{Headless, Size};

const SIZE: Size = Size {
    width: 760,
    height: 620,
};

#[test]
fn the_search_page_draws_without_a_browser() {
    let mut page = Headless::new(search::places::app(), SIZE).expect("the app should start");

    let pixels = page.pixels();
    let background = [pixels[0], pixels[1], pixels[2]];
    let drawn = pixels.chunks(4).filter(|pixel| pixel[..3] != background).count();

    assert_eq!(background, [11, 11, 15]);
    assert!(drawn > 20_000, "only {drawn} pixels differ from the background");

    if let Ok(path) = std::env::var("RUSTSCRIPT_SHOT") {
        std::fs::write(path, page.png().expect("the image should encode"))
            .expect("the image should be written");
    }
}
