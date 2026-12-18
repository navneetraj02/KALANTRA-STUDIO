//! Integration check for all 16 Kalantra Studio pages and Black + Royal Blue + Gold theme tokens.

use filmcraft_ui_egui::appearance::kalantra_palette as pal;
use filmcraft_ui_egui::panels::kalantra::{KalantraPage, switch_page};

use crate::support::{Drive, Launch, driver};

driver!(Driver);

#[test]
fn all_16_kalantra_pages_switch_and_render_cleanly() {
    let mut d = Driver::demo();
    d.frames(2);
    for page in KalantraPage::ALL {
        switch_page(d.app(), page);
        d.frames(2);
        assert_eq!(d.app().ui.kalantra.page, page);
    }
}

#[test]
fn kalantra_palette_has_obsidian_royal_blue_and_gold_tokens() {
    assert!(pal::OBSIDIAN_BG.r() < 15 && pal::OBSIDIAN_BG.b() < 15);
    assert!(pal::ROYAL_BLUE.b() > pal::ROYAL_BLUE.r());
    assert!(pal::GOLD.r() > 180 && pal::GOLD.g() > 150 && pal::GOLD.b() < 100);
}
