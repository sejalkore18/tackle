use eframe::egui::{self, Color32, Id, RichText, Stroke};
use serde::{Deserialize, Serialize};
use tackle::storage::Repository;

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    // Retired saved choices still load; only supported themes are serialized/offered.
    #[serde(alias = "light", alias = "violet")]
    Dark,
    // Keep the saved identifier distinct from the retired pale theme named "light".
    #[serde(rename = "sejal")]
    Light,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub subtle: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub primary: Color32,
    pub well: Color32,
    pub modal: Color32,
    pub recessed: Color32,
    pub track: Color32,
    pub hover: Color32,
    pub card_hover: Color32,
    pub inline_error: Color32,
    pub card_shadow: [u8; 2],
    pub popup_shadow: u8,
    pub modal_shadow: u8,
    pub project_shadow: u8,
    pub hover_border: Color32,
    pub active: Color32,
    pub selection: Color32,
    pub primary_hover: Color32,
    pub primary_pressed: Color32,
    pub error_bg: Color32,
    pub danger: Color32,
    pub urgent: Color32,
    pub high: Color32,
    pub categories: [Color32; 6],
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Theme {
    pub fn palette(self) -> Palette {
        match self {
            // Ultraviolet ink: violet-tinted blacks, lilac neutrals, and one ultraviolet action.
            Self::Dark => Palette {
                bg: rgb(11, 10, 16),
                sidebar: rgb(8, 7, 12),
                card: rgb(20, 18, 28),
                border: rgb(34, 31, 45),
                text: rgb(238, 235, 246),
                muted: rgb(163, 159, 183),
                subtle: rgb(130, 125, 154),
                accent: rgb(167, 150, 255),
                on_accent: rgb(14, 12, 22),
                primary: rgb(109, 78, 245),
                well: rgb(14, 13, 20),
                modal: rgb(16, 15, 22),
                recessed: rgb(7, 6, 10),
                track: rgb(6, 5, 9),
                hover: rgb(27, 25, 37),
                card_hover: rgb(24, 22, 33),
                inline_error: rgb(255, 128, 128),
                card_shadow: [110, 170],
                popup_shadow: 120,
                modal_shadow: 150,
                project_shadow: 40,
                hover_border: rgb(77, 68, 114),
                active: rgb(36, 31, 51),
                selection: rgb(58, 47, 102),
                primary_hover: rgb(114, 84, 246),
                primary_pressed: rgb(93, 63, 224),
                error_bg: rgb(69, 35, 44),
                danger: rgb(232, 112, 127),
                urgent: rgb(242, 115, 123),
                high: rgb(245, 163, 59),
                categories: [
                    rgb(167, 150, 255),
                    rgb(61, 217, 160),
                    rgb(245, 189, 74),
                    rgb(75, 200, 238),
                    rgb(255, 112, 151),
                    rgb(202, 198, 216),
                ],
            },
            Self::Light => Palette {
                bg: rgb(17, 19, 26),
                sidebar: rgb(15, 17, 23),
                card: rgb(27, 31, 43),
                border: rgb(46, 52, 67),
                text: rgb(241, 245, 249),
                muted: rgb(186, 198, 216),
                subtle: rgb(158, 173, 196),
                accent: rgb(152, 161, 255),
                on_accent: rgb(17, 19, 26),
                primary: rgb(99, 95, 216),
                well: rgb(21, 24, 34),
                modal: rgb(24, 27, 37),
                recessed: rgb(16, 18, 25),
                track: rgb(15, 17, 24),
                hover: rgb(35, 40, 55),
                card_hover: rgb(32, 37, 52),
                hover_border: rgb(86, 80, 122),
                active: rgb(43, 47, 67),
                selection: rgb(59, 54, 88),
                primary_hover: rgb(108, 103, 224),
                primary_pressed: rgb(87, 83, 199),
                error_bg: rgb(68, 37, 42),
                danger: rgb(225, 115, 130),
                urgent: rgb(237, 120, 125),
                high: rgb(245, 158, 11),
                categories: [
                    rgb(152, 161, 255),
                    rgb(45, 212, 155),
                    rgb(251, 191, 36),
                    rgb(34, 211, 238),
                    rgb(251, 113, 133),
                    rgb(196, 197, 207),
                ],
                ..Self::Dark.palette()
            },
        }
    }
}

pub fn current(ctx: &egui::Context) -> Theme {
    ctx.data(|data| data.get_temp::<Theme>(Id::new("appearance_theme")))
        .unwrap_or_default()
}

pub fn palette(ctx: &egui::Context) -> Palette {
    current(ctx).palette()
}

pub fn apply(ctx: &egui::Context, theme: Theme) {
    let initialized = ctx.data(|data| data.get_temp::<Theme>(Id::new("appearance_theme")));
    if initialized == Some(theme) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(Id::new("appearance_theme"), theme));
    let colors = theme.palette();
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.override_text_color = Some(colors.text);
    style.visuals.panel_fill = colors.bg;
    style.visuals.window_fill = colors.sidebar;
    style.visuals.extreme_bg_color = colors.bg;
    style.visuals.faint_bg_color = colors.card;
    style.visuals.error_fg_color = colors.inline_error;
    style.visuals.hyperlink_color = colors.accent;
    style.visuals.selection.bg_fill = colors.selection;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, colors.border);
    style.visuals.widgets.noninteractive.fg_stroke.color = colors.muted;
    for state in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        state.corner_radius = egui::CornerRadius::same(7);
    }
    style.visuals.widgets.inactive.fg_stroke.color = colors.muted;
    style.visuals.widgets.inactive.bg_fill = colors.card;
    style.visuals.widgets.inactive.weak_bg_fill = colors.card;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, colors.border);
    style.visuals.widgets.hovered.bg_fill = colors.hover;
    style.visuals.widgets.hovered.weak_bg_fill = colors.hover;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, colors.hover_border);
    style.visuals.widgets.active.bg_fill = colors.active;
    style.visuals.widgets.active.weak_bg_fill = colors.active;
    // Pin the explicit choice so an OS appearance change cannot select an unconfigured style.
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style(style);
    ctx.request_repaint();
}

#[derive(Default)]
pub struct Appearance {
    pub selected: Theme,
    blocked: bool,
}

#[derive(Serialize, Deserialize)]
struct Preference {
    version: u32,
    theme: Theme,
}

impl Appearance {
    pub fn load(repo: &Repository) -> (Self, Option<String>) {
        let result = repo
            .load_appearance::<Preference>()
            .and_then(|saved| match saved {
                Some(saved) if saved.version != 1 => {
                    Err("Unsupported appearance version. The file has been preserved.".into())
                }
                Some(saved) => Ok(saved.theme),
                None => Ok(Theme::default()),
            });
        match result {
            Ok(selected) => (
                Self {
                    selected,
                    blocked: false,
                },
                None,
            ),
            Err(error) => (
                Self {
                    blocked: true,
                    ..Self::default()
                },
                Some(error),
            ),
        }
    }

    pub fn set(&mut self, repo: &Repository, selected: Theme) -> Result<(), String> {
        if self.blocked {
            return Err("Appearance could not be loaded. Its saved file has been preserved; resolve the file error and restart before changing themes.".into());
        }
        if self.selected == selected {
            return Ok(());
        }
        repo.save_appearance(&Preference {
            version: 1,
            theme: selected,
        })?;
        self.selected = selected;
        Ok(())
    }
}

pub const PICKER_WIDTH: f32 = 148.0;

pub fn picker(ui: &mut egui::Ui) -> Option<Theme> {
    let selected = current(ui.ctx());
    let mut action = None;
    ui.allocate_ui_with_layout(
        egui::vec2(PICKER_WIDTH, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (theme, label, id) in [
                (Theme::Dark, "Dark", "Dark"),
                (Theme::Light, "Bluelight", "Sejal"),
            ] {
                let colors = theme.palette();
                let response = ui
                    .push_id(("appearance", id), |ui| {
                        ui.add(
                            egui::Button::new(RichText::new(label).color(colors.text))
                                .fill(colors.bg)
                                .stroke(Stroke::new(
                                    if selected == theme { 1.5_f32 } else { 1.0_f32 },
                                    if selected == theme {
                                        palette(ui.ctx()).accent
                                    } else {
                                        palette(ui.ctx()).border
                                    },
                                ))
                                .min_size(egui::vec2(70.0, 30.0)),
                        )
                    })
                    .inner;
                ui.interact(
                    response.rect,
                    Id::new(("appearance_theme", id)),
                    egui::Sense::hover(),
                );
                crate::keyboard::focus(ui, &response);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::RadioButton,
                        true,
                        selected == theme,
                        label,
                    )
                });
                if response.clicked() {
                    action = Some(theme);
                }
            }
        },
    );
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_and_unsupported_appearance_files_are_preserved() {
        for (name, bytes) in [
            ("malformed", "{invalid"),
            ("future_version", r#"{"version":2,"theme":"dark"}"#),
            ("unknown_theme", r#"{"version":1,"theme":"future"}"#),
        ] {
            let dir = std::env::temp_dir()
                .join(format!("tackle-appearance-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repository::new(dir.join("workspace.json"));
            let path = dir.join("appearance.json");
            std::fs::write(&path, bytes).unwrap();
            let (mut appearance, error) = Appearance::load(&repo);
            assert!(error.is_some());
            assert!(appearance.set(&repo, Theme::Light).is_err());
            assert_eq!(std::fs::read_to_string(path).unwrap(), bytes);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn themes_are_isolated_between_egui_contexts() {
        let dark = egui::Context::default();
        let light = egui::Context::default();
        apply(&dark, Theme::Dark);
        apply(&light, Theme::Light);
        assert!(current(&dark) == Theme::Dark);
        assert!(current(&light) == Theme::Light);
        assert_eq!(dark.style().visuals.panel_fill, rgb(11, 10, 16));
        let light_style = light.style();
        assert_eq!(light_style.visuals.panel_fill, rgb(17, 19, 26));
        assert_eq!(light_style.visuals.selection.bg_fill, rgb(59, 54, 88));
        assert_eq!(light_style.visuals.hyperlink_color, rgb(152, 161, 255));
        assert_eq!(dark.theme(), egui::Theme::Dark);
        assert_eq!(light.theme(), egui::Theme::Dark);
    }

    #[test]
    fn retired_saved_choices_load_as_dark_without_rewriting_the_file() {
        for retired in ["light", "violet"] {
            let dir = std::env::temp_dir().join(format!(
                "tackle-retired-theme-{}-{retired}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Repository::new(dir.join("workspace.json"));
            let path = dir.join("appearance.json");
            let original = format!(r#"{{"version":1,"theme":"{retired}"}}"#);
            std::fs::write(&path, &original).unwrap();
            let (mut appearance, error) = Appearance::load(&repo);
            assert!(error.is_none());
            assert!(appearance.selected == Theme::Dark);
            appearance.set(&repo, Theme::Dark).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
            appearance.set(&repo, Theme::Light).unwrap();
            let saved: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(saved["theme"], "sejal");
            let (restored, error) = Appearance::load(&repo);
            assert!(error.is_none());
            assert!(restored.selected == Theme::Light);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    fn luminance(color: Color32) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    fn contrast(foreground: Color32, background: Color32) -> f64 {
        let a = luminance(foreground);
        let b = luminance(background);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn assert_readable_palette(colors: Palette) {
        let surfaces = [
            colors.bg,
            colors.sidebar,
            colors.card,
            colors.well,
            colors.modal,
            colors.recessed,
            colors.hover,
            colors.card_hover,
            colors.active,
            colors.selection,
            crate::design::mix(colors.card, colors.accent, 0.18),
        ];
        for foreground in [colors.text, colors.muted, colors.subtle, colors.accent] {
            for background in surfaces {
                assert!(
                    contrast(foreground, background) >= 4.5,
                    "Text contrast {:.2}:1 for {foreground:?} on {background:?}",
                    contrast(foreground, background)
                );
            }
        }
        for background in [colors.primary, colors.primary_hover, colors.primary_pressed] {
            assert!(contrast(Color32::WHITE, background) >= 4.5);
        }
        for color in
            colors
                .categories
                .into_iter()
                .chain([colors.danger, colors.urgent, colors.high])
        {
            assert!(contrast(color, colors.card) >= 4.5);
            let chip_bg = crate::design::mix(colors.card, color, 0.10);
            let chip_text = crate::design::mix(color, colors.text, 0.20);
            assert!(contrast(chip_text, chip_bg) >= 4.5);
        }
        assert!(contrast(colors.inline_error, colors.error_bg) >= 4.5);
        assert!(contrast(colors.on_accent, colors.accent) >= 3.0);
    }

    #[test]
    fn light_uses_lighter_surfaces_and_readable_text() {
        let colors = Theme::Light.palette();
        let dark = Theme::Dark.palette();
        assert_readable_palette(colors);
        for (surface, original) in [
            (colors.bg, dark.bg),
            (colors.sidebar, dark.sidebar),
            (colors.well, dark.well),
            (colors.card, dark.card),
        ] {
            assert!(luminance(surface) > luminance(original));
        }
        println!(
            "Bluelight body/card contrast {:.2}:1; metadata/card {:.2}:1; white/primary {:.2}:1",
            contrast(colors.text, colors.card),
            contrast(colors.subtle, colors.card),
            contrast(Color32::WHITE, colors.primary)
        );
    }
}
