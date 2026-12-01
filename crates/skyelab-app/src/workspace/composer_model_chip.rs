//! The control row's model chip (#198). A name cut to "Op…" says nothing (the stub rule, docs/gpui/fitting-names.md),
//! so the chip gives way as T3's `ProviderModelPicker` does: the provider's logo goes before the name is cut, and with
//! no room for the whole name the chip shows the logo alone, with the name in its tooltip and accessible name. Its room
//! is its slot's: a zero-basis `flex_1` box after the row's fixed controls, so what the chip draws never changes it.

use super::thread::ThreadView;
use crate::ui::{self, Button, Size, SkyeIcon, h_flex};
use gpui::{AnyElement, Context, Pixels, prelude::*, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Form {
    /// The logo, the name and the caret.
    Whole,
    /// The name and the caret (T3 hides the icon first).
    NoLogo,
    /// The logo and the caret: the name is in the tooltip and the accessible name.
    LogoOnly,
}

/// The chip's own width around its name: the small button's padding (`pad_x` less its 1 px border) and border each
/// side, then a gap and the caret (2 px under the icon size).
fn chrome() -> Pixels {
    let s = Size::Sm;
    s.pad_x() * 2. + s.gap() + s.icon() - px(2.)
}

/// The form a chip whose name is `name` wide takes in `room` (0: not measured yet, drawn whole).
pub(in crate::workspace) fn form(room: Pixels, name: Pixels) -> Form {
    let logo = Size::Sm.icon() + Size::Sm.gap();
    if room <= px(0.) || room >= chrome() + logo + name {
        Form::Whole
    } else if room >= chrome() + name {
        Form::NoLogo
    } else {
        Form::LogoOnly
    }
}

impl ThreadView {
    /// The model chip in its slot. `chip` is its label; the tooltip says whether it is the account's default.
    pub(in crate::workspace) fn render_model_chip(
        &self,
        chip: String,
        account_default: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The name as the button draws it: small text, medium weight; +1 px for rounding (docs/gpui/fitting.md).
        let name = {
            let mut style = window.text_style();
            style.font_weight = gpui::FontWeight::MEDIUM;
            let size = Size::Sm.text().to_pixels(window.rem_size());
            let run = style.to_run(chip.len());
            window
                .text_system()
                .shape_line(chip.clone().into(), size, &[run], None)
                .width
                + px(1.)
        };
        let room = self.composer.chip_room.clone();
        let shown = form(room.get(), name);
        let (view, owned) = (cx.entity_id(), self.owned_by(window));
        // The slot's width, read by the next frame; only the owner window measures (two widths would fight).
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                if !owned {
                    return;
                }
                room.set(bounds.size.width);
                if form(bounds.size.width, name) != shown {
                    // Deferred: a notify sent mid-draw can be lost (docs/gpui/fitting.md).
                    cx.defer(move |cx| cx.notify(view));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let logo = match self.composer_account() {
            Some(a) => ui::provider_logo(a.provider, px(14.), cx).into_any_element(),
            None => ui::Icon::new(SkyeIcon::Model)
                .size(Size::Sm.icon())
                .into_any_element(),
        };
        let button = Button::new("model-picker")
            .ghost()
            .small()
            // A kit button never shrinks unless asked: it must stay inside its slot, never draw over the mode chip.
            .flex_shrink(1.)
            .min_w_0()
            .accessibility_label(format!("Model: {chip}"))
            .accessibility_expanded(self.composer.picker.is_some())
            .when(shown != Form::NoLogo, |b| b.child(logo))
            .when(shown != Form::LogoOnly, |b| {
                b.child(
                    ui::shown_text::label("model-name", chip.clone())
                        .min_w_0()
                        .text_ellipsis(),
                )
            })
            .dropdown_caret(true)
            .tooltip(match (shown, account_default) {
                (Form::LogoOnly, true) => format!("{chip}: account default model"),
                (Form::LogoOnly, false) => format!("{chip}: model and effort"),
                (_, true) => "Account default model".into(),
                (_, false) => "Model and effort".into(),
            })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_picker(window, cx)));
        h_flex()
            .relative()
            .flex_1()
            .min_w_0()
            .justify_end()
            .child(measure)
            .child(button)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_goes_before_the_name_is_cut_and_a_cut_name_is_never_drawn() {
        let name = px(50.);
        let whole = chrome() + px(20.) + name;
        assert_eq!(form(px(0.), name), Form::Whole, "unmeasured: whole");
        assert_eq!(form(whole, name), Form::Whole);
        assert_eq!(
            form(whole - px(1.), name),
            Form::NoLogo,
            "short of the logo's room: the name stays whole"
        );
        assert_eq!(form(chrome() + name, name), Form::NoLogo);
        assert_eq!(
            form(chrome() + name - px(1.), name),
            Form::LogoOnly,
            "short of the name: the logo alone (#198)"
        );
    }
}
