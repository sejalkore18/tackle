use eframe::egui::{self, Color32, Id, RichText, Stroke};
use serde::{Deserialize, Serialize};
use tackle::storage::Repository;

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Violet,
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
    pub header: Color32,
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
            Self::Dark => Palette {
                bg: rgb(10, 12, 18),
                sidebar: rgb(8, 9, 14),
                card: rgb(18, 21, 32),
                border: rgb(27, 29, 38),
                text: rgb(241, 245, 249),
                muted: rgb(148, 163, 184),
                subtle: rgb(100, 116, 139),
                accent: rgb(129, 140, 248),
                on_accent: rgb(241, 245, 249),
                primary: rgb(106, 102, 232),
                well: rgb(13, 15, 23),
                modal: rgb(14, 16, 24),
                header: rgb(11, 13, 20),
                recessed: rgb(6, 7, 10),
                track: rgb(5, 6, 8),
                hover: rgb(26, 30, 44),
                card_hover: rgb(22, 26, 40),
                inline_error: Color32::LIGHT_RED,
                card_shadow: [140, 190],
                popup_shadow: 70,
                modal_shadow: 120,
                project_shadow: 32,
                hover_border: rgb(86, 80, 122),
                active: rgb(35, 38, 58),
                selection: rgb(59, 54, 88),
                primary_hover: rgb(122, 119, 242),
                primary_pressed: rgb(87, 83, 210),
                error_bg: rgb(68, 37, 42),
                danger: rgb(225, 115, 130),
                urgent: rgb(237, 120, 125),
                high: rgb(245, 158, 11),
                categories: [
                    rgb(129, 140, 248),
                    rgb(45, 212, 155),
                    rgb(251, 191, 36),
                    rgb(34, 211, 238),
                    rgb(251, 113, 133),
                    rgb(196, 197, 207),
                ],
            },
            Self::Violet => Palette {
                bg: rgb(24, 23, 30),
                sidebar: rgb(21, 20, 26),
                card: rgb(36, 34, 45),
                border: rgb(57, 53, 67),
                text: rgb(245, 242, 252),
                muted: rgb(208, 199, 226),
                subtle: rgb(190, 181, 207),
                accent: rgb(196, 174, 255),
                on_accent: rgb(24, 23, 30),
                primary: rgb(118, 82, 206),
                well: rgb(26, 25, 33),
                modal: rgb(33, 31, 41),
                header: rgb(28, 27, 35),
                recessed: rgb(22, 21, 28),
                track: rgb(23, 22, 29),
                hover: rgb(55, 51, 67),
                card_hover: rgb(45, 41, 56),
                inline_error: rgb(255, 161, 179),
                card_shadow: [55, 90],
                popup_shadow: 55,
                modal_shadow: 90,
                project_shadow: 24,
                hover_border: rgb(151, 128, 193),
                active: rgb(62, 54, 79),
                selection: rgb(70, 57, 89),
                primary_hover: rgb(128, 91, 216),
                primary_pressed: rgb(104, 67, 189),
                error_bg: rgb(88, 52, 67),
                danger: rgb(255, 161, 179),
                urgent: rgb(255, 162, 176),
                high: rgb(245, 189, 121),
                // Same saved color indexes, softened hues for the brighter dark surfaces.
                categories: [
                    rgb(196, 174, 255),
                    rgb(115, 221, 178),
                    rgb(245, 206, 120),
                    rgb(118, 218, 232),
                    rgb(244, 154, 182),
                    rgb(209, 203, 221),
                ],
            },
            Self::Light => Palette {
                bg: rgb(247, 248, 252),
                sidebar: rgb(238, 240, 247),
                card: Color32::WHITE,
                border: rgb(216, 221, 233),
                text: rgb(30, 36, 53),
                muted: rgb(82, 96, 119),
                subtle: rgb(100, 113, 135),
                accent: rgb(92, 80, 199),
                on_accent: rgb(241, 245, 249),
                primary: rgb(100, 85, 216),
                well: rgb(239, 242, 249),
                modal: rgb(250, 251, 254),
                header: rgb(242, 244, 250),
                recessed: rgb(231, 234, 243),
                track: rgb(221, 226, 237),
                hover: rgb(234, 237, 246),
                card_hover: rgb(246, 247, 252),
                inline_error: rgb(164, 41, 64),
                card_shadow: [18, 36],
                popup_shadow: 24,
                modal_shadow: 45,
                project_shadow: 14,
                hover_border: rgb(154, 146, 202),
                active: rgb(222, 225, 242),
                selection: rgb(222, 216, 252),
                primary_hover: rgb(85, 70, 197),
                primary_pressed: rgb(72, 58, 177),
                error_bg: rgb(255, 230, 233),
                danger: rgb(164, 41, 64),
                urgent: rgb(181, 45, 59),
                high: rgb(156, 91, 8),
                // Preserve categorical hues and saved indexes with readable light variants.
                categories: [
                    rgb(92, 80, 199),
                    rgb(17, 123, 88),
                    rgb(155, 103, 9),
                    rgb(9, 117, 139),
                    rgb(187, 51, 87),
                    rgb(100, 109, 130),
                ],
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
    style.visuals = match theme {
        Theme::Dark | Theme::Violet => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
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
        state.corner_radius = egui::CornerRadius::same(5);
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
    ctx.set_theme(match theme {
        Theme::Dark | Theme::Violet => egui::Theme::Dark,
        Theme::Light => egui::Theme::Light,
    });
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

pub const PICKER_WIDTH: f32 = 226.0;

pub fn picker(ui: &mut egui::Ui) -> Option<Theme> {
    let selected = current(ui.ctx());
    let mut action = None;
    ui.allocate_ui_with_layout(
        egui::vec2(PICKER_WIDTH, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (theme, label) in [
                (Theme::Dark, "Dark"),
                (Theme::Light, "Light"),
                (Theme::Violet, "Violet"),
            ] {
                let colors = theme.palette();
                let response = ui
                    .push_id(("appearance", label), |ui| {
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
                    Id::new(("appearance_theme", label)),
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
            ("future_version", r#"{"version":2,"theme":"light"}"#),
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
        assert_eq!(dark.theme(), egui::Theme::Dark);
        assert_eq!(light.theme(), egui::Theme::Light);
        assert!(dark.style().visuals.dark_mode);
        assert!(!light.style().visuals.dark_mode);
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

    #[test]
    fn violet_text_actions_and_semantic_colors_keep_readable_contrast() {
        let colors = Theme::Violet.palette();
        let surfaces = [
            colors.bg,
            colors.sidebar,
            colors.card,
            colors.well,
            colors.modal,
            colors.header,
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
        assert!(contrast(rgb(241, 245, 249), colors.primary) >= 4.5);
        assert!(luminance(colors.bg) > luminance(Theme::Dark.palette().bg));
        println!(
            "Violet body/card contrast {:.2}:1; metadata/card {:.2}:1; white/primary {:.2}:1",
            contrast(colors.text, colors.card),
            contrast(colors.subtle, colors.card),
            contrast(Color32::WHITE, colors.primary)
        );
    }
}
