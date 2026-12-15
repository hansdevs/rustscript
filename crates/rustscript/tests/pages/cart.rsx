use rust { state, add, clear, count_over, label, cheapest }

fn summary() {
    let best = cheapest(state.items)

    if best == none { return "nothing here" }

    return "{len(state.items)} items, {count_over(100)} pricey, best {label(best.name)}"
}

page {
    p "{summary()}"

    for item in state.items {
        li "{item.name}: {item.price}"
    }

    button "Add tea" { on click { add("tea", 250) } }
    button "Add pen" { on click { add("pen", 40) } }
    button "Clear" { on click { clear() } }
}
