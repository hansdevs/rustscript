use rust { state, step, aim }

import "app.css"
import "hit.wav"

fn block(shape, colour) {
    rect(shape.x, shape.y, shape.width, shape.height, colour)
}

page {
    title: "Pong"

    on frame {
        let up = held("w") or held("ArrowUp")
        let down = held("s") or held("ArrowDown")

        if step(event.dt, up, down) { play(hit) }
    }

    main {
        h1 "{state.won} : {state.lost}"

        canvas {
            width: state.court.width
            height: state.court.height

            on pointermove { aim(event.y) }

            draw {
                for dash in range(18) {
                    rect(state.court.width / 2 - 2, dash * 20 + 5, 4, 10, "#2e2a23")
                }

                block(state.player, "#ece7dc")
                block(state.computer, "#ece7dc")
                block(state.ball, "#eb5221")
            }
        }

        p "Move with W and S, the arrow keys or the mouse." { class: "muted" }
    }
}
