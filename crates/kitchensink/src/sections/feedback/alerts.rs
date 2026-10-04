//! `feedback` page: ConfirmPopover, toasts, Banner, InlineAlert, EmptyState, ErrorCard.

use crate::registry::Page;
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use horizon_core::prelude::*;
use horizon_core::{Size, Tone};
use horizon_feedback::prelude::*;
use std::time::Duration;

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(12.))
}

/// Overlay triggers come first so `measure feedback --click X,Y` reaches them in the default 1200×800 window: the
/// danger ConfirmPopover trigger is the first control of the first demo row.
pub fn build(page: &mut Page, _window: &mut Window, cx: &mut App) {
    confirm(page, cx);
    toasts(page, cx);
    banners(page, cx);
    inline_alerts(page);
    empty_states(page);
    error_cards(page);
}

/// The last ConfirmPopover outcome.
struct Echo {
    text: SharedString,
}

impl Render for Echo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Text::new(self.text.clone()).size(TextSize::Sm).color(cx.theme().color.fg_muted)
    }
}

fn confirm(page: &mut Page, cx: &mut App) {
    page.heading("ConfirmPopover", Some("Anchored to its trigger; Cancel, Escape or an outside press close it."));
    let echo = cx.new(|_| Echo { text: "Nothing confirmed yet".into() });
    page.demo("Danger and accent", move |_, cx| {
        let danger_fg = cx.theme().color.danger_fg;
        let (delete_echo, merge_echo) = (echo.downgrade(), echo.downgrade());
        row()
            .child(
                ConfirmPopover::new(
                    "confirm-delete",
                    Button::new("confirm-delete-trigger", "Delete branch")
                        .variant(ButtonVariant::Ghost)
                        .text_color(danger_fg),
                    "Delete branch feature/rate-table?",
                )
                .description("This can't be undone.")
                .confirm_label("Delete")
                .on_confirm(move |_, cx| {
                    let _ = delete_echo.update(cx, |echo, cx| {
                        echo.text = "Deleted feature/rate-table".into();
                        cx.notify();
                    });
                }),
            )
            .child(
                ConfirmPopover::new(
                    "confirm-merge",
                    Button::new("confirm-merge-trigger", "Merge branch"),
                    "Merge rate-table into main?",
                )
                .tone(ConfirmTone::Accent)
                .description("3 commits will be merged. Checks passed.")
                .confirm_label("Merge")
                .on_confirm(move |_, cx| {
                    let _ = merge_echo.update(cx, |echo, cx| {
                        echo.text = "Merged rate-table into main".into();
                        cx.notify();
                    });
                }),
            )
            .child(echo.clone())
    });
}

/// Toast buttons. The toaster is mounted on the window's overlay host on the first press.
struct ToastDemo {
    toaster: Option<Entity<Toaster>>,
    count: usize,
}

impl ToastDemo {
    fn ensure_toaster(&mut self, window: &mut Window, cx: &mut App) {
        if self.toaster.is_none() {
            let toaster = cx.new(Toaster::new);
            Toaster::mount(toaster.clone(), window, cx);
            self.toaster = Some(toaster);
        }
    }
}

impl Render for ToastDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: &'static str| Button::new(id, label).size(Size::Sm);
        row()
            .child(button("toast-success", "Success").on_click(cx.listener(|this, _, window, cx| {
                this.ensure_toaster(window, cx);
                this.count += 1;
                toast::show(
                    ToastOptions::new(format!("Pushed {} commits", this.count))
                        .description("main to origin/main")
                        .tone(Tone::Success),
                    cx,
                );
            })))
            .child(button("toast-error", "Error with action").on_click(cx.listener(|this, _, window, cx| {
                this.ensure_toaster(window, cx);
                toast::show(
                    ToastOptions::new("Build failed")
                        .description("Cannot find RateTable")
                        .tone(Tone::Danger)
                        .action("Open log", |_, _| {}),
                    cx,
                );
            })))
            .child(button("toast-ai", "AI").on_click(cx.listener(|this, _, window, cx| {
                this.ensure_toaster(window, cx);
                toast::show(
                    ToastOptions::new("Apollo finished the refactor")
                        .description("12 files changed. Review the diff.")
                        .tone(Tone::Ai),
                    cx,
                );
            })))
            .child(button("toast-promise", "Deploy (3 s)").on_click(cx.listener(|this, _, window, cx| {
                this.ensure_toaster(window, cx);
                let work = cx.background_executor().timer(Duration::from_secs(3));
                toast::promise(
                    async move {
                        work.await;
                        Ok::<(), ()>(())
                    },
                    "Deploying to production…",
                    "Deployed to production",
                    "Deploy failed",
                    cx,
                )
                .detach();
            })))
            .child(
                button("toast-dismiss", "Dismiss all")
                    .variant(ButtonVariant::Ghost)
                    .on_click(|_, _, cx| toast::dismiss_all(cx)),
            )
    }
}

fn toasts(page: &mut Page, cx: &mut App) {
    page.heading("Toast", Some("Bottom-right stack on the overlay host; hover a toast to pause its 5 s clock."));
    let demo = cx.new(|_| ToastDemo { toaster: None, count: 2 });
    page.demo("Show a toast", move |_, _| demo.clone());
    page.demo("Cards", |_, _| {
        row()
            .items_start()
            .child(ToastCard::new(
                "card-success",
                ToastOptions::new("Pushed 3 commits").description("main to origin/main").tone(Tone::Success),
            ))
            .child(ToastCard::new(
                "card-ai",
                ToastOptions::new("Apollo finished the refactor")
                    .description("12 files changed. Review the diff.")
                    .tone(Tone::Ai),
            ))
    });
    page.row(|_, _| {
        row()
            .items_start()
            .child(ToastCard::new(
                "card-danger",
                ToastOptions::new("Build failed")
                    .description("Cannot find RateTable")
                    .tone(Tone::Danger)
                    .action("Open log", |_, _| {}),
            ))
            .child(ToastCard::new("card-info", ToastOptions::new("Indexing 4,120 files").tone(Tone::Info)))
    });
}

/// A dismissible banner the demo owns, with a way to bring it back.
struct BannerDemo {
    open: bool,
}

impl Render for BannerDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w(px(640.))
            .child(
                Banner::new("live-banner")
                    .tone(Tone::Warning)
                    .title("Low disk space")
                    .body("Less than 2 GB left on this volume.")
                    .action(Button::new("live-banner-manage", "Manage").size(Size::Sm).variant(ButtonVariant::Ghost))
                    .open(self.open)
                    .on_open_change(move |open, _, cx| {
                        let _ = this.update(cx, |demo, cx| {
                            demo.open = open;
                            cx.notify();
                        });
                    }),
            )
            .child(div().flex().child(
                Button::new("live-banner-reset", "Show banner").size(Size::Sm).disabled(self.open).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.open = true;
                        cx.notify();
                    }),
                ),
            ))
    }
}

fn banner(id: &'static str, tone: Tone, title: &'static str, body: &'static str) -> Banner {
    Banner::new(id).tone(tone).title(title).body(body)
}

fn banners(page: &mut Page, cx: &mut App) {
    page.heading("Banner", Some("Full-width status strips; dismissing collapses the strip, then unmounts it."));
    page.demo("Info and warning", |_, _| {
        div()
            .flex()
            .flex_col()
            .w(px(640.))
            .child(banner(
                "b-info",
                Tone::Info,
                "Sync paused",
                "Updating project dependencies. Some features are limited.",
            ))
            .child(banner("b-warning", Tone::Warning, "Low disk space", "Less than 2 GB left on this volume."))
    });
    page.demo("Danger, success and AI", |_, _| {
        div()
            .flex()
            .flex_col()
            .w(px(640.))
            .child(banner("b-danger", Tone::Danger, "Connection lost", "Retrying in 10 seconds."))
            .child(banner("b-success", Tone::Success, "Indexed", "All 4,120 files are ready."))
            .child(banner("b-ai", Tone::Ai, "Apollo", "Suggestions are available for InvoiceService.kt."))
    });
    page.demo("With an action", |_, _| {
        div().w(px(640.)).child(
            banner("b-update", Tone::Accent, "Update available", "Version 2.4 is ready to install.")
                .action(Button::new("b-update-restart", "Restart").size(Size::Sm).variant(ButtonVariant::Secondary)),
        )
    });
    let demo = cx.new(|_| BannerDemo { open: true });
    page.demo("Dismiss (controlled)", move |_, _| demo.clone());
}

const ALERTS: [(Tone, &str, &str); 7] = [
    (Tone::Neutral, "Read-only file", "InvoiceService.kt is generated and can't be edited."),
    (Tone::Accent, "New setting", "Format on save is now on by default."),
    (Tone::Success, "Tests passed", "128 tests passed in 14.2 s."),
    (Tone::Warning, "Deprecated API", "RateTable.legacyLookup will be removed in 3.0."),
    (Tone::Danger, "Migration failed", "Column rate_cents already exists."),
    (Tone::Info, "Indexing", "Search results may be incomplete for a few minutes."),
    (Tone::Ai, "Apollo", "A suggested change is ready to review."),
];

fn inline_alerts(page: &mut Page) {
    page.heading("InlineAlert", Some("Tinted callouts inside content, one per tone."));
    for pair in ALERTS.chunks(2) {
        let pair: Vec<_> = pair.to_vec();
        page.row(move |_, _| {
            div()
                .grid()
                .grid_cols(2)
                .gap(px(12.))
                .w(px(760.))
                .children(pair.iter().map(|&(tone, title, body)| InlineAlert::new().tone(tone).title(title).body(body)))
        });
    }
}

fn empty_states(page: &mut Page) {
    page.heading("EmptyState", Some("Centred placeholders: md with an action, sm without."));
    page.demo("Default and no results", |_, _| {
        row()
            .items_start()
            .child(
                EmptyState::new()
                    .icon(IconName::Inbox)
                    .title("No problems found")
                    .description("Run checks to analyze the project.")
                    .actions(Button::new("empty-run", "Run checks").variant(ButtonVariant::Primary)),
            )
            .child(
                EmptyState::new()
                    .size(EmptyStateSize::Sm)
                    .icon(IconName::Search)
                    .title("No results")
                    .description("Try a different search term."),
            )
    });
    page.demo("With actions", |_, _| {
        EmptyState::new()
            .icon(IconName::Bot)
            .title("No agent runs yet")
            .description("Start a run to have Apollo work on a task in this repository.")
            .actions(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("empty-new-run", "New run").variant(ButtonVariant::Ai).leading(IconName::Sparkles),
                    )
                    .child(Button::new("empty-guide", "Read the guide").variant(ButtonVariant::Ghost)),
            )
    });
}

const STACK: &str = "InvoiceService.kt:42 — cannot find RateTable
    at com.example.billing.InvoiceService.price(InvoiceService.kt:42)
    at com.example.billing.InvoiceService.total(InvoiceService.kt:31)
    at com.example.billing.CheckoutController.submit(CheckoutController.kt:88)
    at com.example.http.Router.dispatch(Router.kt:57)
    at com.example.http.Server.handle(Server.kt:120)";

fn error_cards(page: &mut Page) {
    page.heading("ErrorCard", Some("Stack behind a disclosure; Copy writes it to the clipboard."));
    page.demo("Collapsed (click Stack trace) and with Report", |_, _| {
        row()
            .items_start()
            .child(
                div()
                    .w(px(360.))
                    .child(ErrorCard::new("err-build", "Build failed").message("Cannot find RateTable").stack(STACK)),
            )
            .child(
                div().w(px(320.)).child(
                    ErrorCard::new("err-sync", "Sync failed")
                        .message("The remote rejected the push.")
                        .on_retry(|_, _| {})
                        .on_report(|_, _| {}),
                ),
            )
    });
    page.demo("Stack expanded", |_, _| {
        div().w(px(640.)).child(
            ErrorCard::new("err-open", "Build failed").message("Cannot find RateTable").stack(STACK).default_open(true),
        )
    });
}
