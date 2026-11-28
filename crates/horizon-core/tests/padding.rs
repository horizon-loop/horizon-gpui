//! Padding rules (skills/horizon-gpui/references/padding.md) on painted core containers: a card's content keeps one
//! inset on every side and its text stays 16px from the edge (P7); a text field centres its slots vertically and
//! keeps its text and icons clear of the well's edge (P5, P7).

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::audit::{self, PaddingRule, Shape, assert_padding};
use horizon_core::components::{Card, CardPadding, IconName, Text};
use horizon_core::infra::field::{FieldSize, TextField};
use horizon_core::{ActiveTheme, ThemeName, ThemeOptions, infra};

type Build = Box<dyn Fn() -> AnyElement>;

struct Host {
    build: Build,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(24.)).flex().flex_col().items_start().child((self.build)())
    }
}

/// Opens a window whose page paints the element `setup` returns a builder for (run once, in the window's context).
fn open(cx: &mut TestAppContext, setup: impl FnOnce(&mut Window, &mut App) -> Build) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(400.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let build = setup(window, cx);
            let host = cx.new(|_| Host { build });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

fn card(padding: CardPadding, footer: bool) -> Card {
    let card = Card::new("card")
        .padding(padding)
        .title("Build #1284")
        .description("main · 2m 14s")
        .w(px(320.))
        .child(div().debug_selector(|| "card-body".into()).child(Text::new("All 42 checks passed. Ready to deploy.")));
    if footer { card.footer(div().debug_selector(|| "card-footer".into()).child("Updated 2m ago")) } else { card }
}

/// P7: text inside a card keeps at least 16px from every edge.
fn assert_card_text_room(name: &str, card: Bounds<Pixels>, items: &[Shape]) {
    let bounds: Vec<_> = items.iter().map(|item| item.bounds).collect();
    let i = audit::insets(card, &bounds).expect("card items");
    for (side, inset) in [("top", i.top), ("right", i.right), ("bottom", i.bottom), ("left", i.left)] {
        assert!(inset >= 16. - audit::TOLERANCE, "`{name}`: text {inset:.1}px from the card's {side} edge (P7: ≥ 16)");
    }
}

/// Header and body sit 16 (md) / 24 (lg) from every edge, never tighter than the 12px gap between them; the card's
/// 12px corners are far from content that starts 16px in.
#[gpui::test]
fn card_content_keeps_one_inset_and_room_from_the_edge(cx: &mut TestAppContext) {
    for padding in [CardPadding::Md, CardPadding::Lg] {
        let mut cx = open(cx, move |_, _| Box::new(move || card(padding, false).into_any_element()));
        let radius = cx.update(|_, cx| cx.theme().radius.card);
        let outer = bounds(&mut cx, "hz-card");
        let items =
            [Shape::new(bounds(&mut cx, "hz-card-header"), 0.), Shape::new(bounds(&mut cx, "card-body"), 0.)];
        let name = format!("Card {padding:?}");
        assert_padding(&name, Shape::new(outer, radius), &items, PaddingRule::uniform());
        assert_card_text_room(&name, outer, &items);
    }
}

/// With a footer, its text returns to the same 16px spine and bottom inset. The footer sits under a hairline after a
/// wider break (4 + 12 + 12px): a new group, which P4 allows to be wider than the edge, so the gap rule is left out.
#[gpui::test]
fn card_footer_returns_to_the_content_inset(cx: &mut TestAppContext) {
    let mut cx = open(cx, |_, _| Box::new(|| card(CardPadding::Md, true).into_any_element()));
    let radius = cx.update(|_, cx| cx.theme().radius.card);
    let outer = bounds(&mut cx, "hz-card");
    let items = [
        Shape::new(bounds(&mut cx, "hz-card-header"), 0.),
        Shape::new(bounds(&mut cx, "card-body"), 0.),
        Shape::new(bounds(&mut cx, "card-footer"), 0.),
    ];
    let rule = PaddingRule { boundary_over_gap: false, ..PaddingRule::uniform() };
    assert_padding("Card with footer", Shape::new(outer, radius), &items, rule);
    assert_card_text_room("Card with footer", outer, &items);
}

fn field(cx: &mut TestAppContext, build: impl FnOnce(&mut Window, &mut Context<TextField>) -> TextField + 'static) -> VisualTestContext {
    open(cx, move |window, cx| {
        let field: Entity<TextField> = cx.new(|cx| build(window, cx));
        Box::new(move || div().w(px(300.)).child(field.clone()).into_any_element())
    })
}

/// P7: text and icons keep at least 8px from the well's sides.
fn assert_field_side_room(name: &str, well: Bounds<Pixels>, items: &[Shape]) {
    let bounds: Vec<_> = items.iter().map(|item| item.bounds).collect();
    let i = audit::insets(well, &bounds).expect("field slots");
    assert!(i.left >= 8. - audit::TOLERANCE, "`{name}`: leading inset {:.1}px (P7: ≥ 8)", i.left);
    assert!(i.right >= 8. - audit::TOLERANCE, "`{name}`: trailing inset {:.1}px (P7: ≥ 8)", i.right);
}

/// A plain field: the editor line is centred in the well's height and starts 12px in.
#[gpui::test]
fn text_field_centres_its_text(cx: &mut TestAppContext) {
    for size in [FieldSize::Sm, FieldSize::Md, FieldSize::Lg] {
        let mut cx = field(cx, move |window, cx| TextField::new("name", window, cx).size(size).default_value("invoice.ts"));
        let radius = cx.update(|_, cx| cx.theme().radius.field);
        let well = bounds(&mut cx, "hz-field-well");
        let items = [Shape::new(bounds(&mut cx, "hz-field-editor"), 0.)];
        let name = format!("TextField {size:?}");
        assert_padding(&name, Shape::new(well, radius), &items, PaddingRule::row());
        assert_field_side_room(&name, well, &items);
    }
}

/// Leading icon, text and the clear button: every slot centred vertically, the icon and the clear button 12px from
/// their sides (leading = trailing).
#[gpui::test]
fn text_field_slots_are_centred_and_balanced(cx: &mut TestAppContext) {
    for size in [FieldSize::Sm, FieldSize::Md, FieldSize::Lg] {
        let mut cx = field(cx, move |window, cx| {
            TextField::new("search", window, cx).size(size).leading(IconName::Search).clearable(true).default_value("rate")
        });
        let radius = cx.update(|_, cx| cx.theme().radius.field);
        let well = bounds(&mut cx, "hz-field-well");
        let items = [
            Shape::new(bounds(&mut cx, "hz-field-leading"), 0.),
            Shape::new(bounds(&mut cx, "hz-field-editor"), 0.),
            Shape::new(bounds(&mut cx, "hz-field-clear"), 1000.),
        ];
        let name = format!("TextField {size:?} with icon and clear");
        assert_padding(&name, Shape::new(well, radius), &items, PaddingRule { centred_x: true, ..PaddingRule::row() });
        assert_field_side_room(&name, well, &items);
    }
}
