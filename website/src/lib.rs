#[rustscript::app("app.rsx")]
pub mod site {
    use rustscript_core::{builtins, style, token};

    const TOUR: &str = include_str!("../tour.md");
    const STARTER_PAGE: &str = include_str!("../../crates/cli/templates/app.rsx");
    const STARTER_RUST: &str = include_str!("../../crates/cli/templates/lib.rs");
    const BUILD_ERROR: &str = include_str!("../build-error.txt");

    const SHARED: &[&str] = &["state", "State", "add", "reset", "is_prime", "count", "history"];

    const PAGE_DECLARATIONS: &[&str] = &["let", "fn", "import", "use", "rust"];

    const PAGE_FLOW: &[&str] = &[
        "return", "break", "continue", "if", "else", "while", "for", "in", "and", "or", "not",
    ];

    const PAGE_WORDS: &[&str] = &["page", "style", "on"];
    const RENAME: &str = "as";
    const COMPONENT: &str = "component";
    const BOOLEANS: &[&str] = &["true", "false", "none"];
    const RUST_KEYWORDS: &[&str] = &["pub", "mod", "struct", "fn", "let", "mut", "use"];

    const OPERATORS: &[&str] = &[
        "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "->", "&&", "||", "=", "<", ">", "+", "-", "*", "/",
        "%", "&", "|", "!",
    ];

    pub struct State {
        pub count: i64,
        pub history: Vec<i64>,
    }

    pub struct Token {
        pub text: String,
        pub kind: String,
    }

    pub struct Line {
        pub tokens: Vec<Token>,
    }

    pub struct Span {
        pub text: String,
        pub code: bool,
        pub link: String,
    }

    pub struct Item {
        pub spans: Vec<Span>,
    }

    pub struct Block {
        pub kind: String,
        pub language: String,
        pub label: String,
        pub source: String,
        pub spans: Vec<Span>,
        pub lines: Vec<Line>,
        pub items: Vec<Item>,
    }

    pub struct Feature {
        pub title: String,
        pub slug: String,
        pub blocks: Vec<Block>,
    }

    struct Link<'a> {
        before: &'a str,
        label: &'a str,
        address: &'a str,
        after: &'a str,
    }

    struct Dialect {
        declarations: &'static [&'static str],
        flow: &'static [&'static str],
        is_page: bool,
        is_coloured: bool,
        marks_comments: bool,
    }

    const PAGE: Dialect = Dialect {
        declarations: PAGE_DECLARATIONS,
        flow: PAGE_FLOW,
        is_page: true,
        is_coloured: true,
        marks_comments: true,
    };

    const RUST: Dialect = Dialect {
        declarations: &[],
        flow: RUST_KEYWORDS,
        is_page: false,
        is_coloured: true,
        marks_comments: false,
    };

    const SHELL: Dialect = Dialect {
        declarations: &[],
        flow: &[],
        is_page: false,
        is_coloured: false,
        marks_comments: true,
    };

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

    pub fn tour() -> Vec<Feature> {
        let mut features: Vec<Feature> = Vec::new();
        let mut lines = TOUR.lines();

        while let Some(line) = lines.next() {
            if let Some(title) = line.strip_prefix("## ") {
                features.push(feature(title));
                continue;
            }

            let Some(feature) = features.last_mut() else {
                continue;
            };

            if let Some(language) = line.strip_prefix("```") {
                let source: Vec<&str> = lines
                    .by_ref()
                    .take_while(|line| !line.starts_with("```"))
                    .collect();
                feature.blocks.push(code(language, &source, false));
            } else if let Some(release) = line.strip_prefix("### ") {
                feature.blocks.push(release_heading(release));
            } else if let Some(item) = line.strip_prefix("- ") {
                list_item(&mut feature.blocks, item);
            } else if let Some(step) = step(line) {
                feature.blocks.push(step);
            } else if let Some(block) = directive(line) {
                feature.blocks.push(block);
            } else if !line.trim().is_empty() {
                feature.blocks.push(text(line));
            }
        }

        features
    }

    fn feature(title: &str) -> Feature {
        Feature {
            title: title.to_string(),
            slug: title.to_lowercase().replace(' ', "-"),
            blocks: Vec::new(),
        }
    }

    fn block(kind: &str) -> Block {
        Block {
            kind: kind.to_string(),
            language: String::new(),
            label: String::new(),
            source: String::new(),
            spans: Vec::new(),
            lines: Vec::new(),
            items: Vec::new(),
        }
    }

    fn span(text: &str, code: bool, link: &str) -> Span {
        Span {
            text: text.to_string(),
            code,
            link: link.to_string(),
        }
    }

    fn spans(text: &str) -> Vec<Span> {
        text.split('`')
            .enumerate()
            .filter(|(_, piece)| !piece.is_empty())
            .flat_map(|(index, piece)| match index % 2 {
                1 => vec![span(piece, true, "")],
                _ => prose(piece),
            })
            .collect()
    }

    fn prose(text: &str) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut rest = text;

        while let Some(link) = next_link(rest) {
            if !link.before.is_empty() {
                spans.push(span(link.before, false, ""));
            }

            spans.push(span(link.label, false, link.address));
            rest = link.after;
        }

        if !rest.is_empty() {
            spans.push(span(rest, false, ""));
        }

        spans
    }

    fn next_link(text: &str) -> Option<Link<'_>> {
        let (before, rest) = text.split_once('[')?;
        let (label, rest) = rest.split_once("](")?;
        let (address, after) = rest.split_once(')')?;

        Some(Link {
            before,
            label,
            address,
            after,
        })
    }

    fn text(line: &str) -> Block {
        Block {
            spans: spans(line),
            ..block("text")
        }
    }

    fn release_heading(line: &str) -> Block {
        let (version, date) = line.split_once(" | ").unwrap_or((line, ""));

        Block {
            spans: vec![span(version, true, ""), span(date, false, "")],
            ..block("release")
        }
    }

    fn step(line: &str) -> Option<Block> {
        let (number, title) = line.split_once(". ")?;
        let is_number = !number.is_empty() && number.chars().all(|character| character.is_ascii_digit());

        is_number.then(|| Block {
            label: number.to_string(),
            spans: spans(title),
            ..block("step")
        })
    }

    fn list_item(blocks: &mut Vec<Block>, item: &str) {
        let continues = blocks
            .last()
            .is_some_and(|last| last.kind == "list" || last.kind == "release");

        if !continues {
            blocks.push(block("list"));
        }

        if let Some(list) = blocks.last_mut() {
            list.items.push(Item { spans: spans(item) });
        }
    }

    fn directive(line: &str) -> Option<Block> {
        let source = |text: &'static str| text.trim_end().lines().collect::<Vec<&str>>();

        match line.trim() {
            "[starter page]" => Some(code("rsx", &source(STARTER_PAGE), true)),
            "[starter rust]" => Some(code("rust", &source(STARTER_RUST), true)),
            "[build error]" => Some(code("text", &source(BUILD_ERROR), false)),
            "[live]" => Some(block("live")),
            _ => None,
        }
    }

    fn code(language: &str, source: &[&str], shared: bool) -> Block {
        Block {
            language: language.to_string(),
            source: source.join("\n"),
            lines: source
                .iter()
                .map(|line| highlight(language, line, shared))
                .collect(),
            ..block("code")
        }
    }

    fn highlight(language: &str, line: &str, shared: bool) -> Line {
        let mut tokens = Vec::new();

        let dialect = match language {
            "rsx" => Some(&PAGE),
            "rust" => Some(&RUST),
            "sh" => Some(&SHELL),
            _ => None,
        };

        let Some(dialect) = dialect else {
            push(&mut tokens, line, "plain");
            return Line { tokens };
        };

        let (code, comment) = line.split_at(comment_start(dialect, line));

        if dialect.is_coloured {
            Scanner {
                dialect,
                shared,
                tokens: &mut tokens,
                names_function: false,
            }
            .scan(code);
        } else {
            push(&mut tokens, code, "plain");
        }

        push(&mut tokens, comment, "comment");

        Line { tokens }
    }

    fn comment_start(dialect: &Dialect, line: &str) -> usize {
        let mut in_text = false;

        for (index, character) in line.char_indices() {
            match character {
                '"' => in_text = !in_text,
                '#' if dialect.marks_comments && !in_text => return index,
                _ => {}
            }
        }

        line.len()
    }

    fn push(tokens: &mut Vec<Token>, piece: &str, kind: &str) {
        if piece.is_empty() {
            return;
        }

        match tokens.last_mut() {
            Some(last) if last.kind == kind => last.text.push_str(piece),
            _ => tokens.push(Token {
                text: piece.to_string(),
                kind: kind.to_string(),
            }),
        }
    }

    fn is_word(character: char) -> bool {
        character.is_alphanumeric() || character == '_'
    }

    fn prefix(text: &str, keep: impl Fn(char) -> bool) -> usize {
        text.find(|character| !keep(character)).unwrap_or(text.len())
    }

    fn is_property(word: &str) -> bool {
        let expanded = style::expand(word, Some(""));

        expanded.len() != 1 || expanded[0].0 != word
    }

    fn dashed_name(text: &str) -> usize {
        let mut length = prefix(text, is_word);

        while let Some(rest) = text[length..].strip_prefix('-') {
            let part = prefix(rest, is_word);

            if part == 0 {
                break;
            }

            length += 1 + part;
        }

        length
    }

    struct Scanner<'a> {
        dialect: &'a Dialect,
        shared: bool,
        tokens: &'a mut Vec<Token>,
        names_function: bool,
    }

    impl Scanner<'_> {
        fn scan(&mut self, source: &str) {
            let mut rest = source;

            while let Some(first) = rest.chars().next() {
                let length = if first == '"' {
                    self.string(rest)
                } else if first.is_ascii_digit() {
                    self.number(rest)
                } else if is_word(first) {
                    self.word(rest)
                } else if first.is_whitespace() {
                    self.emit(rest, prefix(rest, char::is_whitespace), "plain")
                } else {
                    self.symbol(rest, first)
                };

                rest = &rest[length..];
            }
        }

        fn emit(&mut self, text: &str, length: usize, kind: &str) -> usize {
            push(self.tokens, &text[..length], kind);
            length
        }

        fn number(&mut self, text: &str) -> usize {
            let whole = prefix(text, |character| character.is_ascii_digit());
            let fraction = text[whole..]
                .strip_prefix('.')
                .map(|rest| prefix(rest, |character| character.is_ascii_digit()))
                .filter(|digits| *digits > 0)
                .map_or(0, |digits| digits + 1);

            self.emit(text, whole + fraction, "number")
        }

        fn symbol(&mut self, text: &str, first: char) -> usize {
            if let Some(operator) = OPERATORS.iter().find(|operator| text.starts_with(**operator)) {
                return self.emit(text, operator.len(), "operator");
            }

            let kind = match first {
                '{' | '}' | '(' | ')' | '[' | ']' => "bracket",
                _ => "separator",
            };

            self.emit(text, first.len_utf8(), kind)
        }

        fn string(&mut self, text: &str) -> usize {
            let mut position = 1;
            let mut literal = 0;

            while let Some(character) = text[position..].chars().next() {
                match character {
                    '"' => {
                        position += 1;
                        push(self.tokens, &text[literal..position], "string");
                        return position;
                    }

                    '\\' => {
                        let escaped = text[position + 1..].chars().next().map_or(0, char::len_utf8);

                        push(self.tokens, &text[literal..position], "string");
                        push(self.tokens, &text[position..position + 1 + escaped], "escape");

                        position += 1 + escaped;
                        literal = position;
                    }

                    '{' => {
                        let inner = embedded(&text[position + 1..]);
                        let closing = position + 1 + inner;

                        push(self.tokens, &text[literal..position], "string");
                        push(self.tokens, "{", "brace");
                        self.scan(&text[position + 1..closing]);

                        position = closing;

                        if text[position..].starts_with('}') {
                            push(self.tokens, "}", "brace");
                            position += 1;
                        }

                        literal = position;
                    }

                    other => position += other.len_utf8(),
                }
            }

            push(self.tokens, &text[literal..], "string");
            text.len()
        }

        fn word(&mut self, text: &str) -> usize {
            let length = prefix(text, is_word);
            let word = &text[..length];
            let dashed = dashed_name(text);
            let names_value = text[dashed..].trim_start().starts_with(':');

            if self.dialect.is_page && names_value {
                let kind = if is_property(&text[..dashed]) {
                    "property"
                } else {
                    "attribute"
                };
                return self.emit(text, dashed, kind);
            }

            let kind = self.classify(word, &text[length..]);
            let marked = match self.shared && SHARED.contains(&word) {
                true => format!("{kind} shared"),
                false => kind.to_string(),
            };

            self.names_function = word == "fn" || self.defines_component(word, &text[length..]);
            self.emit(text, length, &marked)
        }

        fn renames_import(&self, word: &str) -> bool {
            let follows_text = self
                .tokens
                .iter()
                .rev()
                .find(|token| token.kind != "plain")
                .is_some_and(|token| token.kind == "string");

            self.dialect.is_page && word == RENAME && follows_text
        }

        fn defines_component(&self, word: &str, after: &str) -> bool {
            let is_named = after
                .trim_start()
                .starts_with(|first: char| first.is_alphabetic() || first == '_');

            self.dialect.is_page && word == COMPONENT && after.starts_with(' ') && is_named
        }

        fn classify(&self, word: &str, after: &str) -> &'static str {
            let next = after.trim_start().chars().next();
            let touches = after.chars().next();
            let calls = next == Some('(');

            if self.names_function {
                "function"
            } else if self.dialect.declarations.contains(&word)
                || self.renames_import(word)
                || self.defines_component(word, after)
            {
                "declaration"
            } else if self.dialect.flow.contains(&word) {
                "flow"
            } else if !self.dialect.is_page {
                if calls { "call" } else { "variable" }
            } else if BOOLEANS.contains(&word) {
                "boolean"
            } else if PAGE_WORDS.contains(&word) {
                "page"
            } else if style::is_flag(word) && touches != Some('(') {
                "flag"
            } else if token::is_tag(word) && !matches!(next, Some('(' | '=' | '.')) {
                "tag"
            } else if calls && builtins::builtin(word).is_some() {
                "builtin"
            } else if calls {
                "call"
            } else {
                "variable"
            }
        }
    }

    fn embedded(text: &str) -> usize {
        let mut depth = 0;
        let mut in_text = false;

        for (index, character) in text.char_indices() {
            match character {
                '"' => in_text = !in_text,
                '{' if !in_text => depth += 1,
                '}' if !in_text && depth == 0 => return index,
                '}' if !in_text => depth -= 1,
                _ => {}
            }
        }

        text.len()
    }
}
