# RustScript

Write the page in `.rsx`. Write the logic in Rust. Ship one WebAssembly file to the browser, run the same app on a server, or open it in a native window that has no JavaScript engine in it at all.

```
app.rsx ──┐
app.css ──┼──▶  rustscript build
lib.rs  ──┘            │
                       ├──▶  browser
                       ├──▶  server
                       └──▶  native
```

| Runs in | What you get |
|---|---|
| **Browser** | `app.wasm` and a fixed 13 KB bridge inside the page |
| **Server** | Your Rust stays on your machine, with one state per visitor |
| **Native window** | One window with real CSS and no JavaScript |

You never write JavaScript or HTML, and none is generated from your code. A Content-Security-Policy in the page allows the fixed bridge and no other script.

The [website](https://hansdevs.github.io/rustscript/) walks through every feature with examples.

---

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/hansdevs/rustscript/main/install.sh | sh
```

Windows: download `rustscript-windows-x86_64.exe` from the [releases page](https://github.com/hansdevs/rustscript/releases).

The installer verifies the download against the `SHA256SUMS` file published with the release. It installs the newest release into a user folder that is already on your `PATH`, or into `~/.local/bin`. Set `RUSTSCRIPT_VERSION=v0.2.2` to choose the release, or `INSTALL_DIR=~/bin` to choose the folder.

A project with Rust behind it also needs Rust 1.88 or newer and `rustup target add wasm32-unknown-unknown`. A page-only project needs neither.

To build from source instead:

```sh
git clone https://github.com/hansdevs/rustscript
cd rustscript
rustup target add wasm32-unknown-unknown
cargo install --path crates/cli
```

---

## A page with no Rust

```sh
rustscript new hello --page
rustscript dev hello
```

`hello/app.rsx`:

```python
import "app.css"

let count = 0

page {
    main {
        h1 "{count}"

        button "Add 1" {
            on click { count += 1 }
        }
    }
}
```

Page-only apps run on a prebuilt runtime, so they need no Rust toolchain once `rustscript` is installed.

---

## Rust behind the page

```sh
rustscript new counter
cd counter
rustscript dev
```

`src/lib.rs` is ordinary Rust inside one marked module:

```rust
#[rustscript::app("app.rsx")]
pub mod counter {
    pub struct State {
        pub count: i64,
        pub history: Vec<i64>,
    }

    pub fn start() -> State {
        State { count: 0, history: Vec::new() }
    }

    pub fn add(state: &mut State, amount: i64) {
        state.count += amount;
        state.history.push(state.count);
    }

    pub fn is_prime(number: i64) -> bool {
        number > 1 && (2..number).take_while(|d| d * d <= number).all(|d| number % d != 0)
    }
}
```

`app.rsx` says what it takes from Rust and uses it:

```python
use rust { state, add, is_prime }

page {
    h1 "{state.count}"

    if is_prime(state.count) {
        p "prime"
    }

    button "Add 1" { on click { add(1) } }
}
```

### How the two pieces fit

| In the Rust module | What the page gets |
|---|---|
| `pub fn start() -> State` | the app's state, read as `state` |
| `pub` fields of a `pub struct` | fields the page can read |
| private fields | nothing: they stay in Rust |
| `pub fn name(state: &mut State, ...)` | an action: it changes state and the page redraws |
| `pub fn name(state: &State, ...)` | a query: it reads state |
| any other `pub fn` | a plain function |

Types that can cross: `i64` and the other integer types, `f64`, `bool`, `String`, `&str` parameters, `Vec<T>`, `Option<T>` and any `pub struct` in the module.

The page cannot assign to `state`. It calls an action, Rust changes the state, and only the parts of the page that changed are touched.

### The build checks the fit

`cargo build` reads the page while it compiles the module. A mismatch fails the build and names both sides:

```
error: app.rsx:29:17: search() is called with 2 arguments, but the Rust function is search(query: str)
   --> src/lib.rs:105:12
    |
105 |     pub fn search(state: &mut State, query: String) {
    |            ^^^^^^

error: app.rsx:49:33: Place has no field 'nmae'; its fields are: name, region, population
  --> src/lib.rs:28:16
   |
28 |     pub struct Place {
   |                ^^^^^
```

---

## Commands

| Command | What it does |
|---|---|
| `rustscript new <name> [--page] [--pong]` | Start a project. `--page` makes one with no Rust, `--pong` makes a small game. |
| `rustscript dev [path] [-p port]` | Serve with live reload. `--open` opens a browser. |
| `rustscript build [path] [-o dir]` | Build the web version into `dist/`. |
| `rustscript run [path]` | Open the app in a native window. |
| `rustscript run server [path] [r4] [c4] [s500]` | Run the app on a server and log every call. `r4` caps memory at 4 GiB, `c4` caps cores at 4, `s500` allows 500 visitors at once. |
| `rustscript check [path]` | Check the page without building. |
| `rustscript shot <page> <png>` | Render a `.rsx` page to an image. `--size 800x600` sets the size. |

A path is a `.rsx` file or a project folder, and defaults to the current folder. `dev` and `run server` use port 8080 and move up to the next free one if it is taken.

### Live reload

| You edit | What happens |
|---|---|
| a `.rsx` or `.css` file | the page updates in place; Rust state and page variables are kept |
| a `.rs` file or `Cargo.toml` | the Rust side is rebuilt and the app restarts |
| the page so it no longer fits | the error appears over the page and clears when you fix it |

---

## The three runtimes

### Browser

`rustscript build` writes three files for a Rust-backed app:

| File | Size in the `examples/search` demo |
|---|---|
| `index.html` | 13.7 KB, almost all of it the bridge |
| `app.wasm` | 333 KB (110 KB with Brotli) |
| `app.wasm.map` | 3 KB, your `.rsx` and `.css` files for the browser's developer tools |

The bridge inside `index.html` is the one piece of JavaScript in the system, and it is the same for every app. Browsers give WebAssembly no way to touch the page directly, so the bridge forwards calls such as "create an element" and "set this text". It contains no application logic.

`index.html` carries a Content-Security-Policy that allows the bridge by its hash. The browser refuses any other script.

In the developer tools' Sources panel the app shows up as `app.rsx`, `app.css` and `app.wasm`. The listing is for reading: breakpoints do not stop inside `.rsx` yet.

### Native window

`rustscript run` draws the same page with [Blitz](https://github.com/DioxusLabs/blitz): real HTML layout and real CSS, driven directly from Rust. There is no JavaScript engine in the process.

Blitz is still a beta. On the native runtime today:

- `click`, `input`, `keydown`, `keyup`, `focus` and `blur` are delivered.
- `on change` fires as you type, the same as `on input`.
- `event.checked` is always `false`.
- Input placeholders are not drawn.

### Server

`rustscript run server` runs the whole app on your machine instead of in the browser. Each visitor gets a separate copy of the state. A click is sent to the server, the Rust runs there, and only the changed parts of the page are sent back. The browser never receives the Rust, so it can hold a secret key or talk to a database.

| Limit | Default | Flag |
|---|---|---|
| Memory | 1 GiB | `r4` for 4 GiB |
| Cores | all | `c4` for 4 |
| Visitors at once | 2000 | `s500` for 500 |

When the server is full, the oldest visitor that has not interacted with the page is disconnected first. A panic in a Rust function closes that visitor's session only.

The server listens on localhost only. To serve it publicly, run it behind a reverse proxy such as Caddy or nginx, which also provides HTTPS.

For API routes or webhooks next to the app, `rustscript::axum::router(app, "Title")` returns an [axum](https://docs.rs/axum/latest/axum/) router with the app at `/`. Enable it with `features = ["axum"]`. `examples/api` shows a page and an API route in one program.

On a server, Rust can read and set the visitor's cookies with `rustscript::visitor::{cookie, set_cookie, clear_cookie}`.

---

## Language

```python
let name = "World"                  # variables
let items = [1, 2, 3]               # lists
let person = { name: "Ada", age: 36 }   # records

fn double(n) {                      # functions
    return n * 2
}

if len(items) > 2 and not false {   # conditions
    print("Hello, {name.upper()}!") # text with {expressions} inside
}

for item in items {                 # loops, with break and continue
    if item == 2 { continue }
    print(double(item))
}
```

| | |
|---|---|
| Types | `int`, `float`, `str`, `bool`, `list`, `record`, `none` |
| Arithmetic | `+ - * / %`; dividing two ints gives an int |
| Comparison | `== != < > <= >=` |
| Logic | `and`, `or`, `not` |
| Assignment | `=`, `+=`, `-=`, `*=`, `/=`, also `list[i] = x`, `record.field = x` and `list[i].field = x` |
| Functions | `print len str int float type range push pop slice keys abs min max round floor now copy query problem held random sin cos sqrt pi play` |
| Components | `component name(values) { }`, placed with `name(values)` |
| Drawing | `rect circle line text image`, inside `draw { }` on a `canvas` |
| Text methods | `.upper() .lower() .trim() .contains(s) .starts_with(s) .ends_with(s) .replace(a, b) .split(s) .length` |
| List methods | `.join(s) .contains(x) .length` |

`push(list, x)` returns a new list and leaves the original alone. Negative indexes count from the end. `copy(text)` puts text on the clipboard. `random()` gives a number from 0 up to 1.

Imports:

```python
import "components/header.rsx"      # more code
import "app.css"                    # a stylesheet
import "images/logo.png"            # an image, available as the variable `logo`
import "images/ship.png" as player  # the same, under a name you choose
import "hit.wav"                    # a sound, played with play(hit)
```

Supported images are `png`, `jpg`, `gif`, `svg`, `webp`, `ico` and `bmp`. Supported sounds are `wav`, `mp3` and `ogg`. Both are embedded in the app, so there are no extra files to host.

---

## Pages

```python
page {
    style { bg: "#0b0b0f" fg: "#e8e6f2" }

    div {
        class: "card"
        style { pad: "20px" radius: "4px" col gap: "8px" }

        h1 "Title"
        a "Docs" { href: "https://example.com" }

        input {
            value: "{draft}"
            on input { draft = event.value }
        }

        for item in items {
            p "{item}"
        }

        if len(items) == 0 {
            p "Nothing yet"
        }
    }
}
```

- **The page title** is `title: "..."` at the top of the `page` block. An `icon.png` next to the page becomes the tab icon.
- **Attributes** are `name: value`. A `true` value sets the attribute and `false` leaves it off.
- **Events** are `on click`, `on input`, `on change`, `on submit`, `on keydown`, `on keyup` and other DOM events. Inside a handler, `event.value`, `event.key` and `event.checked` describe what happened, and `event.x` and `event.y` say where the pointer was.
- **Timers** are `on second` and `on frame`. `event.dt` is the time since the last one, in seconds.
- **Page-level handlers** are `on` blocks at the top of the `page` block. They listen to the whole page, which suits key handlers.
- **A Rust function that fails** returns `Result`, and `problem()` holds its message until the next event.
- **Handlers inside a loop** see that row's loop variable.
- **Styles** can live in a `.css` file, in a `style { }` block, or both. Values may contain `{expressions}`.

Style shorthands:

| Shorthand | CSS |
|---|---|
| `bg` `fg` | `background` `color` |
| `size` `font` `weight` `lh` `align` `spacing` | font size, family, weight, line height, text align, letter spacing |
| `pad` `pt` `pb` `pl` `pr` `px` `py` | padding |
| `m` `mt` `mb` `ml` `mr` `mx` `my` | margin |
| `w` `h` `minw` `maxw` `minh` `maxh` | sizing |
| `radius` `shadow` | `border-radius` `box-shadow` |
| `items` `justify` `gap` `wrap` `grow` `shrink` `basis` `cols` `rows` | flex and grid |

Flags that take no value: `row`, `col`, `center`, `hidden`, `pointer`, `scroll`, `clip`, `nowrap`, `bold`, `italic`, `underline`, `strike`, `uppercase`, `lowercase`, `capitalize`, `fixed`, `absolute`, `relative`, `sticky`, `inline`, `block`, `grid`.

Any other name is passed through as plain CSS, such as `border: "1px solid red"`.

### Components

A component is a named piece of page that takes values. It can contain anything a page can, including other components, and it can read and change the page's variables.

```python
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

Values that come from Rust are still checked inside a component, so a misspelled field fails the build.

### Dropdowns

`details` hides its content until its `summary` is clicked. The browser opens and closes it, so no variable is needed.

```python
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

### Several pages

Give a page an address and an app can have several. A link between them switches without reloading, and the back button works.

```python
page "/" {
    title: "Home"
    a "Note 7" { href: "/notes/7?tab=text" }
}

page "/notes/{id}" {
    title: "Note {id}"
    h1 "Note {id}"
    p "Showing tab {query("tab")}"
}
```

A page with no address shows for every address no other page has.

### Keys, drawing and sound

`held(key)` reports whether a key is down right now. A `canvas` can have a `draw` block, which is redrawn every time the page updates.

```python
import "hit.wav"

let ball = { x: 40.0, y: 60.0 }

page {
    on frame {
        if held("ArrowLeft") { ball.x -= 200 * event.dt }
        if held("ArrowRight") { ball.x += 200 * event.dt }
    }

    on keydown {
        if event.key == "Enter" { play(hit) }
    }

    canvas {
        width: 320
        height: 200

        draw {
            rect(0, 180, 320, 20, "#2e2a23")
            circle(ball.x, ball.y, 8, "#eb5221")
        }
    }
}
```

| Shape | What it draws |
|---|---|
| `rect(x, y, width, height, colour)` | a filled rectangle |
| `circle(x, y, radius, colour)` | a filled circle |
| `line(x, y, to_x, to_y, colour)` | a line; a sixth value sets its thickness |
| `text(words, x, y, colour)` | text; a fifth value sets its size |
| `image(picture, x, y)` | an imported image; add a width and a height to resize it |

The canvas is cleared before each redraw and its background comes from CSS. A `draw` block cannot change variables.

---

## Examples

`examples/search` holds 100,000 rows in Rust and searches all of them on every keystroke.

```sh
rustscript dev examples/search          # in the browser
rustscript run examples/search          # in a native window
```

On the development laptop a keystroke takes about 12 ms in Chrome, including the redraw.

`examples/pong` is a small game. Its rules are in Rust, and its input, drawing and sound are in `.rsx`. `rustscript new <name> --pong` creates a new project from it.

```sh
rustscript dev examples/pong            # in the browser
rustscript run server examples/pong     # the same game, played on the server
```

`examples/api` puts a page and an axum API route in one program.

```sh
cd examples/api && cargo run
```

---

## Security

- **Content-Security-Policy.** The page allows the bridge script by its hash and no other script. Injected scripts, inline handlers and `javascript:` links are blocked by the browser.
- **Build checks.** `script` is not an element, `onclick`-style attributes are a build error, and `javascript:` addresses in `href`, `src` and `action` are replaced with `#`.
- **Escaping.** Values are inserted as text and attributes, never as HTML.
- **Server mode.** Each connection is read on its own thread with a 10-second limit. Cross-site requests are rejected. A panic closes one session. Visitors and memory are capped, frame times are clamped on the server, and log output is sanitised.
- **Cookies.** `HttpOnly` and `SameSite=Lax`, plus `Secure` when the reverse proxy sends `X-Forwarded-Proto: https`.
- **Dev server.** Accepts local requests only, rejects other host names, and does not serve hidden files, `target` or files outside the project.
- **Releases.** Each release includes a `SHA256SUMS` file, which the installer verifies.

Server mode has no per-visitor rate limit. Use the reverse proxy for that.

---

## Inside the repository

| Crate | Role |
|---|---|
| `crates/core` | The language: lexer, parser, checker, interpreter, page engine. No dependencies. |
| `crates/macros` | `#[rustscript::app]`: reads the Rust module and checks the page against it. |
| `crates/rustscript` | What an app depends on. Includes the WebAssembly backend. |
| `crates/native` | The native runtime on Blitz. |
| `crates/runtime` | The prebuilt WebAssembly runtime for page-only apps. |
| `crates/cli` | The `rustscript` command. |
| `website` | The project's own site, written in `.rsx` with a Rust module behind it. Its text is `website/tour.md`. |
| `rustscript-vscode` | The VS Code extension. |
| `examples` | `search`, `pong` and `api`. |

```sh
make test
```

---

## Future ideas

These are under consideration.

- Publishing the library on crates.io.
- Live reload and per-visitor rate limits in server mode.
- Timers, sound and drawing in the native window.
- Running slow Rust functions off the page's thread.
- Keys for list rows, so a reordered list keeps its rows.
- Serving images and sounds as separate files.

---

## Version history

### 0.2.2, December 17, 2026

- Components with parameters.
- Keyboard and pointer input: `on` at the top of a page, `held`, `event.x`, `event.y` and `event.dt`.
- Canvas drawing with `draw`: rectangles, circles, lines, text and images.
- Sound imports with `play`. `as` renames an import.
- `random`, `sin`, `cos`, `sqrt`, `pi`, and `list[i].field = x`.
- `rustscript new <name> --pong` creates a small game, kept in `examples/pong`.
- Security: a Content-Security-Policy that allows only the bridge, no `onclick`-style attributes, and neutralised `javascript:` links.
- Security: server mode isolates slow connections and panics, rejects cross-site requests, limits visitors (`s500`) and defaults the memory cap to 1 GiB.
- Security: `Secure` cookies behind HTTPS, sanitised log output, and a dev server that only accepts local requests and does not serve hidden files.
- Security: release checksums, verified by the installer.

### 0.2.0, December 15, 2026

- Rebuilt as a Cargo workspace. The JavaScript generator is gone.
- `.rsx` pairs with a Rust module through `#[rustscript::app]`, checked at compile time.
- Three ways to run: WebAssembly in the browser, a native window with no JavaScript engine, and on a server with `run server` or inside axum.
- Several pages per app, with values in the address and the query string.
- `on second` and `on frame`, Rust functions that return `Result`, and cookies on a server.
- Pages update only what changed, so inputs keep their focus.
- Errors carry the file, line and column.
- `.css` imports, records, `break`, `continue`, `none`, `*=`, `/=`, negative indexes.
- `rustscript new`, `dev`, `build`, `run`, `run server`, `check` and `shot`.

### 0.1.1, March 1, 2026

- Local preview output, compiler cleanup, version history on the website.

### 0.1.0, February 28, 2026, the original HackUSU edition

- Initial release: compiler to HTML, CSS and JavaScript, terminal interpreter, dev server, VS Code extension.

---

Parts of this project were built with the help of Claude by Anthropic.
