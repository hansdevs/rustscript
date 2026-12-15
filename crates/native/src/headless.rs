use anyrender::render_to_buffer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::Document;
use blitz_paint::paint_scene;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, PointerCoords, UiEvent,
    UiEventData,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use blitz_traits::time::Timestamp;
use rustscript_core::{App, Diagnostic};

use crate::document::NativeDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

pub struct Headless {
    document: NativeDocument,
    size: Size,
}

impl Headless {
    pub fn new(app: App, size: Size) -> Result<Self, Diagnostic> {
        let viewport = Viewport::new(size.width, size.height, 1.0, ColorScheme::Light);
        let mut document = NativeDocument::new(app, "RustScript", Some(viewport))?;

        document.base().resolve_at_time_origin();

        Ok(Headless { document, size })
    }

    pub fn document(&mut self) -> &mut NativeDocument {
        &mut self.document
    }

    pub fn send(&mut self, event: UiEventData) {
        self.document
            .handle_ui_event(UiEvent::new(event, Timestamp::ZERO));
        self.document.poll(None);
        self.document.base().resolve_at_frame_time();
    }

    pub fn click(&mut self, x: f32, y: f32) {
        let pointer = |buttons: MouseEventButtons| BlitzPointerEvent {
            id: BlitzPointerId::MOUSE,
            is_primary: true,
            coords: PointerCoords {
                page_x: x,
                page_y: y,
                screen_x: x,
                screen_y: y,
                client_x: x,
                client_y: y,
            },
            button: MouseEventButton::Main,
            buttons,
            mods: Default::default(),
            details: Default::default(),
            element: Default::default(),
            active_pointers: Default::default(),
        };

        self.send(UiEventData::PointerMove(pointer(MouseEventButtons::None)));
        self.send(UiEventData::PointerDown(pointer(MouseEventButtons::Primary)));
        self.send(UiEventData::PointerUp(pointer(MouseEventButtons::None)));
    }

    pub fn pixels(&mut self) -> Vec<u8> {
        let Size { width, height } = self.size;
        let document = self.document.base();

        document.resolve_at_frame_time();

        render_to_buffer::<VelloCpuImageRenderer, _>(
            |scene| paint_scene(scene, document, 1.0, width, height, 0, 0),
            width,
            height,
        )
    }

    pub fn png(&mut self) -> Result<Vec<u8>, String> {
        let pixels = self.pixels();
        let mut encoded = Vec::new();

        let mut encoder = png::Encoder::new(&mut encoded, self.size.width, self.size.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer
            .write_image_data(&pixels)
            .map_err(|error| error.to_string())?;
        writer.finish().map_err(|error| error.to_string())?;

        Ok(encoded)
    }
}
