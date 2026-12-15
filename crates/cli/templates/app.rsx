use rust { state, add, reset, is_prime }

import "app.css"

fn verdict(count) {
    if is_prime(count) { return "{count} is prime" }
    return "{count} is not prime"
}

page {
    title: "Counter"

    main {
        h1 "{state.count}"
        p "{verdict(state.count)}" { class: "muted" }

        div {
            class: "actions"
            button "Add 1" { on click { add(1) } }
            button "Add 10" { on click { add(10) } }
            button "Reset" { class: "quiet" on click { reset() } }
        }

        if len(state.history) > 0 {
            p "So far: {state.history.join(", ")}" { class: "muted" }
        }
    }
}
