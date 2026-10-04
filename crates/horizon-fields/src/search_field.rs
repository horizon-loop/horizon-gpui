//! `SearchField`: a search input (web `inputs/SearchField.tsx`): core [`TextField`] with a magnifier, a clear button
//! while it has text, an optional shortcut hint while empty, and a spinner while loading.

use gpui::{
    App, AppContext, Context, ElementId, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
    prelude::FluentBuilder,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{IconName, Kbd, Spinner};
use horizon_core::infra::field::{FieldSize, TextField, Validation};
use horizon_core::interaction::ControlState;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// What the field's slots read every frame: loading swaps the shortcut hint for a spinner.
#[derive(Default)]
struct Slots {
    loading: Cell<bool>,
    shortcut: RefCell<Option<Vec<SharedString>>>,
}

/// The [`TextField`] props, kept until the field is built on the first render (builders have no window).
struct Config {
    id: ElementId,
    placeholder: SharedString,
    default_value: Option<SharedString>,
    size: FieldSize,
    state: Option<ControlState>,
    validation: Validation,
    disabled: bool,
    clearable: bool,
    on_change: Option<Callback>,
    on_submit: Option<Callback>,
}

/// Search input. An entity, created once:
///
/// ```ignore
/// let search = cx.new(|cx| SearchField::new("search", cx).placeholder("Search everywhere").shortcut(["⌘", "K"]));
/// ```
///
/// The inner [`TextField`] is built on the first render; [`SearchField::field`] returns it from then on.
pub struct SearchField {
    config: Option<Config>,
    field: Option<Entity<TextField>>,
    slots: Rc<Slots>,
}

impl SearchField {
    /// Placeholder "Search", clearable.
    pub fn new(id: impl Into<ElementId>, _cx: &mut Context<Self>) -> Self {
        SearchField {
            config: Some(Config {
                id: id.into(),
                placeholder: "Search".into(),
                default_value: None,
                size: FieldSize::Md,
                state: None,
                validation: Validation::None,
                disabled: false,
                clearable: true,
                on_change: None,
                on_submit: None,
            }),
            field: None,
            slots: Rc::default(),
        }
    }

    fn config(&mut self) -> &mut Config {
        self.config.as_mut().expect("SearchField builders run before the first render")
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.config().placeholder = placeholder.into();
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.config().default_value = Some(value.into());
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.config().size = size;
        self
    }

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.config().state = Some(state);
        self
    }

    pub fn validation(mut self, validation: Validation) -> Self {
        self.config().validation = validation;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.config().disabled = disabled;
        self
    }

    /// Default true.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.config().clearable = clearable;
        self
    }

    /// Keycaps shown while the field is empty and not loading.
    pub fn shortcut<K: Into<SharedString>>(self, keys: impl IntoIterator<Item = K>) -> Self {
        *self.slots.shortcut.borrow_mut() = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// A spinner after the text; hides the shortcut hint.
    pub fn loading(self, loading: bool) -> Self {
        self.slots.loading.set(loading);
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.config().on_change = Some(Rc::new(listener));
        self
    }

    pub fn on_submit(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.config().on_submit = Some(Rc::new(listener));
        self
    }

    /// The inner text field (after the first render).
    pub fn field(&self) -> Option<&Entity<TextField>> {
        self.field.as_ref()
    }

    pub fn value(&self, cx: &App) -> SharedString {
        match (&self.field, &self.config) {
            (Some(field), _) => field.read(cx).value(),
            (None, Some(config)) => config.default_value.clone().unwrap_or_default(),
            (None, None) => SharedString::default(),
        }
    }

    pub fn is_loading(&self) -> bool {
        self.slots.loading.get()
    }

    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        if self.slots.loading.replace(loading) != loading {
            if let Some(field) = &self.field {
                field.update(cx, |_, cx| cx.notify());
            }
            cx.notify();
        }
    }

    fn build(&mut self, config: Config, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextField> {
        let slots = self.slots.clone();
        let hint = self.slots.clone();
        let spinner_id: ElementId = (config.id.clone(), "hz-search-spinner").into();
        cx.new(move |cx| {
            let mut field = TextField::new(config.id, window, cx)
                .placeholder(config.placeholder)
                .size(config.size)
                .validation(config.validation)
                .disabled(config.disabled)
                .clearable(config.clearable)
                .leading(IconName::Search)
                // An empty slot still takes the well's 8px gap: hide it (`display: none` leaves the flex flow).
                .empty_trailing(move |_, _| {
                    let keys = hint.shortcut.borrow().clone().filter(|_| !hint.loading.get());
                    div().flex_none().when(keys.is_none(), |this| this.hidden()).children(keys.map(Kbd::new))
                })
                .trailing(move |_, cx| {
                    let subtle = cx.theme().color.fg_subtle;
                    let loading = slots.loading.get();
                    div()
                        .flex_none()
                        .when(!loading, |this| this.hidden())
                        .children(loading.then(|| Spinner::new(spinner_id.clone()).size(14.).color(subtle)))
                });
            if let Some(value) = config.default_value {
                field = field.default_value(value);
            }
            if let Some(state) = config.state {
                field = field.state(state);
            }
            if let Some(listener) = config.on_change {
                field = field.on_change(move |value, window, cx| listener(value, window, cx));
            }
            if let Some(listener) = config.on_submit {
                field = field.on_submit(move |value, window, cx| listener(value, window, cx));
            }
            field
        })
    }
}

impl Render for SearchField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(config) = self.config.take() {
            let field = self.build(config, window, cx);
            self.field = Some(field);
        }
        div().flex().flex_col().children(self.field.clone())
    }
}
