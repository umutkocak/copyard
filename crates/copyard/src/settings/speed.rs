//! How fast Copyard is on this computer. One second is a band of denim, and every opening of the
//! panel is a stitch on it, as long as it took.

use std::time::Duration;

use copyard_core::{
    lang::{hundredths, tenths},
    t, time,
};
use copyard_platform::memory;
use gpui::{
    Div, FontWeight, ParentElement, Role, Styled, div, linear_color_stop, linear_gradient, prelude::*, px,
    relative, rgb,
};

use super::page::{Section, Setting, fact, help};
use crate::{
    model::speed::Openings,
    theme::Theme,
    ui::{Tooltip, column, row},
};

const BAND: Duration = Duration::from_secs(1);

/// Between two stitches. It is taken off their length, so the band stays true to scale.
const GAP: f32 = 2.;

pub fn section(openings: &Openings, theme: &Theme) -> Section {
    let mut opening = Setting::new(t!("Opening the panel")).below(Some(band(openings, theme)));
    if let Some(usual) = openings.usual() {
        opening = opening
            .help(t!("The usual time from the shortcut until the window is there."))
            .control(fact(short(usual), theme).text_size(px(18.)).font_weight(FontWeight::SEMIBOLD));
    }
    let memory = memory::usage().private_resident;
    Section::new(t!("Speed on this computer")).line(opening).lines((memory > 0).then(|| {
        Setting::new(t!("Memory"))
            .help(t!("What Copyard uses right now, with this window open."))
            .control(fact(time::bytes(memory), theme))
    }))
}

fn band(openings: &Openings, theme: &Theme) -> Div {
    let shown: Vec<Duration> = openings.within(BAND).collect();
    let together: Duration = shown.iter().sum();
    let seconds = hundredths(together.as_secs_f64());
    let words = match shown.len() {
        0 => t!("Every time you open it adds a stitch, as long as it took.").to_owned(),
        1 => t!("The last time, as a stitch: {seconds} s", seconds),
        count => t!("The last {count} times, one stitch each: {seconds} s", count, seconds),
    };
    let stitches = shown.into_iter().enumerate().map(|(index, took)| {
        let length = (took.as_secs_f32() / BAND.as_secs_f32()).min(1.);
        row()
            .id(("opening", index))
            .flex_none()
            .h_full()
            .w(relative(length))
            .pr(px(GAP))
            .tooltip(Tooltip::build(short(took), ""))
            .child(div().w_full().min_w(px(1.)).h(px(3.)).rounded_full().bg(rgb(0xFFC04D)))
    });
    let denim =
        linear_gradient(180., linear_color_stop(rgb(0x4A7FEE), 0.), linear_color_stop(rgb(0x2145AC), 1.));
    column()
        .pt(px(8.))
        .pb(px(4.))
        .gap(px(5.))
        .child(
            row()
                .id("second")
                .role(Role::Image)
                .aria_label(words.clone())
                .h(px(26.))
                .px(px(10.))
                .rounded(px(7.))
                .bg(denim)
                .child(row().flex_1().h_full().children(stitches)),
        )
        .child(row().justify_between().child(help(words, theme)).child(help(t!("1 second"), theme)))
}

/// "8.4 ms", "11 ms" or "1.2 s".
fn short(took: Duration) -> String {
    let milliseconds = took.as_secs_f64() * 1000.;
    match milliseconds {
        ..9.95 => t!("{number} ms", number = tenths(milliseconds)),
        ..999.5 => t!("{number} ms", number = format!("{milliseconds:.0}")),
        _ => t!("{number} s", number = tenths(took.as_secs_f64())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_short() {
        let short = |microseconds| short(Duration::from_micros(microseconds));
        assert_eq!(short(8_430), "8.4 ms");
        assert_eq!(short(9_960), "10 ms");
        assert_eq!(short(11_480), "11 ms");
        assert_eq!(short(999_400), "999 ms");
        assert_eq!(short(1_240_000), "1.2 s");
    }
}
