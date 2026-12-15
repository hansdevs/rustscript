use rustscript_core::Bundle;

pub const MAP_NAME: &str = "app.wasm.map";

const SECTION_NAME: &str = "sourceMappingURL";
const CUSTOM_SECTION: u8 = 0;
const LISTED: &[&str] = &["rsx", "css"];

fn length(mut value: usize) -> Vec<u8> {
    let mut encoded = Vec::new();

    loop {
        let low = (value & 0x7f) as u8;
        value >>= 7;

        if value == 0 {
            encoded.push(low);
            return encoded;
        }

        encoded.push(low | 0x80);
    }
}

fn named(text: &str) -> Vec<u8> {
    let mut encoded = length(text.len());
    encoded.extend_from_slice(text.as_bytes());
    encoded
}

pub fn attach(mut wasm: Vec<u8>) -> Vec<u8> {
    let mut payload = named(SECTION_NAME);
    payload.extend(named(MAP_NAME));

    wasm.push(CUSTOM_SECTION);
    wasm.extend(length(payload.len()));
    wasm.extend(payload);

    wasm
}

fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);

    quoted.push('"');

    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            control if (control as u32) < 0x20 => quoted.push_str(&format!("\\u{:04x}", control as u32)),
            other => quoted.push(other),
        }
    }

    quoted.push('"');
    quoted
}

fn is_listed(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| LISTED.contains(&extension))
}

pub fn map(bundle: &Bundle) -> String {
    let files: Vec<&(String, String)> = bundle.files.iter().filter(|(path, _)| is_listed(path)).collect();

    let paths: Vec<String> = files.iter().map(|(path, _)| quoted(path)).collect();
    let contents: Vec<String> = files.iter().map(|(_, content)| quoted(content)).collect();

    let mappings: Vec<&str> = (0..files.len())
        .map(|index| if index == 0 { "AAAA" } else { "CCAA" })
        .collect();

    format!(
        "{{\"version\":3,\"sources\":[{}],\"sourcesContent\":[{}],\"names\":[],\"mappings\":\"{}\"}}",
        paths.join(","),
        contents.join(","),
        mappings.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_is_appended_after_the_module() {
        let attached = attach(vec![0, 97, 115, 109, 1, 0, 0, 0]);
        let section = &attached[8..];

        assert_eq!(section[0], CUSTOM_SECTION);
        assert_eq!(section[1] as usize, section.len() - 2);
        assert_eq!(section[2] as usize, SECTION_NAME.len());
        assert!(section.ends_with(MAP_NAME.as_bytes()));
    }

    #[test]
    fn long_lengths_use_more_than_one_byte() {
        assert_eq!(length(5), [5]);
        assert_eq!(length(300), [0xac, 0x02]);
    }

    #[test]
    fn the_map_lists_page_and_style_files_only() {
        let bundle = Bundle {
            entry: "app.rsx".to_string(),
            files: vec![
                ("app.rsx".to_string(), "let quote = \"hi\"\n".to_string()),
                (
                    "art/logo.png".to_string(),
                    "data:image/png;base64,AAAA".to_string(),
                ),
                ("app.css".to_string(), "p { margin: 0 }".to_string()),
            ],
        };

        assert_eq!(
            map(&bundle),
            "{\"version\":3,\"sources\":[\"app.rsx\",\"app.css\"],\
             \"sourcesContent\":[\"let quote = \\\"hi\\\"\\n\",\"p { margin: 0 }\"],\
             \"names\":[],\"mappings\":\"AAAA,CCAA\"}"
        );
    }
}
