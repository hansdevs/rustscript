import "app.css"

let count = 0
let history = []

page {
    title: "Counter"

    main {
        h1 "{count}"

        div {
            class: "actions"
            button "Add 1" {
                on click {
                    count += 1
                    history = push(history, count)
                }
            }
            button "Reset" {
                class: "quiet"
                on click {
                    count = 0
                    history = []
                }
            }
        }

        if len(history) > 0 {
            p "So far: {history.join(", ")}" { class: "muted" }
        }
    }
}
