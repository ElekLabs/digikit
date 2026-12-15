//! One story on the host reference canvas: the production page path of the machines service (`native_page::draw_page`) over the host surface, composited on a screen buffer.
use crate::c_canvas::run;
use crate::font::Fonts;
use crate::image::Image;
use crate::screen::Screen;
use crate::screen_canvas::ScreenCanvas;
use crate::story::Draw as StoryDraw;
use crate::surface::HostSurface;
use dkrt_svc_machines::native_page::{
    draw_page, Canvas, Clipped, Content, Draw, InputEvent, NativePage, PageTable, State, View,
};

/// The view of the page: the first page of machine type 3, track 0.
struct StoryView;
impl View for StoryView {
    fn page_index(&self) -> u32 {
        0
    }
    fn page_count(&self) -> u32 {
        1
    }
    fn native_type(&self) -> i32 {
        3
    }
    fn track(&self) -> u32 {
        0
    }
    fn value(&self, _code: u32) -> i32 {
        0
    }
    fn invalidate(&self) {}
}

/// The draw callback of the page calls the story with the C table of the canvas.
struct StoryContent {
    story: StoryDraw,
    /// What the boxes of the story cut off: lit pixels and characters.
    clipped: u64,
}
impl<'a> Content<HostSurface<'a>> for StoryContent {
    fn draw(
        &mut self,
        _page: &NativePage,
        _state: &State,
        canvas: &mut Canvas<'_, HostSurface<'a>>,
    ) {
        let story = self.story;
        self.clipped = run(canvas, |page, cut| story.run(page, cut));
    }
    fn input(&mut self, _page: &NativePage, _state: &State, _event: &InputEvent) {}
}

/// Renders `story` on a `width` x `height` screen; the image, and the pixels the story drew outside its canvas. A `screen` story draws on the whole screen (`screen_canvas.rs`), any other on the machines page canvas.
pub fn render(
    story: StoryDraw,
    screen: bool,
    fonts: &Fonts,
    width: usize,
    height: usize,
) -> Result<(Image, u64), String> {
    if screen {
        let mut canvas = ScreenCanvas::new(width, height, fonts);
        let clipped = run(&mut canvas, |page, cut| story.run(page, cut));
        return Ok((canvas.into_image(), clipped));
    }
    let mut table = PageTable::new(0);
    let bindings = [[0u32; 3]; 8];
    table
        .register(
            3,
            0,
            2,
            0,
            b"Story",
            0x1000,
            0x2000,
            &bindings,
            &[],
            0,
            false,
        )
        .map_err(|()| "the story page was refused".to_string())?;
    let view = StoryView;
    let page = table
        .selected(&view)
        .ok_or("the story page is not selected")?
        .clone();
    let mut clipped = Box::new(Clipped::empty());
    let [plane0, _] = clipped.plane_ptrs();
    // SAFETY: the planes belong to `clipped`, which is boxed and outlives the surface
    let mut surface = unsafe { HostSurface::new(plane0, fonts) };
    let mut screen = Screen::new(width, height);
    let mut content = StoryContent { story, clipped: 0 };
    let drawn = draw_page(
        &page,
        &view,
        &mut surface,
        &mut screen,
        &mut clipped,
        &mut content,
    );
    if drawn != Draw::Handled {
        return Err("the page was not drawn".into());
    }
    Ok((
        Image {
            width,
            height,
            pixels: screen.pixels().to_vec(),
        },
        content.clipped,
    ))
}
