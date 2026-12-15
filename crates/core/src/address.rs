pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let escaped = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());

        match (bytes[index], escaped) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

pub fn query(address: &str) -> Vec<(String, String)> {
    let Some((_, query)) = address.split_once('?') else {
        return Vec::new();
    };

    let plain = |text: &str| decode(&text.replace('+', " "));

    query
        .split('#')
        .next()
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        .map(|(name, value)| (plain(name), plain(value)))
        .collect()
}

fn parameter(part: &str) -> Option<&str> {
    part.strip_prefix('{')?.strip_suffix('}')
}

fn is_name(text: &str) -> bool {
    let starts_well = text.starts_with(|first: char| first.is_alphabetic() || first == '_');

    starts_well
        && text
            .chars()
            .all(|character| character.is_alphanumeric() || character == '_')
}

pub fn parameters(pattern: &str) -> Vec<&str> {
    pattern.split('/').filter_map(parameter).collect()
}

pub fn is_well_formed(pattern: &str) -> bool {
    let names = parameters(pattern);
    let repeats = names
        .iter()
        .enumerate()
        .any(|(at, name)| names[..at].contains(name));

    let parts_fit = pattern.split('/').all(|part| match parameter(part) {
        Some(name) => is_name(name),
        None => !part.contains(['{', '}']),
    });

    pattern.starts_with('/') && parts_fit && !repeats
}

pub fn captures(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let wanted: Vec<&str> = pattern.split('/').collect();
    let given: Vec<&str> = path.split('/').collect();

    if wanted.len() != given.len() {
        return None;
    }

    let mut found = Vec::new();

    for (wanted, given) in wanted.into_iter().zip(given) {
        match parameter(wanted) {
            Some(name) if !given.is_empty() => found.push((name.to_string(), decode(given))),
            None if wanted == given => {}
            _ => return None,
        }
    }

    Some(found)
}
