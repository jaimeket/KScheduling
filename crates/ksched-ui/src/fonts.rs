//! UI fonts (plan §2.3): Inter for text, Inter SemiBold for titles (family `"semibold"`), and
//! JetBrains Mono for numbers and timecode (egui's monospace family). All SIL OFL 1.1; see
//! `ATTRIBUTION.md`.

use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

const INTER: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// The family for semibold text: `RichText::new(..).family(semibold())`.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Font definitions with the brand fonts first and egui's defaults as fallbacks (symbols,
/// emoji).
pub fn definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    for (name, data) in [
        ("inter", INTER),
        ("inter-semibold", INTER_SEMIBOLD),
        ("jetbrains-mono", JETBRAINS_MONO),
    ] {
        defs.font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let fallbacks = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    defs.families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains-mono".into());
    let mut semi = vec!["inter-semibold".to_string()];
    semi.extend(fallbacks);
    defs.families.insert(semibold(), semi);
    defs
}

/// Installs the brand fonts in `ctx`.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

#[cfg(test)]
mod tests {
    #[test]
    fn families_are_set_up() {
        let d = super::definitions();
        assert_eq!(d.families[&egui::FontFamily::Proportional][0], "inter");
        assert_eq!(
            d.families[&egui::FontFamily::Monospace][0],
            "jetbrains-mono"
        );
        assert_eq!(d.families[&super::semibold()][0], "inter-semibold");
    }
}
