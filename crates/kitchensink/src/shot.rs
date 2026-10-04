//! `kitchensink shot`: render a story, section or bench offscreen and write a 2x PNG.
//!
//! No screen capture: the target runs on GPUI's headless test platform (`HeadlessAppContext`, `test-support`) with
//! the real macOS text system (CoreText via font-kit, so Inter shapes exactly as in a window) and the Metal headless
//! renderer, which draws the window's `Scene` into an offscreen texture and reads it back
//! (`Window::render_to_image`). The test window's scale factor is 2, so a W x H CSS px window yields a 2W x 2H PNG.
//! Same element tree, layout and Metal shaders as a real window; only the presentation path differs. There is no
//! desktop behind a headless window, so shots are always opaque (glass off).

use crate::app::KitchenSink;
use crate::{Options, Target};
use anyhow::Context as _;
use gpui::{AnyView, AnyWindowHandle, AppContext, HeadlessAppContext, px, size};
use horizon_core::infra::window_root;
use std::path::Path;
use std::sync::Arc;

pub fn shot(target: Target, options: Options, out: &Path) -> anyhow::Result<()> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx =
        HeadlessAppContext::with_platform(text_system, Arc::new(horizon_core::Assets), gpui_platform::current_headless_renderer);
    cx.update(|cx| crate::init(options.theme_options(&target, true), cx));
    let (width, height) = target.size(&options);
    let bounds = size(px(width), px(height));
    let window: AnyWindowHandle = match target {
        Target::Section(_) | Target::Shell(_) => {
            let section = target.section().context("no sections compiled in")?;
            cx.open_window(bounds, |window, cx| {
                let shell: AnyView = cx.new(|cx| KitchenSink::new(section, window, cx)).into();
                window_root(shell, window, cx)
            })?
            .into()
        }
        Target::Bench(bench) => cx
            .open_window(bounds, |window, cx| {
                let content = (bench.build)(window, cx);
                window_root(content, window, cx)
            })?
            .into(),
        Target::Story(story) => cx
            .open_window(bounds, |window, cx| {
                let content = crate::story_view(story, window, cx);
                window_root(content, window, cx)
            })?
            .into(),
    };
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
    eprintln!("kitchensink shot: {} ({}x{} px, 2x) -> {}", target.name(), image.width(), image.height(), out.display());
    Ok(())
}
