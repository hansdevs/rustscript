use std::rc::Rc;

use crate::value::Value;

pub const SHAPES: &[&str] = &["rect", "circle", "line", "text", "image"];

const THIN: &str = "1";
const READABLE: &str = "16";

pub fn is_shape(name: &str) -> bool {
    SHAPES.contains(&name)
}

#[derive(Default)]
pub struct Pictures {
    sources: Vec<Rc<str>>,
}

impl Pictures {
    pub fn sources(&self) -> &[Rc<str>] {
        &self.sources
    }

    fn number(&mut self, source: &Rc<str>) -> usize {
        let known = self
            .sources
            .iter()
            .position(|known| Rc::ptr_eq(known, source) || known == source);

        known.unwrap_or_else(|| {
            self.sources.push(source.clone());
            self.sources.len() - 1
        })
    }
}

fn number(name: &str, value: &Value) -> Result<String, String> {
    let number = value
        .as_number()
        .ok_or_else(|| format!("{name}() needs a number here, got {}", value.type_name()))?;

    Ok(((number * 100.0).round() / 100.0).to_string())
}

fn numbers(name: &str, values: &[&Value]) -> Result<String, String> {
    let written: Result<Vec<String>, String> = values.iter().map(|value| number(name, value)).collect();

    Ok(written?.join("\t"))
}

fn plain(value: &Value) -> String {
    value.to_string().replace(['\t', '\n', '\r'], " ")
}

fn picture(value: &Value, pictures: &mut Pictures) -> Result<usize, String> {
    match value {
        Value::Str(source) => Ok(pictures.number(source)),
        other => Err(format!(
            "image() needs an imported image or its address first, got {}",
            other.type_name()
        )),
    }
}

pub fn command(name: &str, arguments: &[Value], pictures: &mut Pictures) -> Result<String, String> {
    let places = |values: &[&Value]| numbers(name, values);

    match (name, arguments) {
        ("rect", [x, y, width, height, colour]) => Ok(format!(
            "rect\t{}\t{}",
            places(&[x, y, width, height])?,
            plain(colour)
        )),

        ("circle", [x, y, radius, colour]) => {
            Ok(format!("circle\t{}\t{}", places(&[x, y, radius])?, plain(colour)))
        }

        ("line", [x, y, to_x, to_y, colour]) => Ok(format!(
            "line\t{}\t{}\t{THIN}",
            places(&[x, y, to_x, to_y])?,
            plain(colour)
        )),

        ("line", [x, y, to_x, to_y, colour, width]) => Ok(format!(
            "line\t{}\t{}\t{}",
            places(&[x, y, to_x, to_y])?,
            plain(colour),
            number(name, width)?
        )),

        ("text", [words, x, y, colour]) => Ok(format!(
            "text\t{}\t{}\t{READABLE}\t{}",
            places(&[x, y])?,
            plain(colour),
            plain(words)
        )),

        ("text", [words, x, y, colour, size]) => Ok(format!(
            "text\t{}\t{}\t{}\t{}",
            places(&[x, y])?,
            plain(colour),
            number(name, size)?,
            plain(words)
        )),

        ("image", [source, x, y]) => Ok(format!(
            "image\t{}\t{}",
            picture(source, pictures)?,
            places(&[x, y])?
        )),

        ("image", [source, x, y, width, height]) => Ok(format!(
            "image\t{}\t{}",
            picture(source, pictures)?,
            places(&[x, y, width, height])?
        )),

        ("image", _) => Err(
            "image() takes an image, x and y, and then a width and height if it should be resized"
                .to_string(),
        ),

        _ => Err(format!("{name}() was given the wrong number of values")),
    }
}
