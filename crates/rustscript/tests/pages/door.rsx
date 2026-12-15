use rust { state, enter }

page {
    h1 "Inside: {state.inside}"

    button "Knock" { on click { enter("") } }
    button "Use the key" { on click { enter("key") } }

    if problem() != "" {
        p "{problem()}"
    }
}
