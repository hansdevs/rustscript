#[rustscript::app("app.rsx")]
pub mod pong {
    const WIDTH: f64 = 640.0;
    const HEIGHT: f64 = 360.0;
    const EDGE: f64 = 18.0;
    const PADDLE_WIDTH: f64 = 10.0;
    const PADDLE_HEIGHT: f64 = 72.0;
    const BALL: f64 = 10.0;

    const PLAYER_SPEED: f64 = 380.0;
    const COMPUTER_SPEED: f64 = 250.0;
    const SERVE_SPEED: f64 = 300.0;
    const TOP_SPEED: f64 = 720.0;
    const QUICKEN: f64 = 1.05;
    const STEEPEST: f64 = 0.75;
    const REST: f64 = 0.6;
    const LEANS: [f64; 4] = [0.3, -0.45, 0.15, -0.25];

    pub struct Block {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    pub struct State {
        pub court: Block,
        pub player: Block,
        pub computer: Block,
        pub ball: Block,
        pub won: i64,
        pub lost: i64,
        speed: (f64, f64),
        rest: f64,
        serves: usize,
    }

    impl Block {
        fn right(&self) -> f64 {
            self.x + self.width
        }

        fn bottom(&self) -> f64 {
            self.y + self.height
        }

        fn middle(&self) -> f64 {
            self.y + self.height / 2.0
        }
    }

    fn paddle(x: f64) -> Block {
        Block {
            x,
            y: (HEIGHT - PADDLE_HEIGHT) / 2.0,
            width: PADDLE_WIDTH,
            height: PADDLE_HEIGHT,
        }
    }

    pub fn start() -> State {
        let mut state = State {
            court: Block {
                x: 0.0,
                y: 0.0,
                width: WIDTH,
                height: HEIGHT,
            },
            player: paddle(EDGE),
            computer: paddle(WIDTH - EDGE - PADDLE_WIDTH),
            ball: Block {
                x: 0.0,
                y: 0.0,
                width: BALL,
                height: BALL,
            },
            won: 0,
            lost: 0,
            speed: (0.0, 0.0),
            rest: 0.0,
            serves: 0,
        };

        serve(&mut state, 1.0);

        state
    }

    pub fn aim(state: &mut State, y: f64) {
        state.player.y = (y - PADDLE_HEIGHT / 2.0).clamp(0.0, HEIGHT - PADDLE_HEIGHT);
    }

    pub fn step(state: &mut State, seconds: f64, up: bool, down: bool) -> bool {
        move_paddles(state, seconds, up, down);

        if state.rest > 0.0 {
            state.rest -= seconds;
            return false;
        }

        let before = state.ball.x;

        state.ball.x += state.speed.0 * seconds;
        state.ball.y += state.speed.1 * seconds;

        let off_a_wall = meet_walls(state);
        let off_a_paddle = meet_paddles(state, before);

        keep_score(state);

        off_a_wall || off_a_paddle
    }

    fn serve(state: &mut State, direction: f64) {
        let lean = LEANS[state.serves % LEANS.len()];

        state.ball.x = (WIDTH - BALL) / 2.0;
        state.ball.y = (HEIGHT - BALL) / 2.0;
        state.speed = (SERVE_SPEED * direction, SERVE_SPEED * lean);
        state.rest = REST;
        state.serves += 1;
    }

    fn slide(paddle: &mut Block, distance: f64) {
        paddle.y = (paddle.y + distance).clamp(0.0, HEIGHT - PADDLE_HEIGHT);
    }

    fn move_paddles(state: &mut State, seconds: f64, up: bool, down: bool) {
        let push = f64::from(u8::from(down)) - f64::from(u8::from(up));
        let reach = COMPUTER_SPEED * seconds;
        let gap = state.ball.middle() - state.computer.middle();

        slide(&mut state.player, push * PLAYER_SPEED * seconds);
        slide(&mut state.computer, gap.clamp(-reach, reach));
    }

    fn meet_walls(state: &mut State) -> bool {
        let floor = HEIGHT - BALL;
        let falling = state.speed.1 > 0.0;
        let through = (state.ball.y < 0.0 && !falling) || (state.ball.y > floor && falling);

        if through {
            state.ball.y = state.ball.y.clamp(0.0, floor);
            state.speed.1 = -state.speed.1;
        }

        through
    }

    fn meet_paddles(state: &mut State, before: f64) -> bool {
        let ball = &state.ball;
        let heading_left = state.speed.0 < 0.0;

        let (paddle, face, direction) = match heading_left {
            true => (&state.player, state.player.right(), 1.0),
            false => (&state.computer, state.computer.x - BALL, -1.0),
        };

        let crossed = match heading_left {
            true => before >= face && ball.x <= face,
            false => before <= face && ball.x >= face,
        };

        let level = ball.bottom() >= paddle.y && ball.y <= paddle.bottom();

        if !crossed || !level {
            return false;
        }

        let lean = ((ball.middle() - paddle.middle()) / (PADDLE_HEIGHT / 2.0)).clamp(-1.0, 1.0) * STEEPEST;
        let pace = (state.speed.0.hypot(state.speed.1) * QUICKEN).min(TOP_SPEED);

        state.ball.x = face;
        state.speed = (direction * pace * (1.0 - lean * lean).sqrt(), pace * lean);

        true
    }

    fn keep_score(state: &mut State) {
        if state.ball.right() < 0.0 {
            state.lost += 1;
            serve(state, 1.0);
        }

        if state.ball.x > WIDTH {
            state.won += 1;
            serve(state, -1.0);
        }
    }
}
