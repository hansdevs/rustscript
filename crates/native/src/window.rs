use anyrender_vello_cpu::VelloCpuWindowRenderer;
use blitz_shell::{BlitzApplication, BlitzShellProxy, WindowConfig, create_default_event_loop};
use rustscript_core::{App, Diagnostic};

use crate::document::NativeDocument;

pub fn launch(app: App, title: &str) -> Result<(), Diagnostic> {
    let document = NativeDocument::new(app, title, None)?;

    let event_loop = create_default_event_loop();
    let (proxy, receiver) = BlitzShellProxy::new(event_loop.create_proxy());
    let mut application = BlitzApplication::new(proxy, receiver);

    application.add_window(WindowConfig::new(
        Box::new(document),
        VelloCpuWindowRenderer::new(),
    ));

    event_loop
        .run_app(Box::new(application))
        .map_err(|error| Diagnostic::general(format!("the window could not be opened: {error}")))
}
