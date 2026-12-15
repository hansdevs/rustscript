#[rustscript::app("app.rsx")]
pub mod places {
    const TOTAL: usize = 100_000;
    const SHOWN: usize = 50;

    const OPENINGS: &[&str] = &[
        "Al", "Bar", "Cas", "Dor", "El", "Fen", "Gal", "Hal", "Is", "Jor", "Kel", "Lor", "Mon", "Nor", "Os",
        "Per", "Quin", "Ros", "San", "Tor", "Ul", "Val", "Wes", "Yar", "Zan",
    ];

    const MIDDLES: &[&str] = &[
        "a", "an", "ar", "e", "el", "en", "i", "il", "in", "o", "on", "or", "u", "ur", "ya", "ve", "da", "mi",
    ];

    const ENDINGS: &[&str] = &[
        "burg", "by", "dale", "field", "ford", "gate", "ham", "haven", "holm", "mere", "mont", "port",
        "stad", "ton", "vale", "ville", "wick", "worth",
    ];

    const REGIONS: &[&str] = &[
        "Argentina",
        "Australia",
        "Austria",
        "Belgium",
        "Brazil",
        "Canada",
        "Chile",
        "Denmark",
        "Egypt",
        "Finland",
        "France",
        "Germany",
        "Greece",
        "Iceland",
        "India",
        "Ireland",
        "Italy",
        "Japan",
        "Kenya",
        "Mexico",
        "Morocco",
        "Netherlands",
        "New Zealand",
        "Norway",
        "Peru",
        "Poland",
        "Portugal",
        "Spain",
        "Sweden",
        "Switzerland",
        "Turkey",
        "Uruguay",
    ];

    #[derive(Clone)]
    pub struct Place {
        pub name: String,
        pub region: String,
        pub population: i64,
    }

    pub struct State {
        pub query: String,
        pub results: Vec<Place>,
        pub matches: i64,
        pub total: i64,
        places: Vec<Place>,
        keys: Vec<String>,
    }

    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn pick(&mut self, options: &[&'static str]) -> &'static str {
            options[(self.next() % options.len() as u64) as usize]
        }

        fn population(&mut self) -> i64 {
            let magnitude = 3 + self.next() % 4;
            let scale = 10_i64.pow(magnitude as u32);

            scale + (self.next() % (scale as u64 * 9)) as i64
        }
    }

    fn place(random: &mut Random) -> Place {
        let name = format!(
            "{}{}{}",
            random.pick(OPENINGS),
            random.pick(MIDDLES),
            random.pick(ENDINGS)
        );

        Place {
            name,
            region: random.pick(REGIONS).to_string(),
            population: random.population(),
        }
    }

    pub fn start() -> State {
        let mut random = Random(0x2545_F491_4F6C_DD1D);
        let mut places: Vec<Place> = (0..TOTAL).map(|_| place(&mut random)).collect();

        places.sort_by_key(|place| std::cmp::Reverse(place.population));

        let keys = places
            .iter()
            .map(|place| format!("{} {}", place.name, place.region).to_lowercase())
            .collect();

        let mut state = State {
            query: String::new(),
            results: Vec::new(),
            matches: 0,
            total: TOTAL as i64,
            places,
            keys,
        };

        search(&mut state, String::new());

        state
    }

    pub fn search(state: &mut State, query: String) {
        let needle = query.trim().to_lowercase();

        let mut matching = state
            .places
            .iter()
            .zip(&state.keys)
            .filter(|(_, key)| key.contains(&needle))
            .map(|(place, _)| place);

        state.results = matching.by_ref().take(SHOWN).cloned().collect();
        state.matches = (state.results.len() + matching.count()) as i64;
        state.query = query;
    }

    pub fn grouped(number: i64) -> String {
        let digits = number.unsigned_abs().to_string();
        let mut grouped = String::new();

        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(digit);
        }

        match number < 0 {
            true => format!("-{grouped}"),
            false => grouped,
        }
    }
}
