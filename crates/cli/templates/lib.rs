#[rustscript::app("app.rsx")]
pub mod counter {
    pub struct State {
        pub count: i64,
        pub history: Vec<i64>,
    }

    pub fn start() -> State {
        State {
            count: 0,
            history: Vec::new(),
        }
    }

    pub fn add(state: &mut State, amount: i64) {
        state.count += amount;
        state.history.push(state.count);
    }

    pub fn reset(state: &mut State) {
        state.count = 0;
        state.history.clear();
    }

    pub fn is_prime(number: i64) -> bool {
        (2..number)
            .take_while(|d| d * d <= number)
            .all(|d| number % d != 0)
            && number > 1
    }
}
