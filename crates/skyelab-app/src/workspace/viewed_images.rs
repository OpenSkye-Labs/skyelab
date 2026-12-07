//! T3's "viewed images" row: the images the agent read with a tool, as thumbnails under its run of work, each opening
//! in the image viewer. Only files in the thread's own folder, read off the draw and through the image limits (#240).

use super::image_viewer::Sent;
use super::thread_items::{ItemsView, tool_path};
use super::thread_model::{Item, Items};
use crate::ui;
use crate::ui::image_limits::Refused;
use gpui::{AnyElement, App, Context, Global, Image, SharedString, div, prelude::*};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// What a read image draws as: the image, or why it won't.
type Shown = Result<Arc<Image>, Refused>;

/// Read images by (thread folder, the Read call's id): each call shows the file as it was when first drawn, so an
/// image the agent takes again shows anew. `None` while one loads; `Some(None)` for a file that isn't shown (outside
/// the folder, gone, not an image).
#[derive(Default)]
struct Loaded(HashMap<(PathBuf, String), Option<Option<Shown>>>);

/// The most images kept; past it all go (and GPUI drops their pixels), and the strips on screen read theirs again.
const KEEP: usize = 64;
impl Global for Loaded {}

/// Whether row `ix` belongs to a run of work (tool calls and the thinking between them).
fn work(item: &Item) -> bool {
    matches!(item, Item::Tool(_) | Item::Thinking { .. })
}

/// The image files a run of work read, in order, once each, when row `ix` is that run's last tool call: finished
/// `Read` calls (Claude's, Cursor's) of an image path. Empty for any other row.
pub(super) fn paths(items: &Items, ix: usize) -> Vec<(String, String)> {
    let last = (ix + 1..items.len())
        .take_while(|&j| work(&items[j]))
        .all(|j| !matches!(items[j], Item::Tool(_)));
    if !matches!(items[ix], Item::Tool(_)) || !last {
        return Vec::new();
    }
    let start = (0..ix)
        .rev()
        .take_while(|&j| work(&items[j]))
        .last()
        .unwrap_or(ix);
    let mut seen: Vec<(String, String)> = Vec::new();
    for item in (start..=ix).map(|j| &items[j]) {
        let Item::Tool(t) = item else { continue };
        let Some(path) =
            tool_path(t).filter(|_| t.name == "Read" && t.result.is_some() && !t.is_error)
        else {
            continue;
        };
        let ext = Path::new(&path)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        // Read again in the same run: its place stays, the newest read shows.
        if ext.is_some_and(|e| IMAGES.contains(&e.as_str())) {
            match seen.iter_mut().find(|(_, p)| *p == path) {
                Some(at) => at.0 = t.id.clone(),
                None => seen.push((t.id.clone(), path)),
            }
        }
    }
    seen
}

/// The thumbnails under row `ix` when it ends a run of work that read images; `None` otherwise or on a thread with
/// no local folder. An image not yet read starts loading and the row draws again when it is in.
pub(super) fn strip<V: ItemsView>(this: &V, ix: usize, cx: &mut Context<V>) -> Option<AnyElement> {
    let root = this.files_root()?.to_path_buf();
    let paths = paths(this.items(), ix);
    if paths.is_empty() {
        return None;
    }
    let mut shown: Sent = Vec::new();
    for (id, path) in paths {
        let full = PathBuf::from(&path);
        let key = (root.clone(), id);
        match cx.default_global::<Loaded>().0.get(&key) {
            Some(Some(Some(image))) => {
                let name = full
                    .file_name()
                    .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                shown.push((SharedString::from(name), image.clone()));
            }
            Some(_) => {}
            None => load(key, full, cx),
        }
    }
    if shown.is_empty() {
        return None;
    }
    let key = this.items().key(ix);
    Some(
        div()
            .w_full()
            .flex()
            .justify_center()
            .px_6()
            .child(
                div()
                    .debug_selector(|| "viewed-images".into())
                    .w_full()
                    .max_w(ui::CHAT_MAX_W)
                    .py_1()
                    .child(super::image_viewer::thumbnails(key, &shown, cx)),
            )
            .into_any_element(),
    )
}

/// Reads `full` (only when inside `root`, the thread's folder) off the draw, then draws the row again.
fn load<V: ItemsView>(key: (PathBuf, String), full: PathBuf, cx: &mut Context<V>) {
    if cx.default_global::<Loaded>().0.len() >= KEEP {
        let gone = std::mem::take(&mut cx.default_global::<Loaded>().0);
        for image in gone.into_values().flatten().flatten().flatten() {
            image.remove_asset(cx);
        }
    }
    let root = key.0.clone();
    cx.default_global::<Loaded>().0.insert(key.clone(), None);
    cx.spawn(async move |this, cx| {
        let path = full;
        let image = cx
            .background_spawn(async move {
                use skyelab_core::files::{Preview, read_preview};
                match read_preview(&root, &path).ok()? {
                    Preview::Image(file) => {
                        Some(super::files::preview_image(&file).map_err(|e| refused(&e)))
                    }
                    Preview::TooLarge(_) => Some(Err(Refused::TooLarge(None))),
                    _ => None,
                }
            })
            .await;
        let _ = cx.update(|cx: &mut App| cx.default_global::<Loaded>().0.insert(key, Some(image)));
        let _ = this.update(cx, |_, cx| cx.notify());
    })
    .detach(); // one bounded file read; the view is held weakly
}

/// A decode the preview refused, as the tile says it (`preview_image` says "too large" for the image limits).
fn refused(e: &anyhow::Error) -> Refused {
    match e.to_string().contains("too large") {
        true => Refused::TooLarge(None),
        false => Refused::Unreadable,
    }
}
