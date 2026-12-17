use std::cell::RefCell;

const LIFETIME: &str = "Path=/; HttpOnly; SameSite=Lax";
const A_MONTH: u32 = 30 * 24 * 60 * 60;

const OVER_HTTPS: &str = "; Secure";

#[derive(Default)]
struct Seat {
    cookies: Vec<(String, String)>,
    changes: Vec<String>,
    secure: bool,
}

thread_local! {
    static SEAT: RefCell<Seat> = RefCell::default();
}

fn is_plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match is_plain(byte) {
            true => char::from(byte).to_string(),
            false => format!("%{byte:02X}"),
        })
        .collect()
}

fn keep(name: &str, value: Option<&str>) {
    let change = match value {
        Some(value) => format!(
            "{}={}; {LIFETIME}; Max-Age={A_MONTH}",
            encoded(name),
            encoded(value)
        ),
        None => format!("{}=; {LIFETIME}; Max-Age=0", encoded(name)),
    };

    SEAT.with(|seat| {
        let mut seat = seat.borrow_mut();

        let change = match seat.secure {
            true => format!("{change}{OVER_HTTPS}"),
            false => change,
        };

        seat.cookies.retain(|(kept, _)| kept != name);
        seat.cookies
            .extend(value.map(|value| (name.to_string(), value.to_string())));
        seat.changes.push(change);
    });
}

pub fn cookie(name: &str) -> Option<String> {
    SEAT.with(|seat| {
        seat.borrow()
            .cookies
            .iter()
            .find(|(kept, _)| kept == name)
            .map(|(_, value)| value.clone())
    })
}

pub fn set_cookie(name: &str, value: &str) {
    keep(name, Some(value));
}

pub fn clear_cookie(name: &str) {
    keep(name, None);
}

pub fn enter(header: &str, secure: bool) {
    let cookies = header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .map(|(name, value)| {
            (
                rustscript_core::address::decode(name),
                rustscript_core::address::decode(value),
            )
        })
        .collect();

    SEAT.with(|seat| {
        *seat.borrow_mut() = Seat {
            cookies,
            changes: Vec::new(),
            secure,
        }
    });
}

pub fn leave() -> Vec<String> {
    SEAT.with(|seat| std::mem::take(&mut *seat.borrow_mut()).changes)
}
