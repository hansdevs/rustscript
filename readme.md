# RustScript

Write the page in `.rsx`. Write the logic in Rust. Ship one WebAssembly file to the browser, or open the same app in a native window that has no JavaScript engine in it at all.

```
app.rsx  ─┐                      ┌─▶  browser:  app.wasm + a fixed 4 KB bridge in the page
app.css  ─┼─▶  rustscript build ─┤
lib.rs   ─┘                      └─▶  native:   one window, real CSS, no JavaScript
```

You never write JavaScript or HTML, and none is generated from your code.

> **Status:** this is the 0.2 line on the `next` branch. It is not tagged or published yet, so install it from source.

---

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/hansdevs/rustscript/main/install.sh | sh
```

Windows: download `rustscript-windows-x86_64.exe` from the [releases page](https://github.com/hansdevs/rustscript/releases).

A project with Rust behind it also needs Rust 1.88 or newer and `rustup target add wasm32-unknown-unknown`. A page-only project needs neither.

Until 0.2.0 is released, the installer fetches the older 0.1.1. To build this version from source:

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
| `rustscript new <name> [--page]` | Start a project. `--page` makes one with no Rust. |
| `rustscript dev [path] [-p port]` | Serve with live reload. `--open` opens a browser. |
| `rustscript build [path] [-o dir]` | Build the web version into `dist/`. |
| `rustscript run [path]` | Open the app in a native window. |
| `rustscript run server [path] [r4] [c4]` | Run the app on a server and log every call. `r4` caps memory at 4 GiB, `c4` caps cores at 4. |
| `rustscript check [path]` | Check the page without building. |
| `rustscript shot <page> <png>` | Render a `.rsx` page to an image. `--size 800x600` sets the size. |

A path is a `.rsx` file or a project folder, and defaults to the current folder.

### Live reload

| You edit | What happens |
|---|---|
| a `.rsx` or `.css` file | the page updates in place; Rust state and page variables are kept |
| a `.rs` file or `Cargo.toml` | the Rust side is rebuilt and the app restarts |
| the page so it no longer fits | the error appears over the page and clears when you fix it |

---

## The two runtimes

### Browser

`rustscript build` writes three files for a Rust-backed app:

| File | Size in the `examples/search` demo |
|---|---|
| `index.html` | 4.4 KB, almost all of it the bridge |
| `app.wasm` | 289 KB (106 KB with Brotli) |
| `app.wasm.map` | 3 KB, your `.rsx` and `.css` files for the browser's developer tools |

The bridge inside `index.html` is the one piece of JavaScript in the system, and it is the same for every app. Browsers give WebAssembly no way to touch the page directly, so the bridge forwards calls such as "create an element" and "set this text". It contains no application logic.

In the developer tools' Sources panel the app shows up as `app.rsx`, `app.css` and `app.wasm`. The listing is for reading: breakpoints do not stop inside `.rsx` yet.

### Native window

`rustscript run` draws the same page with [Blitz](https://github.com/DioxusLabs/blitz): real HTML layout and real CSS, driven directly from Rust. There is no JavaScript engine in the process.

Blitz is still a beta. On the native runtime today:

- `click`, `input`, `keydown`, `keyup`, `focus` and `blur` are delivered.
- `on change` fires as you type, the same as `on input`.
- `event.checked` is always `false`.
- Input placeholders are not drawn.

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
| Assignment | `=`, `+=`, `-=`, `*=`, `/=`, also `list[i] = x` and `record.field = x` |
| Functions | `print len str int float type range push pop slice keys abs min max round floor now copy` |
| Text methods | `.upper() .lower() .trim() .contains(s) .starts_with(s) .ends_with(s) .replace(a, b) .split(s) .length` |
| List methods | `.join(s) .contains(x) .length` |

`push(list, x)` returns a new list and leaves the original alone. Negative indexes count from the end. `copy(text)` puts text on the clipboard.

Imports:

```python
import "components/header.rsx"      # more code
import "app.css"                    # a stylesheet
import "images/logo.png"            # an image, available as the variable `logo`
```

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
- **Events** are `on click`, `on input`, `on change`, `on submit`, `on keydown`, `on keyup` and other DOM events. Inside a handler, `event.value`, `event.key` and `event.checked` describe what happened.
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

---

## Example

`examples/search` holds 100,000 rows in Rust and searches all of them on every keystroke.

```sh
rustscript dev examples/search          # in the browser
rustscript run examples/search          # in a native window
```

On the development laptop a keystroke takes about 12 ms in Chrome, including the redraw.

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
| `website` | The project's own site, written in `.rsx` with a Rust module behind it. |

```sh
make test
```

---

## Not there yet

- Lists are matched from both ends, without keys, so a reordered list is redrawn row by row.
- Components that take parameters.
- A finished server side. `rustscript run server` runs the Rust on your machine and logs every call, and `rustscript::axum::router` puts the app inside an axum server next to your own routes. It has no live reload, one page per app, no logins, and it cannot change a page until its visitor does something.
- Background Rust. Rust shares the one thread that draws the page, so a slow function freezes the page until it returns.
- The crates are not on crates.io, and the release workflow has not been run for 0.2.
- The VS Code extension highlights syntax only.

---

## Version history

### 0.2.0, in development

- Rebuilt as a Cargo workspace. The JavaScript generator is gone.
- `.rsx` pairs with a Rust module through `#[rustscript::app]`, checked at compile time.
- Two runtimes: WebAssembly in the browser and a native window with no JavaScript engine.
- Pages update only what changed, so inputs keep their focus.
- Errors carry the file, line and column.
- `.css` imports, records, `break`, `continue`, `none`, `*=`, `/=`, negative indexes.
- `rustscript new`, `dev`, `build`, `run`, `check` and `shot`.

### 0.1.1, March 1, 2026

- Local preview output, compiler cleanup, version history on the website.

### 0.1.0, February 28, 2026, the original HackUSU edition

- Initial release: compiler to HTML, CSS and JavaScript, terminal interpreter, dev server, VS Code extension.

---

Parts of this project were built with the help of Claude by Anthropic.
