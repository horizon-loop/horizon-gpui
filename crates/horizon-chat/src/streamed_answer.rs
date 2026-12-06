//! `StreamedAnswer` (web `ai/StreamedAnswer.tsx`): an assistant answer that streams in: Markdown of the revealed
//! text, a caret, then numbered citation chips and follow-up buttons once done.
//!
//! Web: root `flex min-w-0 flex-col gap-3`; sources `flex flex-wrap gap-1.5` of citation pills; follow-ups
//! `flex flex-wrap gap-1.5` of `sm` Buttons. With `simulate` the component reveals `content` itself, `speed`
//! characters per 16 ms tick (web `useStream`), instantly under reduced motion.
//!
//! Hosts that stream real text pass the growing `content` with `streaming(true)`. For long conversations
//! [`crate::ChatThread`] keeps an incremental `MarkdownDoc` per streaming message instead (only the tail re-parses
//! and only changed blocks re-lay out); this component re-parses its `content` on each render, which is cheap for
//! one answer (~7 µs per 1 kB).

use horizon_core::sp;
use crate::chips::{Caret, citation_chip};
use crate::markdown::{BlockTail, Markdown, inline_element, inline_theme};
use crate::types::Source;
use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, Task, Window, div,
    prelude::*, px,
};
use horizon_core::components::Button;
use horizon_core::{ActiveTheme, Size, motion};
use horizon_text::{Inline, InlineRun, InlineStyle};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

type FollowUp = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type Done = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Web `useStream` tick.
const TICK: Duration = Duration::from_millis(16);

#[derive(IntoElement)]
pub struct StreamedAnswer {
    id: ElementId,
    content: SharedString,
    streaming: bool,
    simulate: bool,
    speed: usize,
    sources: Vec<Source>,
    follow_ups: Vec<SharedString>,
    on_follow_up: Option<FollowUp>,
    on_done: Option<Done>,
    markdown: bool,
    style: StyleRefinement,
}

impl StreamedAnswer {
    pub fn new(id: impl Into<ElementId>, content: impl Into<SharedString>) -> Self {
        StreamedAnswer {
            id: id.into(),
            content: content.into(),
            streaming: false,
            simulate: false,
            speed: 3,
            sources: Vec::new(),
            follow_ups: Vec::new(),
            on_follow_up: None,
            on_done: None,
            markdown: true,
            style: StyleRefinement::default(),
        }
    }

    /// The host is still receiving text: caret, tail fade, no sources or follow-ups yet.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// The component reveals `content` itself (`speed` characters per 16 ms tick). Instant under reduced motion.
    pub fn simulate(mut self, simulate: bool) -> Self {
        self.simulate = simulate;
        self
    }

    /// Characters per tick when simulating. Default 3.
    pub fn speed(mut self, speed: usize) -> Self {
        self.speed = speed.max(1);
        self
    }

    /// Numbered citation chips after the text.
    pub fn sources(mut self, sources: impl IntoIterator<Item = Source>) -> Self {
        self.sources = sources.into_iter().collect();
        self
    }

    pub fn follow_ups(mut self, follow_ups: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.follow_ups = follow_ups.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_follow_up(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_follow_up = Some(Rc::new(handler));
        self
    }

    /// Fires once per completed content: when a simulation ends, or when `streaming` turns off.
    pub fn on_done(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_done = Some(Rc::new(handler));
        self
    }

    /// Render the text as Markdown. Default true.
    pub fn markdown(mut self, markdown: bool) -> Self {
        self.markdown = markdown;
        self
    }
}

impl Styled for StreamedAnswer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The reveal progress and the done bookkeeping (keyed element state).
#[derive(Default)]
struct Reveal {
    /// The text the progress belongs to; a different text restarts the reveal.
    text: SharedString,
    count: usize,
    enabled: bool,
    task: Option<Task<()>>,
    was_live: bool,
    done_for: Option<SharedString>,
}

fn part(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

impl RenderOnce for StreamedAnswer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let StreamedAnswer {
            id,
            content,
            streaming,
            simulate,
            speed,
            sources,
            follow_ups,
            on_follow_up,
            on_done,
            markdown,
            style,
        } = self;
        let animate = simulate && !motion::reduced(cx);
        let reveal = window.use_keyed_state(part(&id, "reveal"), cx, |_, _| Reveal::default());
        // Restart the reveal whenever the text or the switch changes (same render: no stale "done" frame).
        let restart = {
            let r = reveal.read(cx);
            r.text != content || r.enabled != animate
        };
        if restart {
            let weak = reveal.downgrade();
            let total = content.len();
            reveal.update(cx, |r, cx| {
                r.text = content.clone();
                r.enabled = animate;
                r.count = if animate { 0 } else { total };
                r.task = animate.then(|| {
                    cx.spawn(async move |_, cx| {
                        loop {
                            cx.background_executor().timer(TICK).await;
                            let Ok(done) = weak.update(cx, |r, cx| {
                                r.count = (r.count + speed).min(total);
                                cx.notify();
                                r.count >= total
                            }) else {
                                return;
                            };
                            if done {
                                return;
                            }
                        }
                    })
                });
            });
        }
        let count = {
            let r = reveal.read(cx);
            let mut n = r.count.min(content.len());
            while !content.is_char_boundary(n) {
                n += 1;
            }
            n
        };
        let shown: SharedString = if count >= content.len() { content.clone() } else { content[..count].to_string().into() };
        let live = streaming || (animate && count < content.len());

        // onDone once per completed content, after the frame (never inside render).
        let fire = reveal.update(cx, |r, _| {
            if live {
                r.done_for = None;
                r.was_live = true;
                return false;
            }
            let fire = (r.was_live || simulate) && r.done_for.as_ref() != Some(&content);
            if fire {
                r.done_for = Some(content.clone());
            }
            r.was_live = false;
            fire
        });
        if fire && let Some(on_done) = on_done {
            window.defer(cx, move |window, cx| on_done(window, cx));
        }

        let theme = cx.theme();
        let (md, fg) = (theme.text.md, theme.color.fg);
        let body = if shown.is_empty() && live {
            // Web: `<p>{caret}</p>` (idle caret blinks while waiting for the first token).
            // optical: 3px drop centres the caret on the md text line
            div().h(px(md.line_height)).pl(sp(2.)).pt(sp(3.)).child(Caret::new(part(&id, "caret")).idle(true)).into_any_element()
        } else if markdown {
            Markdown::new(part(&id, "md"), shown.clone()).streaming(live).caret(live).into_any_element()
        } else {
            let inline = Inline {
                text: shown.clone(),
                runs: vec![InlineRun { start: 0, end: shown.len() as u32, style: InlineStyle::default(), link: None }],
            };
            let it = inline_theme(cx);
            div()
                .text_size(px(md.size))
                .line_height(px(md.line_height))
                .text_color(fg)
                .child(inline_element(part(&id, "text"), &inline, &it, md.size, &BlockTail { fade: live, caret: live }, window, cx))
                .into_any_element()
        };

        let sources_row = (!live && !sources.is_empty()).then(|| {
            div().flex().flex_wrap().gap(sp(6.)).children(sources.iter().map(|s| {
                citation_chip(part(&id, format!("src-{}", s.id)), s.id.clone(), s.title.clone(), s.url.clone(), cx)
            }))
        });
        let follow_row = (!live && !follow_ups.is_empty()).then(|| {
            div().flex().flex_wrap().gap(sp(6.)).children(follow_ups.iter().map(|q| {
                let q2 = q.clone();
                let handler = on_follow_up.clone();
                Button::new(part(&id, format!("fu-{q}")), q.clone()).size(Size::Sm).on_click(move |_, window, cx| {
                    if let Some(handler) = &handler {
                        handler(&q2, window, cx);
                    }
                })
            }))
        });

        let mut root = div().flex().flex_col().min_w_0().gap(sp(12.)).child(body).children(sources_row).children(follow_row);
        root.style().refine(&style);
        root
    }
}
