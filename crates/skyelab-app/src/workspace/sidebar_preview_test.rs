//! A search snippet's marks draw even where the two-line clamp cuts the text, in multibyte text.

use super::panels::sidebar_preview::preview;
use crate::ui;
use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px};

struct Row(String, Vec<std::ops::Range<usize>>);

impl Render for Row {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = ui::ActiveTheme::theme(&**cx).clone();
        div()
            .w(px(120.))
            .child(preview(self.0.clone().into(), self.1.clone(), theme.muted_foreground, &theme))
    }
}

#[gpui::test]
fn marks_past_the_clamp_draw(cx: &mut TestAppContext) {
    super::markdown_draw_test::window(cx, "", false, 640.);
    let text = format!("{}zebré{}", "é ".repeat(60), " 🦓".repeat(40));
    let at = text.find("zebré").expect("in it");
    let end = text.len();
    let marks = vec![0..2, at..at + "zebré".len(), end - "🦓".len()..end];
    let (_, vcx) = cx.add_window_view(|_, _| Row(text, marks));
    vcx.run_until_parked();
}
