// Compiles tests/c/*.c against sdk/include into a static library that the tests link.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let includes = [
        root.join("../../../../sdk/include"),
        root.join("../../../core/include"),
        root.join("../include"),
        // tests/c/menu_detach.c includes core/ui's menu files, which include the firmware bindings
        root.join("../../../../ports/bindings/include"),
    ];
    // the browser list's draw and the components the menu's screens call are functions of the system package (runtime/apps/ui-components)
    let components_dir = root.join("../../../apps/ui-components/src");
    let src_dir = root.join("tests/c");
    // The pure functions of the chooser and the sample picker (settings/field.c, the SDK's sample/slot_text.c and chooser/file_info.c, and the package's row_sort.c, text.c and path.c of runtime/apps/ui-components) are linked; the settings page (sdk/src/settings/page.c) is included by tests/c/settings_page.c; its screens (sdk/src/sample/picker.c) are included by tests/c/picker_fake.c.
    let sdk_src = root.join("../../../../sdk/src");
    let components_src = root.join("../../../apps/ui-components/src");
    println!("cargo:rerun-if-changed={}", sdk_src.display());
    println!("cargo:rerun-if-changed={}", components_src.display());
    println!(
        "cargo:rerun-if-changed={}",
        components_src.join("../focus").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("../../../../sdk/tests/canvas").display()
    );
    for dir in includes.iter().chain([&components_dir, &src_dir]) {
        println!("cargo:rerun-if-changed={}", dir.display());
    }

    let mut sources: Vec<PathBuf> = std::fs::read_dir(&src_dir)
        .expect("tests/c")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    sources.sort();
    let mut build = cc::Build::new();
    build
        .std("c11")
        .warnings(false)
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .opt_level(1)
        .includes(&includes)
        .include(&src_dir)
        .files(&sources)
        .file(components_src.join("row_sort.c"))
        // the texts of a sample slot and of a file, which a module links into itself
        .file(sdk_src.join("sample/slot_text.c"))
        .file(sdk_src.join("chooser/file_info.c"))
        .file(sdk_src.join("chooser/info_lines.c"))
        .file(components_src.join("text.c"))
        .file(components_src.join("path.c"))
        .file(sdk_src.join("settings/field.c"))
        .include(&components_dir)
        .file(components_dir.join("browser_list.c"))
        .file(components_dir.join("scroll_text.c"))
        .file(components_dir.join("sub_canvas.c"))
        .file(components_dir.join("scrollbar.c"))
        .file(components_dir.join("title_bar.c"))
        .file(components_dir.join("column_row.c"))
        .file(components_dir.join("side_panel.c"))
        .file(components_dir.join("search_bar.c"))
        .file(components_dir.join("page_dots.c"))
        // the chooser view of the package and what it draws with: the picker runs over the real one (tests/c/chooser_driver.c)
        .file(components_dir.join("scroll_page.c"))
        .file(components_dir.join("../focus/chooser_view.c"))
        .file(components_dir.join("../focus/focus_list.c"))
        .file(components_dir.join("../focus/plain_list.c"))
        .file(components_dir.join("../focus/focus_panel.c"))
        .file(components_dir.join("../focus/focus_scroll_page.c"))
        // the canvas contract's driver: the calls of every case, with the boxes of dk_canvas_sub
        .file(root.join("../../../../sdk/tests/canvas/sub_driver.c"));
    // The pure logic of core/ui (no firmware): the SETTINGS rows, the canvas mapping and the text input checks. The view pool is the Rust crate dkrt-ui-views (src/views_pool.rs).
    // panel_keys.c is not linked: tests/c/views.c has its own ui_key_of_code.
    let ui_src = root.join("../src");
    println!("cargo:rerun-if-changed={}", ui_src.display());
    for f in [
        "settings_rows.c",
        "dialog_slot.c",
        "dialog_queue.c",
        "menu_owners.c",
        "key_defer.c",
        "key_map.c",
        "canvas_map.c",
        "text_input.c",
        "owner_call.c",
        "answer_queue.c",
        "refusals.c",
        "open_refused.c",
    ] {
        build.file(ui_src.join(f));
    }
    build.compile("dkuisample");
}
