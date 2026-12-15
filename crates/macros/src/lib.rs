mod emit;
mod model;
mod page;

use proc_macro::TokenStream;
use syn::{ItemMod, LitStr, parse_macro_input};

#[proc_macro_attribute]
pub fn app(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(arguments as LitStr);
    let module = parse_macro_input!(item as ItemMod);

    let model = match model::Model::read(&module) {
        Ok(model) => model,
        Err(error) => return error.to_compile_error().into(),
    };

    let page = page::load(&path, &model);

    emit::module(&module, &model, &page).into()
}
