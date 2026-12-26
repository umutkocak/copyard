//! Pictures of the page for bringing clips in and taking them along.

use std::path::{Path, PathBuf};

use copyard_core::exchange::{App::*, End, Error, Exported, Skipped};
use gpui::Context;

use super::Scene;
use crate::{
    request::SettingsPage,
    settings::{ExchangePage, SettingsWindow},
};

type Change = fn(&mut ExchangePage, &mut Context<ExchangePage>);

/// The page after `$change`.
macro_rules! scene {
    ($name:literal, $size:expr, $change:expr) => {
        Scene {
            name: $name,
            size: $size,
            settings: |_| {},
            prepare: |settings, window, cx| {
                const CHANGE: Change = $change;
                settings.demo_page(SettingsPage::Import, window, cx);
                settings.demo_exchange(CHANGE, cx);
            },
        }
    };
}

const NORMAL: (f32, f32) = (880., 640.);
const SMALLEST: (f32, f32) = (720., 480.);

const SKIPPED: Skipped = Skipped { empty: 0, type_off: 0, too_large: 5, secret: 8, broken: 3 };

pub fn scenes() -> Vec<Scene<SettingsWindow>> {
    vec![
        scene!("settings-exchange", NORMAL, |page, cx| {
            page.demo(|demo| demo.found(&[(Ditto, 4_210, 12, 1), (WindowsHistory, 25, 0, 0)]), cx);
        }),
        scene!("settings-exchange-looking", NORMAL, |_, _| {}),
        scene!("settings-exchange-none", NORMAL, |page, cx| page.demo(|demo| demo.found(&[]), cx)),
        scene!("settings-exchange-running", NORMAL, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[(Ditto, 4_210, 12, 1), (EcoPaste, 312, 3, 40)]);
                    demo.importing("Ditto", 1_400, 4_210);
                },
                cx,
            );
        }),
        scene!("settings-exchange-done", NORMAL, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[(Ditto, 4_210, 12, 1), (EcoPaste, 312, 3, 40)]);
                    demo.imported("Ditto", 4_182, 12, SKIPPED, End::Finished);
                },
                cx,
            );
        }),
        scene!("settings-exchange-stopped", NORMAL, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[(Ditto, 4_210, 12, 1)]);
                    demo.imported("Holiday notes", 126, 0, Skipped::default(), End::Stopped);
                    demo.exporting(1_100, 2_310);
                },
                cx,
            );
        }),
        scene!("settings-exchange-failed", NORMAL, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[]);
                    demo.import_failed("letters.docx", Error::Unknown(PathBuf::new()));
                    demo.exported(Err(Error::Stopped));
                },
                cx,
            );
        }),
        scene!("settings-exchange-saved", NORMAL, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[(Ditto, 4_210, 12, 1)]);
                    let exported =
                        Exported { clips: 4_233, folders: 16, secrets: 3, broken: 0, bytes: 17 << 20 };
                    demo.exported(Ok(exported));
                },
                cx,
            );
            page.demo_earlier(cx);
        }),
        scene!("settings-exchange-remove", NORMAL, |page, cx| {
            page.demo(|demo| demo.found(&[(Ditto, 4_210, 12, 1)]), cx);
            page.demo_earlier(cx);
            page.ask(Some(copyard_core::ImportId(2)), cx);
            page.demo_secrets(cx);
        }),
        scene!("settings-exchange-small", SMALLEST, |page, cx| {
            page.demo(
                |demo| {
                    demo.found(&[(WindowsHistory, 25, 0, 0)]);
                    demo.imported(
                        "a file with a rather long name from the old computer.zip",
                        4_182,
                        12,
                        SKIPPED,
                        End::Finished,
                    );
                },
                cx,
            );
        }),
        Scene {
            name: "settings-exchange-work",
            size: NORMAL,
            settings: |_| {},
            prepare: |settings, window, cx| {
                settings.demo_page(SettingsPage::Import, window, cx);
                let notes = super::scratch().join("notes");
                if let Err(error) = write_notes(&notes) {
                    eprintln!("no notes to bring in: {error}");
                }
                settings.demo_exchange(|page, cx| page.demo_work(&notes, cx), cx);
                settings.demo_wait_for_work();
            },
        },
        Scene {
            // There is no such file, so the button says "Try again" and still has the focus.
            name: "settings-exchange-again",
            size: NORMAL,
            settings: |_| {},
            prepare: |settings, window, cx| {
                settings.demo_page(SettingsPage::Import, window, cx);
                settings
                    .demo_exchange(|page, cx| page.demo(|demo| demo.found(&[(Ditto, 4_210, 12, 1)]), cx), cx);
                settings.demo_keys("tab enter", window, cx);
            },
        },
        Scene {
            name: "settings-exchange-keyboard",
            size: NORMAL,
            settings: |_| {},
            prepare: |settings, window, cx| {
                settings.demo_page(SettingsPage::Import, window, cx);
                settings
                    .demo_exchange(|page, cx| page.demo(|demo| demo.found(&[(Ditto, 4_210, 12, 1)]), cx), cx);
                settings.demo_keys("tab", window, cx);
            },
        },
    ]
}

/// A folder with invented texts, one of them empty and one of them twice.
fn write_notes(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join("Trips"))?;
    for number in 0..600 {
        std::fs::write(folder.join(format!("note {number}.txt")), format!("Note number {number}"))?;
    }
    std::fs::write(folder.join("empty.txt"), "")?;
    std::fs::write(folder.join("Trips/again.txt"), "Note number 7")
}
