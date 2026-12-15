use std::sync::atomic::AtomicI64;

pub static TOTAL: AtomicI64 = AtomicI64::new(0);

#[rustscript::app("app.rsx")]
pub mod counter {
    use std::sync::atomic::Ordering;
    use std::thread::sleep;
    use std::time::Duration;

    use super::TOTAL;

    pub struct State {
        pub mine: i64,
        pub everyone: i64,
    }

    pub fn start() -> State {
        State {
            mine: 0,
            everyone: TOTAL.load(Ordering::Relaxed),
        }
    }

    pub fn add(state: &mut State, amount: i64) {
        state.mine += amount;
        state.everyone = TOTAL.fetch_add(amount, Ordering::Relaxed) + amount;
    }

    pub fn add_slowly(state: &mut State, amount: i64) {
        sleep(Duration::from_secs(1));
        add(state, amount);
    }
}
