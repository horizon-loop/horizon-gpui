//! A2UI message streams for the gallery and the headless shots, and the session/surface setup that draws them.

use std::rc::Rc;

use gpui::{App, AppContext, Entity, Window};
use horizon_a2ui::serde_json::{self, Value};
use horizon_a2ui::{A2uiHost, A2uiSession, A2uiSurface, Catalog, MessageProcessor, RendererMessage};

pub struct Stream {
    pub title: &'static str,
    pub surface_id: &'static str,
    /// A JSON array of envelopes, an example file (`{"messages": [...]}`) or JSON Lines.
    pub source: &'static str,
}

/// The Basic Catalog's own examples (a2ui-project/a2ui, Apache-2.0).
pub const BASIC: &[Stream] = &[
    Stream {
        title: "Contact form (specification stream)",
        surface_id: "contact_form_1",
        source: include_str!(
            "../../../../horizon-a2ui-core/tests/a2ui-spec/specification/v1_0/test/cases/contact_form_example.jsonl"
        ),
    },
    Stream {
        title: "Login form",
        surface_id: "gallery-login-form",
        source: include_str!("../../../../horizon-a2ui-core/tests/a2ui-spec/catalogs/basic/v1/examples/login-form.json"),
    },
    Stream {
        title: "Flight status",
        surface_id: "gallery-flight-status",
        source: include_str!("../../../../horizon-a2ui-core/tests/a2ui-spec/catalogs/basic/v1/examples/flight-status.json"),
    },
    Stream {
        title: "Coffee order",
        surface_id: "gallery-coffee-order",
        source: include_str!("../../../../horizon-a2ui-core/tests/a2ui-spec/catalogs/basic/v1/examples/coffee-order.json"),
    },
    Stream {
        title: "Every Basic Catalog component",
        surface_id: "basic-catalog-all",
        // horizon-native's fixture (ios/Tests/HorizonA2UITests/Fixtures), kept in step by horizon-ui's a2ui:parity.
        source: include_str!("basic-catalog-all.json"),
    },
];

/// The HorizonUI catalog's shared fixtures (`horizon-ui/a2ui/fixtures`).
pub const HORIZON: &[Stream] = &[
    Stream {
        title: "Approval card",
        surface_id: "approval",
        source: include_str!("../../../../horizon-a2ui/fixtures/approval-card.json"),
    },
    Stream {
        title: "Run summary",
        surface_id: "",
        source: include_str!("../../../../horizon-a2ui/fixtures/run-summary.json"),
    },
    Stream {
        title: "Settings form",
        surface_id: "",
        source: include_str!("../../../../horizon-a2ui/fixtures/settings-form.json"),
    },
    Stream {
        title: "Diff review",
        surface_id: "",
        source: include_str!("../../../../horizon-a2ui/fixtures/diff-review.json"),
    },
    Stream {
        title: "Blueprint",
        surface_id: "architecture",
        source: include_str!("../../../../horizon-a2ui/fixtures/blueprint.json"),
    },
    Stream {
        title: "Question",
        surface_id: "retry-policy",
        source: include_str!("../../../../horizon-a2ui/fixtures/question.json"),
    },
    Stream {
        title: "Review finding",
        surface_id: "review-212",
        source: include_str!("../../../../horizon-a2ui/fixtures/review-finding.json"),
    },
];

/// Prints what the surface would send to the agent.
struct StderrAgent;

impl A2uiHost for StderrAgent {
    fn send(&self, message: RendererMessage, data_model: Option<Value>, _: &mut App) {
        match data_model {
            Some(model) => eprintln!("a2ui → agent: {} (data model {model})", message.to_json()),
            None => eprintln!("a2ui → agent: {}", message.to_json()),
        }
    }
}

/// A session with both catalogs that has applied `stream` (a trailing `deleteSurface` is left out), and a view of
/// its surface (the stream's first surface when `surface_id` is empty).
pub fn surface(stream: &Stream, _window: &mut Window, cx: &mut App) -> Entity<A2uiSurface> {
    let parsed: Value = serde_json::from_str(stream.source).unwrap_or_else(|_| {
        Value::Array(stream.source.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
    });
    let mut messages = parsed.get("messages").cloned().unwrap_or(parsed);
    if let Value::Array(items) = &mut messages {
        items.retain(|message| message.get("deleteSurface").is_none());
    }
    let processor = MessageProcessor::new([Catalog::basic(), Catalog::horizon()]);
    let session = cx.new(|_| A2uiSession::new(processor).with_host(Rc::new(StderrAgent)));
    session.update(cx, |session, cx| {
        if let Err(error) = session.process(&messages, cx) {
            eprintln!("a2ui stream '{}' failed: {error}", stream.title);
        }
    });
    let surface_id = if stream.surface_id.is_empty() {
        session.read(cx).processor().surfaces().next().map(|surface| surface.id.clone()).unwrap_or_default()
    } else {
        stream.surface_id.to_owned()
    };
    cx.new(|cx| A2uiSurface::new(session, surface_id, cx))
}
