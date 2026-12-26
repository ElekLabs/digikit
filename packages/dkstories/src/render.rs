//! One story on the host reference canvas: the production page path of the machines service (`native_page::draw_page`) over the host surface, composited on a screen buffer.
use crate::canvas_c::{run, CClipCount};
use crate::font::Fonts;
use crate::image::Image;
use crate::screen::Screen;
use crate::story::Draw as StoryDraw;
use crate::surface::HostSurface;
use dkrt_svc_machines::native_page::{
    draw_page, Canvas, Clipped, Content, Draw, InputEvent, NativePage, PageTable, State, View,
    HEIGHT, WIDE_WIDTH,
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
    /// What the story cut off.
    cut: CClipCount,
}
impl<'a> Content<HostSurface<'a>> for StoryContent {
    fn draw(
        &mut self,
        _page: &NativePage,
        _state: &State,
        canvas: &mut Canvas<'_, HostSurface<'a>>,
    ) -> bool {
        let story = self.story;
        self.cut = run(canvas, |page, cut| story.run(page, cut));
        true
    }
    fn input(&mut self, _page: &NativePage, _state: &State, _event: &InputEvent) -> bool {
        true
    }
}

/// A screen story: the production canvas over a surface of the screen's size (at most 64 rows), read back as an image. Rows count from the bottom in the plane.
fn render_screen(
    story: StoryDraw,
    fonts: &Fonts,
    width: usize,
    height: usize,
) -> Result<(Image, CClipCount), String> {
    if height > 64 {
        return Err(format!(
            "a screen of {height} rows has no plane here (64 at most)"
        ));
    }
    let mut plane = vec![0u32; 2 * width];
    // SAFETY: `plane` is alive and in place until the image is read, past the surface
    let mut surface =
        unsafe { HostSurface::new(plane.as_mut_ptr(), width as i32, height as i32, fonts) };
    let mut canvas = Canvas::screen(&mut surface, width as u32, height as u32);
    let cut = run(&mut canvas, |page, cut| story.run(page, cut));
    let mut pixels = vec![0u8; width * height];
    for y in 0..height {
        let row = height - 1 - y;
        for x in 0..width {
            pixels[y * width + x] = (plane[2 * x + row / 32] >> (31 - row % 32) & 1) as u8;
        }
    }
    Ok((
        Image {
            width,
            height,
            pixels,
        },
        cut,
    ))
}

/// Renders `story` on a `width` x `height` screen; the image, and what the story cut off. A `screen` story draws on the whole screen (the same production canvas over a surface of the screen's size), any other on the machines page canvas.
pub fn render(
    story: StoryDraw,
    screen: bool,
    fonts: &Fonts,
    width: usize,
    height: usize,
) -> Result<(Image, CClipCount), String> {
    if screen {
        return render_screen(story, fonts, width, height);
    }
    // the page's name has a device address in the table; the table sits in the map for the render
    let map = dkrt_test_support::address_map::AddressMap::new();
    let _space = map.install();
    let mut table = PageTable::new(0);
    map.place(
        &mut table as *mut PageTable as *mut u8,
        core::mem::size_of::<PageTable>(),
    );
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
            Default::default(),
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
    let mut surface = unsafe { HostSurface::new(plane0, WIDE_WIDTH as i32, HEIGHT, fonts) };
    let mut screen = Screen::new(width, height);
    let mut content = StoryContent {
        story,
        cut: CClipCount::default(),
    };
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
        content.cut,
    ))
}
