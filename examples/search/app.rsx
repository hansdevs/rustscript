use rust { state, search, grouped }

import "app.css"

let elapsed = 0.0

fn timing(milliseconds) {
    if milliseconds < 1 { return "under 1 ms" }
    return "{round(milliseconds)} ms"
}

page {
    main {
        header {
            h1 "Places"
            p "{grouped(state.total)} rows live in Rust. Every keystroke searches all of them." {
                class: "muted"
            }
        }

        input {
            class: "search"
            placeholder: "Search by name or region"
            value: "{state.query}"
            autofocus: true

            on input {
                let started = now()
                search(event.value)
                elapsed = now() - started
            }
        }

        p "{grouped(state.matches)} matches in {timing(elapsed)}" { class: "status" }

        div {
            class: "table"

            div {
                class: "row head"
                span "Name"
                span "Region"
                span "Population" { class: "number" }
            }

            for place in state.results {
                div {
                    class: "row"
                    span "{place.name}"
                    span "{place.region}" { class: "muted" }
                    span "{grouped(place.population)}" { class: "number" }
                }
            }

            if state.matches == 0 {
                p "Nothing matches \"{state.query}\"." { class: "empty" }
            }
        }

        if state.matches > len(state.results) {
            p "Showing the {len(state.results)} largest." { class: "muted note" }
        }
    }
}
