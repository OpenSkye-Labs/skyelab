//! Own UI kit, stage 7d-1c-1 (.agent/plans/2026-11-29-own-ui-kit-markdown-tables.md), criteria 2, 3 and 4: tables
//! draw the same with ours as with the engine at widths between 200 and 700 px (column sizing, the shared width,
//! wrapping inside cells), a hovered body row paints the engine's hover on that row alone (each row of each table has
//! its own id), and an appended cell fades in and settles.

use super::markdown_draw_test::{Frame, Pair, assert_same, frame, mark, rendered, show, window};
use super::markdown_draw_flow_test::{set_width, shapes, sweep_docs};
use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px};
use skyelab_core::markdown::{Block, Document};

/// The drawn corpus documents with a table somewhere (inside HTML and lists too).
fn table_docs() -> Vec<(String, String)> {
    let docs: Vec<_> = super::markdown_draw_test::docs()
        .into_iter()
        .filter(|(_, src)| {
            Document::parse(src, None)
                .walk()
                .any(|b| matches!(b, Block::Table(_)))
        })
        .collect();
    for name in ["tables.md", "fake-table.md", "kitchen-sink.md", "html-nested.md", "html-inline.md"] {
        assert!(docs.iter().any(|(n, _)| n == name), "{name} has a table");
    }
    docs
}

/// Every character of every table document lands where the engine puts it, so columns share the width alike and
/// cells wrap alike.
#[gpui::test]
fn tables_draw_the_same_at_every_width(cx: &mut TestAppContext) {
    sweep_docs(
        cx,
        table_docs(),
        false,
        &[200., 241., 288., 333., 389., 437., 498., 560., 613., 700.],
    );
}

#[gpui::test]
fn tables_draw_the_same_at_every_width_dark(cx: &mut TestAppContext) {
    sweep_docs(cx, table_docs(), true, &[271., 455.]);
}

/// The bounds of the find mark over the first `word` in the rendered text, on whichever engine is on screen.
fn word_at(view: &Entity<Pair>, word: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    let text = rendered(view, cx);
    let at = text.find(word).expect("the word is in the text");
    let plain = frame(cx);
    let range = at..at + word.len();
    mark(view, std::slice::from_ref(&range), |_| gpui::green(), cx);
    let marked = frame(cx);
    let quad = marked
        .0
        .iter()
        .find(|q| !plain.0.contains(q))
        .expect("the mark paints a quad")
        .clone();
    mark(view, &[], |_| gpui::green(), cx);
    // "Bounds { origin: Point { x: 1px (scaled), y: 2px (scaled) }, size: Size { 3px (scaled) × 4px (scaled) } } ...",
    // in device pixels.
    let scale = cx.update(|window, _| window.scale_factor());
    let n: Vec<f32> = quad
        .split("px")
        .take(4)
        .map(|s| {
            s.rsplit(|c: char| c != '.' && c != '-' && !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<f32>().ok())
                .expect("a number")
                / scale
        })
        .collect();
    Bounds::new(point(px(n[0]), px(n[1])), gpui::size(px(n[2]), px(n[3])))
}

fn hover(at: gpui::Point<Pixels>, cx: &mut VisualTestContext) -> Frame {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    frame(cx)
}

/// The quads of `b` that `a` doesn't paint.
fn added(a: &Frame, b: &Frame) -> Vec<String> {
    b.0.iter().filter(|q| !a.0.contains(q)).cloned().collect()
}

/// Hovering a body row paints the engine's hover on that row alone (two tables never share it); the header row keeps
/// its fill.
#[gpui::test]
fn a_hovered_row_paints_the_same(cx: &mut TestAppContext) {
    let src = std::fs::read_to_string(super::markdown_model_test::corpus_dir().join("tables.md"))
        .expect("the corpus file");
    let (view, cx) = window(cx, "", false, 640.);
    set_width(&view, 640., cx);
    let mut frames = Vec::new();
    for ours in [false, true] {
        show(&view, &src, ours, cx);
        let words = ["never share hover", "Second", "rows of two tables", "a much longer left cell", "listed", "quoted"];
        let points: Vec<_> = words.iter().map(|w| word_at(&view, w, cx).center()).collect();
        let away = hover(point(px(1500.), px(1.)), cx);
        let mut seen = Vec::new();
        for (word, at) in words.iter().zip(points) {
            let hovered = hover(at, cx);
            let new = added(&away, &hovered);
            match *word {
                "Second" => assert!(new.is_empty(), "the header row shows no hover: {new:?}"),
                _ => {
                    // The engine paints a row's hover in more than one quad, all of the row's bounds.
                    let rows: std::collections::BTreeSet<&str> =
                        new.iter().map(|q| q.split(" Solid(").next().unwrap_or(q)).collect();
                    assert_eq!(rows.len(), 1, "hovering '{word}' paints one row: {new:?}");
                }
            }
            seen.push(hovered);
        }
        assert_eq!(seen[0], seen[2], "one row, wherever on it");
        frames.push(seen);
    }
    for (theirs, ours) in frames[0].iter().zip(&frames[1]) {
        assert_same("a hovered table", theirs, ours);
    }
}

/// The inline code chips of `frame`, the first quad at each place (the engine paints more than one there), in order:
/// rounded alike at every corner and one line tall (the table frame is taller, the header row rounds only its top).
fn chips(frame: &Frame) -> Vec<&String> {
    let scale = 2.;
    let mut seen = std::collections::HashSet::<&str>::new();
    frame
        .0
        .iter()
        .filter(|q| {
            let corners = q.split("Corners { ").nth(1).unwrap_or("");
            let radii: Vec<&str> = corners.split(", ").map(|c| c.split(": ").nth(1).and_then(|r| r.split("px").next()).unwrap_or("")).take(4).collect();
            let height: f32 = q
                .split(" × ")
                .nth(1)
                .and_then(|h| h.split("px").next())
                .and_then(|h| h.parse().ok())
                .unwrap_or(f32::MAX);
            radii[0] != "0" && radii.iter().all(|r| *r == radii[0]) && height < 30. * scale
        })
        .filter(|q| seen.insert(q.split(" Solid(").next().unwrap_or(q)))
        .collect()
}

/// The fill alpha of a quad.
fn alpha(quad: &str) -> f32 {
    quad.split("a: ")
        .nth(1)
        .and_then(|a| a.split(|c: char| c != '.' && !c.is_ascii_digit()).next())
        .and_then(|a| a.parse().ok())
        .expect("a fill alpha")
}

/// An appended row's inline code cell starts faded and settles while the row before it (a chip too) stays settled, on
/// both engines: cells are fade keys of their own, kept across appends. The fading frames have the same shapes and the
/// settled frames are the same.
#[gpui::test]
fn an_appended_cell_fades_in_and_settles(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (view, cx) = window(cx, "", false, 640.);
    let start = "| Kind | Example |\n|---|---|\n| one | `first` |\n";
    let end = "| two | `code` |\n";
    let (mut settled_frames, mut fading_frames) = (Vec::new(), Vec::new());
    for is_ours in [false, true] {
        let who = if is_ours { "ours" } else { "the engine" };
        show(&view, &format!("{start}{end}"), is_ours, cx);
        let settled = frame(cx);
        let settled_chips: Vec<String> = chips(&settled).into_iter().cloned().collect();
        assert_eq!(settled_chips.len(), 2, "{who}: two chips");
        show(&view, start, is_ours, cx);
        view.update(cx, |v, cx| {
            v.live = true;
            cx.notify();
        });
        let _ = frame(cx);
        super::markdown_draw_stream_test::set_text(&view, &format!("{start}{end}"), cx);
        let fading = frame(cx);
        let fading_chips = chips(&fading);
        assert_eq!(fading_chips.first().map(|c| c.as_str()), Some(settled_chips[0].as_str()), "{who}: the first row stays settled");
        let new_alpha = fading_chips.get(1).map_or(0., |c| alpha(c));
        assert!(new_alpha < alpha(&settled_chips[1]), "{who}: the appended cell starts faded");
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(frame(cx), settled, "{who}: after the fade the frame is the settled one");
        settled_frames.push(settled);
        fading_frames.push(fading);
        view.update(cx, |v, cx| {
            v.live = false;
            cx.notify();
        });
    }
    assert_same("the settled table", &settled_frames[0], &settled_frames[1]);
    super::markdown_draw_test::freeze("the fading table's shapes", &shapes(&fading_frames[0]));
    assert_eq!(shapes(&fading_frames[0]), shapes(&fading_frames[1]), "the fading table's shapes");
}
