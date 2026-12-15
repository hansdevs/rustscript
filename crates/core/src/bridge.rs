pub const SCRIPT: &str = include_str!("../assets/rustscript.js");

pub const NO_ICON: &str = "data:,";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

pub fn page(title: &str, icon: &str, settings: &str) -> String {
    format!(
        "<!doctype html>\n\
         <html lang=\"en\">\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n\
         <link rel=\"icon\" href=\"{icon}\">\n\
         <script {settings}>\n{SCRIPT}</script>\n\
         </head>\n\
         <body></body>\n\
         </html>\n",
        escape(title)
    )
}

pub fn server_page(title: &str) -> String {
    page(title, NO_ICON, "data-server=\"/rustscript\"")
}
