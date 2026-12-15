#[cfg(target_arch = "wasm32")]
#[unsafe(export_name = "rustscript_start")]
pub extern "C" fn start() {
    rustscript::web::start(|| rustscript::App::empty(rustscript::Host::new()));
}
