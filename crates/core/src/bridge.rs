use crate::bundle::base64;
use crate::safe::sha256;

pub const SCRIPT: &str = include_str!("../assets/rustscript.js");

pub const NO_ICON: &str = "data:,";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn inline() -> String {
    format!("\n{SCRIPT}")
}

pub fn policy() -> String {
    format!(
        "script-src 'sha256-{}' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'",
        base64(&sha256(inline().as_bytes()))
    )
}

pub fn page(title: &str, icon: &str, settings: &str) -> String {
    format!(
        "<!doctype html>\n\
         <html lang=\"en\">\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n\
         <link rel=\"icon\" href=\"{}\">\n\
         <script {settings}>{}</script>\n\
         </head>\n\
         <body></body>\n\
         </html>\n",
        policy(),
        escape(title),
        escape(icon),
        inline()
    )
}

pub fn server_page(title: &str) -> String {
    page(title, NO_ICON, "data-server=\"/rustscript\"")
}
