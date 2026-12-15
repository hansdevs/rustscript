# RustScript

Language support for [RustScript](https://hansdevs.github.io/rustscript/) `.rsx` files.

RustScript is a small language for writing web pages with Rust behind them. You write the page in `.rsx` and the real work in Rust, and the two are built into one app. You write no JavaScript and no HTML.

## Features

- **Syntax highlighting** for `.rsx` files
- **Its own colours** for `.rsx` files only: rust-orange keywords, white elements, amber numbers. Other languages keep your theme.
- **File icon** in the explorer and tabs
- **Bracket matching** and auto-closing
- **Comment toggling** (`Ctrl+/` or `Cmd+/`)

## What a page looks like

The page says what it takes from Rust and uses it.

```
use rust { state, add }

page {
    title: "Counter"

    h1 "{state.count}"
    button "Add 1" { on click { add(1) } }
}
```

The Rust is plain Rust. One module is marked with the name of the page.

```rust
#[rustscript::app("app.rsx")]
pub mod counter {
    pub struct State {
        pub count: i64,
    }

    pub fn start() -> State {
        State { count: 0 }
    }

    pub fn add(state: &mut State, amount: i64) {
        state.count += amount;
    }
}
```

The build checks the page against the Rust, so a renamed function stops the build instead of breaking the page.

## What RustScript 0.2 does

- Runs in the browser as WebAssembly
- Opens the same app in a native window, with no browser
- Runs the app on a server, or inside [axum](https://docs.rs/axum/latest/axum/) next to your own routes
- Several pages per app, with values in the address and the query string
- Timers, login cookies on a server, and Rust functions that can refuse with a message the page shows

The [website](https://hansdevs.github.io/rustscript/) walks through every feature.

## Install RustScript

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/hansdevs/rustscript/main/install.sh | sh
```

On Windows, download `rustscript-windows-x86_64.exe` from the [releases page](https://github.com/hansdevs/rustscript/releases).

A project with Rust behind it also needs Rust 1.88 or newer and one extra target:

```sh
rustup target add wasm32-unknown-unknown
```

## Commands

| Command | What it does |
|---------|--------------|
| `rustscript new <name>` | Start a project |
| `rustscript dev` | Serve it and reload as you save |
| `rustscript build` | Write the finished web version into `dist` |
| `rustscript run` | Open it in a native window |
| `rustscript run server` | Run the app on a server and log every call |
| `rustscript check` | Look for mistakes without building |
| `rustscript shot <page> <png>` | Draw a page into an image |

## Links

- [Website](https://hansdevs.github.io/rustscript/)
- [GitHub](https://github.com/hansdevs/rustscript)
- [Releases](https://github.com/hansdevs/rustscript/releases)
