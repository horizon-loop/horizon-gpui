//! `spike shot`: render a scene offscreen and write a 2x PNG.
//!
//! No screen capture: the scene runs on GPUI's headless test platform (`HeadlessAppContext`, `test-support`) with
//! the real macOS text system (CoreText via font-kit, so Inter shapes exactly as in a window) and the Metal headless
//! renderer, which draws the window's `Scene` into an offscreen texture and reads it back
//! (`Window::render_to_image`). The test window's scale factor is 2, so a W x H CSS px window yields a 2W x 2H PNG.
//! Same element tree, same layout, same Metal shaders as a real window; only the presentation path differs.

use crate::scenes::Scene;
use crate::{Options, Root};
use anyhow::Context as _;
use gpui::{HeadlessAppContext, px, size};
use horizon::{Theme, ThemeOptions};
use std::path::Path;
use std::sync::Arc;

pub fn shot(scene: &'static Scene, options: Options, out: &Path) -> anyhow::Result<()> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx =
        HeadlessAppContext::with_platform(text_system, Arc::new(horizon::Assets), gpui_platform::current_headless_renderer);
    cx.update(|cx| Theme::init(ThemeOptions::new(options.theme), cx));
    let window = cx.open_window(size(px(options.width), px(options.height)), |window, cx| Root::new(scene, window, cx))?;
    let window = window.into();
    // Two draws: the first lays out and may start async work (image/font loads) that the second picks up.
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))?;
    }
    let image = cx.capture_screenshot(window)?;
    if let Some(dir) = out.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    image.save(out).with_context(|| format!("write {}", out.display()))?;
    eprintln!("spike shot: {} ({}x{} px, 2x) -> {}", scene.name, image.width(), image.height(), out.display());
    Ok(())
}
