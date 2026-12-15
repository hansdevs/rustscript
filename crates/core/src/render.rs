use std::rc::Rc;

use crate::ast::{Element, Expr, Page, Stmt, StyleProp, Tag};
use crate::interp::{Interpreter, Scope};
use crate::source::Outcome;
use crate::style;
use crate::value::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum VNode {
    Element(VElement),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VElement {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub listeners: Vec<(String, usize)>,
    pub children: Vec<VNode>,
}

pub struct Bound {
    pub body: Rc<Vec<Stmt>>,
    pub scope: Scope,
}

pub struct Rendered {
    pub title: Option<String>,
    pub root: VElement,
    pub handlers: Vec<Bound>,
}

pub fn render(page: &Page, scope: Scope, interpreter: &mut Interpreter) -> Outcome<Rendered> {
    let mut renderer = Renderer {
        interpreter,
        handlers: Vec::new(),
    };

    renderer.interpreter.push_frame(scope);
    let title = renderer.title(page);
    let root = renderer.page(page);
    renderer.interpreter.pop_frame();

    Ok(Rendered {
        title: title?,
        root: root?,
        handlers: renderer.handlers,
    })
}

struct Renderer<'a> {
    interpreter: &'a mut Interpreter,
    handlers: Vec<Bound>,
}

impl Renderer<'_> {
    fn title(&mut self, page: &Page) -> Outcome<Option<String>> {
        match &page.title {
            Some(title) => Ok(Some(self.interpreter.evaluate(title)?.to_string())),
            None => Ok(None),
        }
    }

    fn page(&mut self, page: &Page) -> Outcome<VElement> {
        let mut root = VElement {
            tag: "body".to_string(),
            ..VElement::default()
        };

        self.styles(&page.styles, &mut root.attributes)?;
        self.elements(&page.children, &mut root.children)?;

        Ok(root)
    }

    fn elements(&mut self, elements: &[Element], output: &mut Vec<VNode>) -> Outcome<()> {
        for element in elements {
            self.element(element, output)?;
        }

        Ok(())
    }

    fn element(&mut self, element: &Element, output: &mut Vec<VNode>) -> Outcome<()> {
        match element {
            Element::Tag(tag) => self.tag(tag, output),

            Element::If {
                condition,
                then_body,
                else_body,
            } => {
                let body = match self.interpreter.evaluate(condition)?.is_truthy() {
                    true => then_body,
                    false => else_body,
                };
                self.elements(body, output)
            }

            Element::For {
                variable,
                iterable,
                body,
            } => self.repeat(variable, iterable, body, output),
        }
    }

    fn repeat(
        &mut self,
        variable: &str,
        iterable: &Expr,
        body: &[Element],
        output: &mut Vec<VNode>,
    ) -> Outcome<()> {
        let items = self.interpreter.items(iterable)?;
        let outer = self.interpreter.locals().remove(variable);

        let mut outcome = Ok(());

        for item in items {
            self.interpreter.set_local(variable, item);
            outcome = self.elements(body, output);

            if outcome.is_err() {
                break;
            }
        }

        self.interpreter.restore_local(variable, outer);

        outcome
    }

    fn tag(&mut self, tag: &Tag, output: &mut Vec<VNode>) -> Outcome<()> {
        if tag.name == "text" {
            if let Some(text) = &tag.text {
                output.push(VNode::Text(self.interpreter.evaluate(text)?.to_string()));
            }
            return Ok(());
        }

        let mut element = VElement {
            tag: tag.name.clone(),
            ..VElement::default()
        };

        for attribute in &tag.attributes {
            match self.interpreter.evaluate(&attribute.value)? {
                Value::Bool(false) | Value::None => {}
                Value::Bool(true) => element.attributes.push((attribute.name.clone(), String::new())),
                value => element
                    .attributes
                    .push((attribute.name.clone(), value.to_string())),
            }
        }

        self.styles(&tag.styles, &mut element.attributes)?;

        for handler in &tag.handlers {
            element
                .listeners
                .push((handler.event.clone(), self.handlers.len()));

            self.handlers.push(Bound {
                body: handler.body.clone(),
                scope: self.interpreter.locals(),
            });
        }

        if let Some(text) = &tag.text {
            let text = self.interpreter.evaluate(text)?.to_string();
            element.children.push(VNode::Text(text));
        }

        self.elements(&tag.children, &mut element.children)?;

        output.push(VNode::Element(element));

        Ok(())
    }

    fn styles(&mut self, styles: &[StyleProp], attributes: &mut Vec<(String, String)>) -> Outcome<()> {
        let mut declarations = Vec::new();

        for property in styles {
            let value = match &property.value {
                Some(expression) => Some(self.interpreter.evaluate(expression)?.to_string()),
                None => None,
            };

            declarations.extend(style::expand(&property.name, value.as_deref()));
        }

        if !declarations.is_empty() {
            attributes.push(("style".to_string(), style::inline(&declarations)));
        }

        Ok(())
    }
}
