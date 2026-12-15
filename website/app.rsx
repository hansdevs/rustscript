use rust { state, add, reset, is_prime, tour }

import "app.css"
import "logo.png"
import "github.svg"

let repository = "https://github.com/hansdevs/rustscript"
let features = tour()
let copied = ""

fn verdict(count) {
    if is_prime(count) { return "{count} is prime" }
    return "{count} is not prime"
}

fn copy_label(source) {
    if copied == source { return "Copied" }
    return "Copy"
}

fn copy_class(source) {
    if copied == source { return "copy done" }
    return "copy"
}

page {
    title: "RustScript"

    header {
        img { src: "{logo}" alt: "The RS sign" }

        h1 "RustScript"

        p {
            class: "tagline"
            text "A small language for writing web pages, with Rust behind it."
        }

        nav {
            a "Install" { href: "#install" }
            a "Commands" { href: "#commands" }
            a "Source on GitHub" { href: "{repository}" }
        }
    }

    main {
        p {
            text "RustScript files end in "
            code ".rsx"
            text ". You write the page in them. When the page needs real work done, you write that part "
            text "in Rust, and the two are built into one file the browser runs."
        }

        p {
            text "It is useful when you already have Rust doing the work, like a parser, a simulation or a search, "
            text "and you want a page on top of it without taking on a JavaScript toolchain. "
            text "The build checks the page against your Rust, so a renamed function stops the build "
            text "instead of breaking the page in front of someone. These are its features."
        }

        nav {
            class: "contents"

            for feature in features {
                a "{feature.title}" { href: "#{feature.slug}" }
            }
        }

        for feature in features {
            section {
                id: "{feature.slug}"

                h2 "{feature.title}"

                for block in feature.blocks {
                    if block.kind == "text" {
                        p {
                            for span in block.spans {
                                if span.link != "" {
                                    a "{span.text}" { href: "{span.link}" }
                                } else if span.code {
                                    code "{span.text}"
                                } else {
                                    text "{span.text}"
                                }
                            }
                        }
                    }

                    if block.kind == "step" {
                        p {
                            class: "step"

                            span "{block.label}" { class: "number" }

                            span {
                                for span in block.spans {
                                    if span.code {
                                        code "{span.text}"
                                    } else {
                                        text "{span.text}"
                                    }
                                }
                            }
                        }
                    }

                    if block.kind == "list" {
                        ul {
                            for item in block.items {
                                li {
                                    for span in item.spans {
                                        if span.link != "" {
                                            a "{span.text}" { href: "{span.link}" }
                                        } else if span.code {
                                            code "{span.text}"
                                        } else {
                                            text "{span.text}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if block.kind == "code" {
                        div {
                            class: "snippet {block.language}"

                            div {
                                class: "code"

                                for line in block.lines {
                                    div {
                                        class: "line"

                                        for token in line.tokens {
                                            span "{token.text}" { class: "{token.kind}" }
                                        }
                                    }
                                }
                            }

                            if block.language != "text" {
                                button "{copy_label(block.source)}" {
                                    class: "{copy_class(block.source)}"

                                    on click {
                                        copy(block.source)
                                        copied = block.source
                                    }
                                }
                            }
                        }
                    }

                    if block.kind == "release" {
                        div {
                            class: "release"

                            img { src: "{logo}" alt: "" }

                            for span in block.spans {
                                if span.code {
                                    span "{span.text}" { class: "version" }
                                } else {
                                    span "{span.text}" { class: "worn" }
                                }
                            }
                        }
                    }

                    if block.kind == "live" {
                        div {
                            class: "live"

                            p "{state.count}" { class: "count" }
                            p "{verdict(state.count)}" { class: "worn" }

                            div {
                                class: "actions"
                                button "Add 1" { on click { add(1) } }
                                button "Add 10" { on click { add(10) } }
                                button "Reset" { class: "quiet" on click { reset() } }
                            }

                            if len(state.history) > 0 {
                                p "So far: {state.history.join(", ")}" { class: "worn" }
                            }
                        }
                    }
                }
            }
        }
    }

    footer {
        p {
            text "© 2026 Hans Gamlien. Released under the "
            a "MIT License" { href: "{repository}/blob/main/LICENSE" }
            text "."
        }

        a {
            class: "github"
            href: "{repository}"

            img { src: "{github}" alt: "" }
            text "GitHub"
        }

        p {
            class: "colophon"
            text "This page is written in RustScript. Started at HackUSU 2026. "
            a "Read its source" { href: "{repository}/tree/main/website" }
        }
    }
}
