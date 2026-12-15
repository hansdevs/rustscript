use rust { state, add, add_slowly }

import "app.css"

page {
    title: "Page and API"

    main {
        style { pad: "48px 20px" col gap: "12px" }

        h1 "{state.mine}"
        p "Everyone together: {state.everyone}"

        button "Add 1" { on click { add(1) } }
        button "Add 1 after a second" { on click { add_slowly(1) } }

        p {
            text "The same total as JSON, from a route written in axum: "
            a "/api/total" { href: "/api/total" }
        }
    }
}
