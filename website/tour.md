## Variables
There is one way to make a variable.
```rsx
let name = "World"
let count = 0
```
You can change it later. You cannot change one you never made, and the error tells you the line.
```rsx
let count = 0
count = count + 1
count += 1
```

## Text
Anything inside braces is code.
```rsx
let name = "World"
print("Hello, {name}!")
print("{name.upper()} has {len(name)} letters")
```
Quotes work inside the braces too.
```rsx
let parts = ["tea", "ink"]
print("We have {parts.join(", ")}")
```

## Numbers
Dividing two whole numbers gives a whole number. If you wanted 3.5 you have to say so.
```rsx
print(7 / 2)      # 3
print(7.0 / 2)    # 3.5
print(7 % 2)      # 1
```
`random()` returns a number from 0 up to 1. `sin`, `cos`, `sqrt` and `pi()` are also built in.
```rsx
let roll = floor(random() * 6) + 1
let height = sin(pi() / 2)
```

## Lists
Lists start at 0. Asking for -1 gives you the last item.
```rsx
let scores = [3, 2, 5]
print(scores[0])     # 3
print(scores[-1])    # 5
```
`push` gives you a new list and leaves the old one alone.
```rsx
let scores = [3, 2, 5]
let more = push(scores, 9)
print(scores)    # [3, 2, 5]
print(more)      # [3, 2, 5, 9]
```

## Records
A record is a few named values kept together.
```rsx
let person = { name: "Ada", age: 36 }
person.age += 1
print("{person.name} is {person.age}")
```
A record inside a list can be changed in place.
```rsx
let dots = [{ x: 1, y: 2 }, { x: 5, y: 8 }]
dots[0].x += 1
```

## Functions
```rsx
fn double(n) {
    return n * 2
}
```
You can call a function above the line where you wrote it.
```rsx
print(double(21))

fn double(n) {
    return n * 2
}
```

## Loops
There are two kinds. Both understand `break` and `continue`.
```rsx
for item in ["a", "b", "c"] {
    if item == "b" { continue }
    print(item)
}

let n = 0
while true {
    n += 1
    if n == 3 { break }
}
```

## Pages
A page is a list of elements. The text goes right after the element's name. Nothing needs closing.
```rsx
page {
    h1 "Hello"
    p "This is a whole web page."
}
```
Elements go inside elements. Attributes are a name, a colon and a value.
```rsx
page {
    div {
        h1 "Title"
        a "A link" { href: "https://example.com" }
    }
}
```

Give a page an address and an app can have several. A link to another page switches to it without reloading, so variables keep their values, and the back button works.
```rsx
page "/" {
    title: "Home"
    h1 "Home"
    a "About" { href: "/about" }
}

page "/about" {
    title: "About"
    h1 "About"
    a "Home" { href: "/" }
}
```
A page with no address shows for every address no other page has. That makes it the place for a "not found" message.
A name in braces stands for a part of the address that varies, and inside the page it is a variable. `query` reads a value from after the question mark, and gives empty text when it is not there.
```rsx
page "/notes/{id}" {
    h1 "Note {id}"
    p "Showing tab {query("tab")}"
}
```

## Events
Put what should happen inside `on`. Change a variable and the page updates itself.
```rsx
let count = 0

page {
    h1 "{count}"
    button "Add 1" { on click { count += 1 } }
}
```
Only the part that changed is touched, so a text box keeps its cursor while you type. `event.value` is what was typed.
```rsx
let name = ""

page {
    input {
        value: "{name}"
        on input { name = event.value }
    }
    p "Hello, {name}"
}
```

## Timers
`on second` runs once a second and `on frame` runs before every repaint, about 60 times a second. Nobody has to click. They stop when their element leaves the page.
```rsx
let seconds = 0

page {
    p "{seconds} seconds" { on second { seconds += 1 } }
}
```

## Keys and the pointer
An `on` at the top of a page listens to the whole page. `event.key` is the key that was pressed.
```rsx
let last = ""

page {
    on keydown { last = event.key }

    p "You pressed {last}"
}
```
`held` reports whether a key is down right now. `event.dt` is the time since the last frame in seconds, which keeps movement at the same speed on every screen.
```rsx
let x = 100.0

page {
    on frame {
        if held("ArrowLeft") { x -= 200 * event.dt }
        if held("ArrowRight") { x += 200 * event.dt }
    }

    p "x is {round(x)}"
}
```
On a pointer event such as `on pointermove`, `event.x` and `event.y` are the position inside the element.

## Lists on the page
`for` and `if` work inside a page. A button inside a loop knows which row it is in.
```rsx
let items = ["tea", "ink", "pens"]

fn without(list, gone) {
    let kept = []
    for item in list {
        if item != gone { kept = push(kept, item) }
    }
    return kept
}

page {
    for item in items {
        p "{item}"
        button "Remove" { on click { items = without(items, item) } }
    }

    if len(items) == 0 {
        p "Nothing left."
    }
}
```

## Components
A component is a named piece of page that takes values. Define it once and place it wherever it is needed.
```rsx
component card(title, note) {
    div {
        class: "card"
        h3 "{title}"
        p "{note}"
    }
}

page {
    card("Tea", "Green, two minutes")
    card("Ink", "Black, one bottle")
}
```
A component can contain anything a page can: loops, conditions, events and other components. It can read and change the page's variables.
```rsx
let cart = []

component product(name, price) {
    p "{name} costs {price}"
    button "Add" { on click { cart = push(cart, name) } }
}

page {
    for item in [{ name: "Tea", price: 4 }, { name: "Ink", price: 9 }] {
        product(item.name, item.price)
    }

    p "{len(cart)} in the cart"
}
```
Values that come from Rust are still checked inside a component, so a misspelled field stops the build.

## Dropdowns
`details` hides its content until its `summary` is clicked. The browser opens and closes it, so no variable is needed. `open: true` makes one start open.
```rsx
page {
    details {
        summary "Shipping"
        p "Orders leave within two days."
    }

    details {
        open: true
        summary "Returns"
        p "Send it back within a month."
    }
}
```
The version history at the bottom of this page is built this way.

## Styles
CSS still works. Import a stylesheet and use classes like you always have.
```rsx
import "app.css"

page {
    p "Styled the usual way" { class: "note" }
}
```
Or write the style next to the element. The common properties have short names, and a few need no value at all.
```rsx
page {
    div {
        style { pad: "20px" bg: "#1b1915" radius: "4px" row gap: "8px" }
        p "Side"
        p "by side"
    }
}
```

## Images and sounds
An imported image becomes a variable named after the file. `as` gives it a different name.
```rsx
import "logo.png"
import "ship.png" as player

page {
    img { src: logo }
    img { src: player }
}
```
Sounds are imported the same way and played with `play`.
```rsx
import "hit.wav"

page {
    button "Play" { on click { play(hit) } }
}
```
Supported images are `png`, `jpg`, `gif`, `svg`, `webp`, `ico` and `bmp`. Supported sounds are `wav`, `mp3` and `ogg`. Both are embedded in the app, so there are no extra files to host.

## Drawing
A `canvas` can have a `draw` block. It is redrawn every time the page updates.
```rsx
let ball = { x: 40.0, y: 60.0 }

page {
    on frame { ball.x += 60 * event.dt }

    canvas {
        width: 320
        height: 200

        draw {
            rect(0, 180, 320, 20, "#2e2a23")
            circle(ball.x, ball.y, 8, "#eb5221")
            line(0, 0, 320, 180, "#ece7dc")
            text("Score", 10, 10, "#ece7dc")
        }
    }
}
```
- `rect(x, y, width, height, colour)` fills a rectangle.
- `circle(x, y, radius, colour)` fills a circle.
- `line(x, y, to_x, to_y, colour)` draws a line. A sixth value sets how thick it is.
- `text(words, x, y, colour)` writes text. A fifth value sets its size.
- `image(picture, x, y)` draws an imported image. Add a width and a height to resize it.
The canvas is cleared before each redraw, and its background comes from CSS. A `draw` block cannot change variables.
The Pong starter uses all of this. Its rules are in Rust, and its input, drawing and sound are in `.rsx`.
```sh
rustscript new pong --pong
```

## Rust
When the page needs real work done, write that part in Rust. Mark one module with the name of the page.
[starter rust]
Then the page says what it takes from Rust and uses it.
[starter page]
Those two files are the whole project that `rustscript new` makes. It is running right here.
[live]

## What crosses
- Anything `pub` in the module crosses to the page. Anything private stays in Rust.
- `start()` makes the state. The page reads it as `state`.
- The page cannot change `state`. It calls a function, Rust changes it, and the page updates.
- A function that takes `&mut State` changes things. One that takes `&State` only looks.

## When Rust says no
A Rust function can return `Result`. When it returns an error, the rest of the click's code is skipped and `problem()` holds the message until the next click.
```rust
pub fn log_in(state: &mut State, name: String) -> Result<(), String> {
    if name.is_empty() {
        return Err("Type a name first.".to_string());
    }

    state.user = name;
    Ok(())
}
```
```rsx
use rust { state, log_in }

let name = ""

page {
    input { value: "{name}" on input { name = event.value } }
    button "Log in" { on click { log_in(name) } }

    if problem() != "" {
        p "{problem()}"
    }
}
```
A page that never asks for `problem()` shows the failure as an error at the bottom of the page instead.

## The build checks
If the page and the Rust stop agreeing, the build stops and tells you where, in both files. These are real errors from the project above after changing two lines of the page.
[build error]

## JavaScript
You do not write any, and none is made from your code.
Browsers will not let WebAssembly touch the page without some, so about 13 KB of it ships inside the page. It is the same 13 KB for every app.
A Content-Security-Policy in the page allows that one script and no other. Injected scripts and `javascript:` links are blocked by the browser, and an `onclick`-style attribute is a build error.

## Without a browser
The same app opens in a normal window. No browser and no JavaScript engine are involved.
```sh
rustscript run
```
This side is newer than the browser side, and it shows in places.

## On a server
The same app can run on a server instead of in the browser. Nothing in the `.rsx` or the Rust changes.
```sh
rustscript run server
```
Each visitor gets their own copy of the state, kept on the server. A click travels to the server, your Rust runs there, and only the parts of the page that changed travel back. The browser never receives your Rust, so it can hold a secret key or talk to a database.
Every Rust function a visitor sets off is logged as it happens, with how long it took and how much memory the server is using.
```text
     8.4s  visitor 1   click   add_slowly(1)               1s  166 KiB
     8.8s  visitor 1   click   add(1)                    98µs  167 KiB
```
Add `r4` to cap memory at 4 GiB, `c4` to use 4 cores and `s500` to allow 500 visitors at once. The defaults are 1 GiB, every core and 2000 visitors. A limit above what the machine has is lowered to fit.
```sh
rustscript run server r4 c4 s500
```
When the server is full, the oldest visitor that has not interacted with the page is disconnected first. New visitors are only refused when every visitor is active.
A panic in a Rust function closes that visitor's session. Other visitors are not affected.
The server listens on localhost only. To serve it publicly, run it behind a reverse proxy such as Caddy or nginx, which also provides HTTPS.
While a call is on its way to the server, the element that sent it and the page's `body` carry `data-busy`. Style that to show something is happening.
```css
button[data-busy] { opacity: 0.5; }
```

## With axum
The built-in server only serves your app. When you also need API routes, webhooks or anything else a web server does, put the app inside [axum](https://docs.rs/axum/latest/axum/).
Add `features = ["axum"]` to the `rustscript` line in `Cargo.toml`, then add axum and tokio below it.
```toml
axum = "0.8"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "net"] }
```
`router` gives you an axum router with the app at `/`. Add your own routes to it like any other.
```rust
async fn total() -> Json<i64> {
    Json(TOTAL.load(Ordering::Relaxed))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = rustscript::axum::router(counter::app, "Counter")
        .route("/api/total", get(total));

    let listener = TcpListener::bind("127.0.0.1:3000").await?;

    axum::serve(listener, app).await
}
```
The page and the API are one program, so they share data without calling each other over the network. Start it with `cargo run`. The log and the `data-busy` marker work the same way.

## Logins
On a server, your Rust can read and set cookies for the visitor it is working for. Scripts in the browser cannot read cookies set this way. `start()` runs when a visitor arrives, so it is the place to recognise one who is coming back.
```rust
use rustscript::visitor;

pub fn start() -> State {
    State {
        session: visitor::cookie("session").unwrap_or_default(),
    }
}

pub fn log_in(state: &mut State, token: String) {
    visitor::set_cookie("session", &token);
    state.session = token;
}
```
`visitor::clear_cookie` logs them out. Keep a session token in the cookie, not a name or a password. Cookies are marked `Secure` when the reverse proxy sends `X-Forwarded-Proto: https`. In the browser-only build there is no server to hold a cookie, so `cookie` finds nothing.

## Live reload
Save a `.rsx` or `.css` file and the page updates where it stands, without losing what you typed. Save a `.rs` file and the Rust is rebuilt.
```sh
rustscript dev
```
The dev server only accepts local requests and does not serve hidden files such as `.env` or `.git`.

## Install
1. Get the `rustscript` command
On macOS and Linux, paste this into a terminal.
```sh
curl -fsSL https://raw.githubusercontent.com/hansdevs/rustscript/main/install.sh | sh
```
The installer verifies the download against the checksum published with the release.
On Windows, download `rustscript-windows-x86_64.exe` from the [releases page](https://github.com/hansdevs/rustscript/releases).
2. Add the WebAssembly target
Skip this step if your page has no Rust behind it. It needs Rust 1.88 or newer.
```sh
rustup target add wasm32-unknown-unknown
```
3. Get the colours in VS Code
This step is optional. The extension gives `.rsx` files the colours you see on this page.
```sh
code --install-extension Hansg123.rustscript
```
That is everything. [Start a project](#commands) next.

## Commands
Everything goes through one command. This starts a project and serves it.
```sh
rustscript new counter
cd counter
rustscript dev
```
You get a folder with the files that matter, and a page at `localhost:8080` that reloads as you save.
- `app.rsx` is the page.
- `app.css` is its styles.
- `src/lib.rs` is the Rust behind it.
- `Cargo.toml` tells Rust how to build it.
If you only want a page and no Rust, ask for that.
```sh
rustscript new hello --page
```
Or a small game.
```sh
rustscript new pong --pong
```
These are all the commands. Each takes a folder or a `.rsx` file, and uses the folder you are in if you give it nothing.
- `rustscript new <name>` starts a project.
- `rustscript dev` serves it and reloads as you save.
- `rustscript run` opens it in a normal window, with no browser.
- `rustscript run server` runs the app on a server and logs every call. `r4`, `c4` and `s500` cap memory, cores and visitors.
- `rustscript build` writes the finished web version into `dist`.
- `rustscript check` looks for mistakes without building anything.
- `rustscript shot <page> <png>` draws a page into an image.
`dev` and `run server` use port 8080. If it is taken they move up to the next free one, and `-p 3000` asks for a different port.

## Future ideas
These are under consideration.
- Publishing the library on crates.io.
- Live reload and per-visitor rate limits in server mode.
- Timers, sound and drawing in the native window.
- Running slow Rust functions off the page's thread.
- Keys for list rows, so a reordered list keeps its rows.
- Serving images and sounds as separate files.


## Version history
### v0.2.1 | December 17, 2026
- Components with parameters.
- Keyboard and pointer input: `on` at the top of a page, `held`, `event.x`, `event.y` and `event.dt`.
- Canvas drawing with `draw`: rectangles, circles, lines, text and images.
- Sound imports with `play`. `as` renames an import.
- `random`, `sin`, `cos`, `sqrt` and `pi`. Records inside lists can be changed in place.
- `rustscript new <name> --pong` creates a small game.
- Security: pages only run the built-in script. Inline handlers and `javascript:` links are blocked.
- Security: server mode isolates slow connections and panics, rejects cross-site requests and limits visitors and memory.
- Security: the dev server only accepts local requests and does not serve hidden files.
- Security: the installer verifies release checksums.

### v0.2.0 | December 15, 2026
- Rebuilt from scratch as the front end for Rust. The JavaScript generator is gone.
- A `.rsx` page pairs with a Rust module, and the build checks one against the other.
- Runs in the browser as WebAssembly, or in a normal window with no JavaScript engine.
- Runs on a server with `run server`, or inside [axum](https://docs.rs/axum/latest/axum/) next to your own routes.
- An app can have several pages, each with its own address, and an address can carry values.
- `on second` and `on frame` run without anyone clicking.
- A Rust function can return `Result`, and on a server it can read and set the visitor's cookies.
- The page updates only what changed, so a text box keeps its cursor.
- Errors name the file, the line and the column.
- New commands: `new`, `dev`, `build`, `run`, `run server`, `check` and `shot`.
- `.rsx` files get their own colours in VS Code.

### v0.1.1 | March 1, 2026
- Preview builds are written to `.rustscript` next to the source files, not the system temp folder.
- Compiler cleanup: every clippy warning fixed and the code formatted.
- The import resolver and the code that opens the browser were each merged into one place.
- Moved to Rust 2024 idioms and removed dead code.

### v0.1.0 | February 28, 2026, the original HackUSU edition
- First release: a lexer, parser and code generator that turned one `.rsx` file into one HTML page.
- An interpreter for the terminal, a dev server with live reload and a VS Code extension.
- A one-line installer for macOS and Linux.
- Image imports and more than 40 short style names.
- Functions, loops, lists and text with code inside braces.
