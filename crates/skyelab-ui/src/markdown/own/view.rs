//! The element that shows a [`TextViewState`]: it hands the state this frame's hooks (block parser and renderers,
//! code block and table actions, the link handler, the motion) and draws it in the text color around it.

use super::fade::Motion;
use super::text::LinkFn;
use super::{CodeBlock, MarkdownNode, MarkdownParseContext, TableData, TextViewState};
use crate::TestSupportExt as _;
use gpui::{
    AnyElement, App, ClickEvent, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use skyelab_core::markdown::BlockParser;
use std::sync::Arc;

pub(super) type RenderFn = Arc<dyn Fn(&MarkdownNode, &mut Window, &mut App) -> AnyElement>;
pub(super) type CodeActionsFn = Arc<dyn Fn(&CodeBlock, &mut Window, &mut App) -> AnyElement>;
pub(super) type TableActionsFn = Arc<dyn Fn(&TableData, &mut Window, &mut App) -> AnyElement>;

/// What the view gave the state this frame.
#[derive(Clone, Default)]
pub struct Hooks {
    pub renderers: Vec<(String, RenderFn)>,
    pub code_actions: Option<CodeActionsFn>,
    pub table_actions: Option<TableActionsFn>,
    pub on_link: Option<LinkFn>,
    pub motion: Motion,
    pub selectable: bool,
    /// The text goes on in the view above / below (a streamed reply split into rows): its first block keeps the gap
    /// a block before it would give it, its last block the gap below it, so the parts add up to the whole.
    pub joined: (bool, bool),
}

#[derive(IntoElement)]
pub struct TextView {
    state: Entity<TextViewState>,
    parser: Option<Arc<BlockParser>>,
    motion: Option<Motion>,
    hooks: Hooks,
    aria_label: Option<SharedString>,
    aria_id: Option<SharedString>,
}

impl TextView {
    pub fn new(state: &Entity<TextViewState>) -> Self {
        Self {
            state: state.clone(),
            parser: None,
            motion: None,
            hooks: Hooks::default(),
            aria_label: None,
            aria_id: None,
        }
    }

    /// Names the text for a screen reader; agent-desktop and other clients skip an unnamed document.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// A stable accessibility id for its node (one starting with `MENU_ID_PREFIX` offers AXShowMenu).
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.aria_id = Some(id.into());
        self
    }

    /// Its text joins the window's selection (`ui::selection`).
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.hooks.selectable = selectable;
        self
    }

    /// The text continues from the view above (`above`) or in the one below (`below`): see [`Hooks::joined`].
    pub fn joined(mut self, above: bool, below: bool) -> Self {
        self.hooks.joined = (above, below);
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = Some(motion);
        self
    }

    pub fn markdown_block_parser<F>(mut self, parser: F) -> Self
    where
        F: Fn(&markdown::mdast::Node, &MarkdownParseContext) -> Option<MarkdownNode>
            + Send
            + Sync
            + 'static,
    {
        self.parser = Some(Arc::new(move |node: &markdown::mdast::Node, raw: &str| {
            parser(node, &MarkdownParseContext { raw }).map(|n| n.0)
        }));
        self
    }

    pub fn markdown_block_renderer<F, E>(mut self, name: impl Into<String>, render: F) -> Self
    where
        F: Fn(&MarkdownNode, &mut Window, &mut App) -> E + 'static,
        E: IntoElement,
    {
        self.hooks.renderers.push((
            name.into(),
            Arc::new(move |node, window, cx| render(node, window, cx).into_any_element()),
        ));
        self
    }

    pub fn code_block_actions<F, E>(mut self, actions: F) -> Self
    where
        F: Fn(&CodeBlock, &mut Window, &mut App) -> E + 'static,
        E: IntoElement,
    {
        self.hooks.code_actions = Some(Arc::new(move |block, window, cx| {
            actions(block, window, cx).into_any_element()
        }));
        self
    }

    pub fn table_actions<F, E>(mut self, actions: F) -> Self
    where
        F: Fn(&TableData, &mut Window, &mut App) -> E + 'static,
        E: IntoElement,
    {
        self.hooks.table_actions = Some(Arc::new(move |table, window, cx| {
            actions(table, window, cx).into_any_element()
        }));
        self
    }

    pub fn on_link_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + 'static,
    {
        self.hooks.on_link = Some(Arc::new(handler));
        self
    }
}

impl RenderOnce for TextView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let foreground = window.text_style().color;
        let Self {
            state,
            parser,
            motion,
            mut hooks,
            aria_label,
            aria_id,
        } = self;
        let hooks_selectable = hooks.selectable;
        state.update(cx, |s, cx| {
            hooks.motion = motion.unwrap_or(s.hooks.motion);
            s.set_motion(hooks.motion);
            s.hooks = hooks;
            if let Some(parser) = parser {
                s.set_parser(parser, cx);
            }
        });
        let runs = match window.is_a11y_active() {
            true => Some(state.read(cx).a11y_runs(window.scale_factor())),
            false => {
                state.read(cx).drop_a11y_runs();
                None
            }
        };
        let selectable = hooks_selectable;
        let frame = state.read(cx).frame.clone();
        let weak = state.downgrade();
        let view = div()
            .id(("own-markdown", state.entity_id()))
            .debug_selector(|| "own-markdown".into())
            // A document whose text runs carry the rendered body, as the engine's, so a screen reader reads the text.
            .test_support()
            .role(Role::Document)
            .when_some(aria_label, |d, l| d.aria_label(l))
            .when_some(aria_id, |d, id| d.accessibility_id(id))
            .when_some(runs, |d, runs| {
                d.a11y_synthetic_children(move |builder| runs.push(builder))
            })
            .relative()
            .text_color(foreground)
            .child(state.clone());
        if !selectable {
            return view.into_any_element();
        }
        super::select::Register {
            id: ("own-markdown-selection", state.entity_id()).into(),
            frame,
            copy: std::rc::Rc::new(move |metas, customs| {
                super::copy::copy_fn(weak.clone(), metas, customs)
            }),
            child: view.into_any_element(),
        }
        .into_any_element()
    }
}
