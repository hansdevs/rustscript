mod common;

use common::{printed, problems, runtime_error};

#[test]
fn arithmetic_keeps_whole_numbers_whole() {
    let output = printed(
        r#"
        print(7 / 2)
        print(7.0 / 2)
        print(7 % 3)
        print(2 + 3 * 4)
        print((2 + 3) * 4)
        print(-5 + 2)
        "#,
    );

    assert_eq!(output, ["3", "3.5", "1", "14", "20", "-3"]);
}

#[test]
fn text_joins_repeats_and_interpolates() {
    let output = printed(
        r#"
        let name = "World"
        let items = [1, 2, 3]
        print("Hello, {name}!")
        print("count: {len(items)}")
        print("ab" * 3)
        print("total " + 42)
        print("literal \{braces\}")
        print("{name.upper()} has {name.length} letters")
        "#,
    );

    assert_eq!(
        output,
        [
            "Hello, World!",
            "count: 3",
            "ababab",
            "total 42",
            "literal {braces}",
            "WORLD has 5 letters",
        ]
    );
}

#[test]
fn interpolation_allows_quotes_and_logic_inside_braces() {
    let output = printed(
        r#"
        fn shout(text) {
            return text.upper()
        }

        let ready = true
        let busy = false
        print("{shout("quiet")} and {not busy} and {ready and busy}")
        "#,
    );

    assert_eq!(output, ["QUIET and true and false"]);
}

#[test]
fn push_returns_a_new_list_and_leaves_the_original() {
    let output = printed(
        r#"
        let numbers = [1, 2, 3]
        let longer = push(numbers, 4)
        print(numbers)
        print(longer)
        print(pop(longer))
        print(numbers[-1])
        print(slice(longer, 1, 3))
        print([1, 2] + [3])
        "#,
    );

    assert_eq!(
        output,
        ["[1, 2, 3]", "[1, 2, 3, 4]", "4", "3", "[2, 3]", "[1, 2, 3]"]
    );
}

#[test]
fn nested_loops_visit_every_pair() {
    let output = printed(
        r#"
        let pairs = []
        for a in [1, 2, 3] {
            for b in [10, 20] {
                pairs = push(pairs, a * b)
            }
        }
        print(pairs)
        "#,
    );

    assert_eq!(output, ["[10, 20, 20, 40, 30, 60]"]);
}

#[test]
fn break_and_continue_steer_loops() {
    let output = printed(
        r#"
        let seen = []
        for number in range(10) {
            if number == 2 { continue }
            if number == 5 { break }
            seen = push(seen, number)
        }
        print(seen)

        let count = 0
        while true {
            count += 1
            if count >= 3 { break }
        }
        print(count)
        "#,
    );

    assert_eq!(output, ["[0, 1, 3, 4]", "3"]);
}

#[test]
fn functions_recurse_and_can_be_called_before_they_are_declared() {
    let output = printed(
        r#"
        print(factorial(10))
        print(fibonacci(15))

        fn factorial(n) {
            if n <= 1 { return 1 }
            return n * factorial(n - 1)
        }

        fn fibonacci(n) {
            if n < 2 { return n }
            return fibonacci(n - 1) + fibonacci(n - 2)
        }
        "#,
    );

    assert_eq!(output, ["3628800", "610"]);
}

#[test]
fn records_hold_named_fields() {
    let output = printed(
        r#"
        let person = { name: "Ada", age: 36 }
        person.age = person.age + 1
        person["city"] = "London"
        print(person.name)
        print(person["age"])
        print(keys(person))
        print(person)
        "#,
    );

    assert_eq!(
        output,
        [
            "Ada",
            "37",
            "[name, age, city]",
            "{name: Ada, age: 37, city: London}"
        ]
    );
}

#[test]
fn string_and_list_methods_work() {
    let output = printed(
        r#"
        let text = "  Hello World  "
        print(text.trim().lower())
        print("a,b,c".split(","))
        print(["x", "y"].join("-"))
        print("framework".contains("work"))
        print([1, 2, 3].contains(4))
        print("file.rsx".ends_with(".rsx"))
        print("a-b".replace("-", "+"))
        "#,
    );

    assert_eq!(
        output,
        ["hello world", "[a, b, c]", "x-y", "true", "false", "true", "a+b"]
    );
}

#[test]
fn type_names_are_the_languages_own() {
    let output = printed(
        r#"
        print(type(1), type(1.5), type("a"), type(true), type([1]), type(none), type({ a: 1 }))
        "#,
    );

    assert_eq!(output, ["int float str bool list none record"]);
}

#[test]
fn runtime_errors_name_the_file_and_line() {
    let error = runtime_error("let items = [1, 2]\nlet value = items[5]\n");

    assert_eq!(error, "app.rsx:2:18: index 5 is out of range for length 2");
}

#[test]
fn dividing_by_zero_is_reported() {
    let error = runtime_error("let zero = 0\nprint(1 / zero)\n");

    assert_eq!(error, "app.rsx:2:9: cannot divide by zero");
}

#[test]
fn endless_recursion_is_stopped() {
    let error = runtime_error("fn forever(n) {\n    return forever(n + 1)\n}\nforever(0)\n");

    assert!(
        error.contains("forever() called itself too many times"),
        "{error}"
    );
}

#[test]
fn syntax_errors_point_at_the_problem() {
    assert_eq!(
        problems("let x = 5\nfn broken(a {\n    return a\n}\n"),
        ["app.rsx:2:13: expected ')', found '{'"]
    );

    assert_eq!(
        problems("let text = \"never closed\n"),
        ["app.rsx:1:12: this string is never closed"]
    );
}

#[test]
fn tag_table_is_sorted_for_lookup() {
    let tags = rustscript_core::token::tags();
    let mut sorted = tags.to_vec();

    sorted.sort();

    assert_eq!(tags, sorted.as_slice());
}

#[test]
fn values_inside_values_can_be_changed() {
    let output = printed(
        r#"
        let dots = [{ x: 1, tail: [0, 0] }, { x: 5, tail: [0, 0] }]

        dots[1].x += 2
        dots[0].tail[1] = 9
        dots[-1].colour = "red"
        print(dots)

        let grid = [[0, 0], [0, 0]]

        grid[1][0] = 7
        print(grid)

        let copy = dots

        copy[0].x = 100
        print(dots[0].x)
        "#,
    );

    assert_eq!(
        output,
        [
            "[{x: 1, tail: [0, 9]}, {x: 7, tail: [0, 0], colour: red}]",
            "[[0, 0], [7, 0]]",
            "1",
        ]
    );
}

#[test]
fn a_change_cannot_pass_through_something_missing() {
    assert_eq!(
        runtime_error("let ball = { x: 1 }\nball.speed.x = 2\n"),
        "app.rsx:2:1: there is no field 'speed' here; the fields are: x"
    );

    assert_eq!(
        runtime_error("let dots = [1]\ndots[3].x = 2\n"),
        "app.rsx:2:1: index 3 is out of range for length 1"
    );

    assert_eq!(
        runtime_error("let count = 1\ncount.total = 2\n"),
        "app.rsx:2:1: int has no fields to set"
    );
}

#[test]
fn maths_covers_circles_and_chance() {
    let output = printed(
        r#"
        print(sqrt(81))
        print(round(sin(pi() / 2) * 100))
        print(round(cos(0) * 100))

        let rolls = [random(), random(), random()]
        let inside = true

        for roll in rolls {
            if roll < 0 or roll >= 1 { inside = false }
        }

        print(inside)
        print(rolls[0] != rolls[1])
        "#,
    );

    assert_eq!(output, ["9", "100", "100", "true", "true"]);

    assert_eq!(
        runtime_error("print(sqrt(-4))\n"),
        "app.rsx:1:7: sqrt() cannot take the negative number -4"
    );
}

#[test]
fn shapes_only_work_while_a_canvas_is_being_drawn() {
    assert_eq!(
        problems("rect(0, 0, 1, 1, \"red\")\n"),
        ["app.rsx:1:1: rect() draws on a canvas; put it inside draw { } on a canvas"]
    );

    assert_eq!(
        runtime_error("fn mark() { rect(0, 0, 1, 1, \"red\") }\nmark()\n"),
        "app.rsx:1:13: rect() draws on a canvas, so it only works while a draw block is running"
    );
}
