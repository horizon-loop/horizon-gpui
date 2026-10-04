//! Banner: dismissing reports once, collapses, then unmounts (uncontrolled); a controlled banner stays until its
//! owner closes it. ErrorCard: the stack disclosure toggles; Copy writes the stack to the clipboard and says so for
//! 1.5 s.

mod common;

use common::*;
use gpui::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, TestAppContext,
    Window, div, px,
};
use horizon_core::Tone;
use horizon_feedback::{Banner, ErrorCard};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

struct BannerPage {
    log: Log,
    /// `Some`: controlled.
    open: Option<bool>,
}

impl Render for BannerPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (dismiss_log, change_log) = (self.log.clone(), self.log.clone());
        let this = cx.entity().downgrade();
        let banner = Banner::new("sync")
            .tone(Tone::Warning)
            .title("Low disk space")
            .body("Less than 2 GB left.")
            .on_dismiss(move |_, _| dismiss_log.borrow_mut().push("dismiss".into()))
            .on_open_change(move |open, _, _| change_log.borrow_mut().push(format!("open:{open}")));
        let banner = match self.open {
            Some(open) => banner.open(open),
            None => banner,
        };
        let _ = this;
        div().w(px(600.)).flex().flex_col().child(div().debug_selector(|| "banner".into()).child(banner))
    }
}

fn banner_page(cx: &mut TestAppContext, open: Option<bool>) -> (gpui::VisualTestContext, Log, Entity<BannerPage>) {
    let log: Log = Rc::default();
    let page_log = log.clone();
    let slot: Rc<RefCell<Option<Entity<BannerPage>>>> = Rc::default();
    let out = slot.clone();
    let cx = window(cx, move |_, cx| {
        let page = cx.new(|_| BannerPage { log: page_log, open });
        *out.borrow_mut() = Some(page.clone());
        page.into()
    });
    let page = slot.borrow().clone().unwrap();
    (cx, log, page)
}

#[gpui::test]
fn banner_dismiss_collapses_then_unmounts(cx: &mut TestAppContext) {
    let (mut cx, log, _) = banner_page(cx, None);
    let cx = &mut cx;
    let height = bounds(cx, "banner").size.height;
    assert!(height > px(30.), "the strip is laid out: {height:?}");
    let dismiss = bounds(cx, "hz-banner-dismiss").center();
    click(cx, dismiss);
    assert_eq!(&*log.borrow(), &["dismiss", "open:false"]);
    advance(cx, 250);
    let after = cx.debug_bounds("banner").map(|b| b.size.height).unwrap_or_default();
    assert_eq!(after, px(0.), "gone after the collapse");
    assert!(cx.debug_bounds("hz-banner-dismiss").is_none());
}

#[gpui::test]
fn controlled_banner_waits_for_its_owner(cx: &mut TestAppContext) {
    let (mut cx, log, page) = banner_page(cx, Some(true));
    let cx = &mut cx;
    let dismiss = bounds(cx, "hz-banner-dismiss").center();
    click(cx, dismiss);
    advance(cx, 250);
    assert_eq!(&*log.borrow(), &["dismiss", "open:false"]);
    assert!(cx.debug_bounds("hz-banner-dismiss").is_some(), "still open until the owner closes it");
    cx.update(|_, cx| {
        page.update(cx, |page, cx| {
            page.open = Some(false);
            cx.notify();
        })
    });
    draw(cx);
    advance(cx, 250);
    assert!(cx.debug_bounds("hz-banner-dismiss").is_none());
    // Reopening brings it back at once.
    cx.update(|_, cx| {
        page.update(cx, |page, cx| {
            page.open = Some(true);
            cx.notify();
        })
    });
    draw(cx);
    assert!(cx.debug_bounds("hz-banner-dismiss").is_some());
}

struct CardPage {
    log: Log,
}

impl Render for CardPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        div().w(px(640.)).p(px(16.)).child(
            ErrorCard::new("build", "Build failed")
                .message("Cannot find RateTable")
                .stack(
                    "InvoiceService.kt:42 — cannot find RateTable\n    at InvoiceService.price(InvoiceService.kt:42)",
                )
                .on_open_change(move |open, _, _| log.borrow_mut().push(format!("open:{open}"))),
        )
    }
}

#[gpui::test]
fn error_card_stack_toggle_and_copy(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let page_log = log.clone();
    let mut cx = window(cx, move |_, cx| cx.new(|_| CardPage { log: page_log }).into());
    let cx = &mut cx;
    assert!(cx.debug_bounds("hz-error-stack-block").is_none(), "collapsed by default");
    let toggle = bounds(cx, "hz-error-stack-toggle").center();
    click(cx, toggle);
    assert_eq!(&*log.borrow(), &["open:true"]);
    assert!(cx.debug_bounds("hz-error-stack-block").is_some());

    let copy = bounds(cx, "hz-error-copy").center();
    click(cx, copy);
    let clipboard = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        clipboard.as_deref(),
        Some("InvoiceService.kt:42 — cannot find RateTable\n    at InvoiceService.price(InvoiceService.kt:42)")
    );
    let wide = bounds(cx, "hz-error-copy").size.width;
    advance(cx, 1_600);
    let narrow = bounds(cx, "hz-error-copy").size.width;
    assert!(wide > narrow, "\"Copied\" reverts to \"Copy\" after 1.5 s ({wide:?} vs {narrow:?})");

    let toggle = bounds(cx, "hz-error-stack-toggle").center();
    click(cx, toggle);
    assert!(cx.debug_bounds("hz-error-stack-block").is_none());
    assert_eq!(&*log.borrow(), &["open:true", "open:false"]);
}
