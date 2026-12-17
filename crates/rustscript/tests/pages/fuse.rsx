use rust { state, tick, blow }

page {
    on frame { tick(event.dt) }

    h1 "{state.ticks} ticks, longest {state.longest}"

    button "Blow" { on click { blow() } }
}
