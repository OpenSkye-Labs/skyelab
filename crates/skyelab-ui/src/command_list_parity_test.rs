//! Own UI kit, stage 4b (.agent/plans/2026-11-29-own-ui-kit-command-list.md), criterion 1: our command list takes the
//! same room as gpui-component's `Command` with the same content, drawn side by side at the app's 14 px rem.

use super::TextInput;
use super::{CommandGroup, CommandItem, CommandList, CommandListState};
use crate::test_support::reference::snapshots;
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, px,
};
use gpui_component::command as theirs;

fn sel(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

/// One row's content: a named box of the given height, so rows of mixed height test the list's own layout.
fn content(side: &'static str, case: usize, key: &'static str, h: f32) -> AnyElement {
    div()
        .debug_selector(move || sel(format!("{side}-{case}-{key}")).into())
        .h(px(h))
        .w_full()
        .child(key)
        .into_any_element()
}

/// (key, height) of each row in each group; `None` labels draw no heading.
type Groups = &'static [(Option<&'static str>, &'static [(&'static str, f32)])];

const GROUPED: Groups = &[
    (None, &[("page-a", 20.), ("page-b", 36.)]),
    (
        Some("Actions"),
        &[("act-a", 20.), ("act-b", 20.), ("act-c", 28.)],
    ),
    (
        Some("Threads"),
        &[("th-a", 36.), ("th-b", 20.), ("th-c", 20.), ("th-d", 20.)],
    ),
];
const FLAT: Groups = &[(None, &[("f-a", 20.), ("f-b", 20.), ("f-c", 20.)])];

/// A case: its rows, whether it shows the search field (the picker's), loading, an empty slot, a header/footer and a
/// max height.
#[derive(Clone, Copy)]
struct Case {
    groups: Groups,
    search: bool,
    loading: bool,
    chrome: bool,
    max_h: Option<f32>,
}

const CASES: &[(&str, Case)] = &[
    (
        "grouped, header, footer, scrolled max height",
        Case {
            groups: GROUPED,
            search: false,
            loading: false,
            chrome: true,
            max_h: Some(200.),
        },
    ),
    (
        "grouped, default max height",
        Case {
            groups: GROUPED,
            search: false,
            loading: false,
            chrome: false,
            max_h: None,
        },
    ),
    (
        "flat with the search field",
        Case {
            groups: FLAT,
            search: true,
            loading: false,
            chrome: false,
            max_h: None,
        },
    ),
    (
        "empty with an empty slot",
        Case {
            groups: &[],
            search: false,
            loading: false,
            chrome: true,
            max_h: None,
        },
    ),
    (
        "empty with the field, loading",
        Case {
            groups: &[],
            search: true,
            loading: true,
            chrome: true,
            max_h: None,
        },
    ),
    (
        "empty with the field, not loading",
        Case {
            groups: &[],
            search: true,
            loading: false,
            chrome: true,
            max_h: None,
        },
    ),
];

fn chrome(side: &'static str, case: usize, part: &'static str) -> AnyElement {
    div()
        .debug_selector(move || sel(format!("{side}-{case}-{part}")).into())
        .py_2()
        .child(part)
        .into_any_element()
}

struct Pairs {
    theirs: Vec<Entity<theirs::CommandState>>,
    ours: Vec<Entity<CommandListState>>,
    fields: Vec<Entity<TextInput>>,
}

impl Pairs {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut pairs = Pairs {
            theirs: Vec::new(),
            ours: Vec::new(),
            fields: Vec::new(),
        };
        for (_, case) in CASES {
            let state = cx.new(|cx| theirs::CommandState::new(window, cx));
            let field = cx.new(|cx| TextInput::new(window, cx).placeholder("Search files"));
            if case.loading {
                state.update(cx, |s, cx| s.set_loading(true, window, cx));
            }
            pairs.theirs.push(state);
            pairs.ours.push(cx.new(|_| CommandListState::new()));
            pairs.fields.push(field);
        }
        pairs
    }
}

fn their_list(state: &Entity<theirs::CommandState>, n: usize, case: Case) -> AnyElement {
    let mut list = theirs::Command::new(state)
        .filterable(false)
        .searchable(case.search)
        .bordered(false)
        .placeholder("Search files");
    if let Some(h) = case.max_h {
        list = list.max_h(px(h));
    }
    if case.chrome {
        list = list
            .header(move |_, _, _| chrome("theirs", n, "header"))
            .footer(move |_, _, _| chrome("theirs", n, "footer"))
            .empty(move |_, _, _| chrome("theirs", n, "empty"));
    }
    for (label, rows) in case.groups {
        let items = rows.iter().map(move |&(key, h)| {
            theirs::CommandItem::new()
                .label(format!("theirs {n} {key}"))
                .child(move |_, _| content("theirs", n, key, h))
        });
        let group = theirs::CommandGroup::new().items(items);
        list = list.group(match label {
            Some(label) => group.label(*label),
            None => group,
        });
    }
    list.into_any_element()
}

fn our_list(
    state: &Entity<CommandListState>,
    field: &Entity<TextInput>,
    n: usize,
    case: Case,
) -> AnyElement {
    let mut list = CommandList::new(state).loading(case.loading);
    if case.search {
        list = list.search(field);
    }
    if let Some(h) = case.max_h {
        list = list.max_h(px(h));
    }
    if case.chrome {
        list = list
            .header(chrome("ours", n, "header"))
            .footer(chrome("ours", n, "footer"))
            .empty(chrome("ours", n, "empty"));
    }
    for (label, rows) in case.groups {
        let items = rows.iter().map(move |&(key, h)| {
            CommandItem::new(format!("ours {n} {key}"))
                .child(move |_, _| content("ours", n, key, h))
        });
        let group = CommandGroup::new().items(items);
        list = list.group(match label {
            Some(label) => group.label(*label),
            None => group,
        });
    }
    list.into_any_element()
}

impl Render for Pairs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The app's rem, as gpui-component's Root sets it.
        window.set_rem_size(super::theme::Theme::global(cx).font_size);
        let mut col = div().flex().flex_col().items_start();
        for (n, (_, case)) in CASES.iter().enumerate() {
            col = col
                .child(
                    div()
                        .id(("theirs", n))
                        .w(px(560.))
                        .debug_selector(move || sel(format!("theirs-{n}")).into())
                        .child(their_list(&self.theirs[n], n, *case)),
                )
                .child(
                    div()
                        .id(("ours", n))
                        .w(px(560.))
                        .debug_selector(move || sel(format!("ours-{n}")).into())
                        .child(our_list(&self.ours[n], &self.fields[n], n, *case)),
                );
        }
        col
    }
}

/// `inner`'s bounds relative to its case box, `None` when it isn't drawn.
fn rel(vcx: &mut VisualTestContext, side: &str, n: usize, inner: &str) -> Option<Bounds<Pixels>> {
    let outer = vcx.debug_bounds(sel(format!("{side}-{n}")))?;
    let b = vcx.debug_bounds(sel(format!("{side}-{n}-{inner}")))?;
    Some(Bounds::new(b.origin - outer.origin, b.size))
}

/// Each drawn option's bounds relative to the case box, by its key (the label after the side).
fn options(vcx: &mut VisualTestContext, side: &str, n: usize) -> Vec<(String, Bounds<Pixels>)> {
    let outer = vcx
        .debug_bounds(sel(format!("{side}-{n}")))
        .expect("case drawn");
    let prefix = format!("{side} {n} ");
    let mut out: Vec<_> = vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::Role::ListBoxOption) && s.visible())
        .filter_map(|s| {
            let key = s.label()?.strip_prefix(&prefix)?.to_owned();
            let b = s.bounds();
            outer
                .contains(&b.origin)
                .then(|| (key, Bounds::new(b.origin - outer.origin, b.size)))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The text fields drawn in a case box, relative to it.
fn fields(vcx: &mut VisualTestContext, side: &str, n: usize) -> Vec<Bounds<Pixels>> {
    let outer = vcx
        .debug_bounds(sel(format!("{side}-{n}")))
        .expect("case drawn");
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::Role::TextInput) && outer.contains(&s.bounds().origin))
        .map(|s| Bounds::new(s.bounds().origin - outer.origin, s.bounds().size))
        .collect()
}

#[gpui::test]
fn our_list_takes_the_same_room_as_theirs(cx: &mut TestAppContext) {
    super::button_test::setup(cx);
    let (_, vcx) = cx.add_window_view(Pairs::new);
    // Every case on screen: a row drawn off the window reads as not visible.
    vcx.simulate_resize(gpui::size(px(800.), px(3000.)));
    vcx.run_until_parked();
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for (n, (name, case)) in CASES.iter().enumerate() {
        let a = vcx
            .debug_bounds(sel(format!("theirs-{n}")))
            .expect("theirs drawn");
        let b = vcx
            .debug_bounds(sel(format!("ours-{n}")))
            .expect("ours drawn");
        assert_eq!(a.size, b.size, "{name}: the whole list");
        record.check(format!("{name} size"), format!("{:?}", a.size));
        for part in ["header", "footer", "empty"] {
            assert_eq!(
                rel(vcx, "theirs", n, part),
                rel(vcx, "ours", n, part),
                "{name}: {part}"
            );
            record.check(
                format!("{name} {part}"),
                format!("{:?}", rel(vcx, "theirs", n, part)),
            );
        }
        for (_, rows) in case.groups {
            for (key, _) in *rows {
                match (rel(vcx, "theirs", n, key), rel(vcx, "ours", n, key)) {
                    (Some(t), Some(o)) => {
                        assert_eq!(t, o, "{name}: row {key}");
                        record.check(format!("{name} row {key}"), format!("{t:?}"));
                    }
                    // Only one list drew it: then it lies past the visible part, under the list's edge.
                    (Some(only), None) | (None, Some(only)) => {
                        assert!(
                            only.top() >= b.size.height,
                            "{name}: row {key} drawn by one list only"
                        )
                    }
                    (None, None) => {}
                }
            }
        }
        let (theirs, ours) = (options(vcx, "theirs", n), options(vcx, "ours", n));
        assert_eq!(theirs, ours, "{name}: the rows' frames");
        record.check(format!("{name} frames"), format!("{theirs:?}"));
        let (their_fields, our_fields) = (fields(vcx, "theirs", n), fields(vcx, "ours", n));
        assert_eq!(their_fields, our_fields, "{name}: the query field");
        record.check(format!("{name} field"), format!("{their_fields:?}"));
        assert_eq!(
            our_fields.len(),
            usize::from(case.search),
            "{name}: a field only with search"
        );
        assert!(
            case.groups.is_empty() || !ours.is_empty(),
            "{name}: rows drawn"
        );
    }
    record.finish();
}

#[test]
fn the_search_field_glyph_is_the_one_it_drew_before() {
    use gpui::AssetSource as _;
    let ours = super::AppAssets
        .load(&super::SkyeIcon::SearchField.path())
        .expect("load")
        .expect("embedded");
    let before = gpui_kit_assets::Assets
        .load("icons/search.svg")
        .expect("load")
        .expect("in gpui-kit-assets");
    assert_eq!(ours, before);
    // FNV-1a: stable across Rust versions, unlike std's hasher.
    let fnv = before.iter().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    });
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check(
        "icons/search.svg",
        format!("{} bytes, fnv1a {fnv:016x}", before.len()),
    );
    record.finish();
}
