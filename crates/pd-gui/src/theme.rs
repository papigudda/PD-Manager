use iced::widget::{button, checkbox, container, text_input, toggler};
use iced::{Background, Border, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiThemeMode {
    Light,
    ObsidianDark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub workspace: Color,
    pub sidebar: Color,
    pub toolbar: Color,
    pub hover: Color,
    pub selected: Color,
    pub input: Color,
    pub track: Color,
    pub border_hairline: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_subtle: Color,
    pub verified: Color,
    pub warn: Color,
    pub error: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color::from_rgba(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        a,
    )
}

impl Palette {
    pub fn for_mode(mode: UiThemeMode) -> Self {
        match mode {
            UiThemeMode::Light => Self {
                workspace: rgb(0xffffff),
                sidebar: rgb(0xf6f6f7),
                toolbar: rgb(0xfafafb),
                hover: rgb(0xf1f1f3),
                selected: rgb(0xeff6ff),
                input: rgb(0xffffff),
                track: rgb(0xe4e4e7),
                border_hairline: rgb(0xe4e4e7),
                border_strong: rgb(0xd4d4d8),
                text_primary: rgb(0x18181b),
                text_secondary: rgb(0x52525b),
                text_muted: rgb(0x71717a),
                accent: rgb(0x2563eb),
                accent_hover: rgb(0x1d4ed8),
                accent_subtle: rgba(0x2563eb, 0.10),
                verified: rgb(0x15803d),
                warn: rgb(0xb45309),
                error: rgb(0xb91c1c),
            },
            UiThemeMode::ObsidianDark => Self {
                workspace: rgb(0x111214),
                sidebar: rgb(0x16181b),
                toolbar: rgb(0x141619),
                hover: rgb(0x1d2025),
                selected: rgba(0x2563eb, 0.16),
                input: rgb(0x111214),
                track: rgb(0x272a30),
                border_hairline: rgb(0x272a30),
                border_strong: rgb(0x363a42),
                text_primary: rgb(0xf4f4f5),
                text_secondary: rgb(0xa1a1aa),
                text_muted: rgb(0x71717a),
                accent: rgb(0x3b82f6),
                accent_hover: rgb(0x2563eb),
                accent_subtle: rgba(0x3b82f6, 0.16),
                verified: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                error: rgb(0xf87171),
            },
        }
    }
}

pub fn pane_style(bg: Color, border: Color) -> container::Style {
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

pub fn card_style(p: Palette) -> container::Style {
    container::Style {
        background: Some(Background::Color(p.workspace)),
        border: Border {
            color: p.border_hairline,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..container::Style::default()
    }
}

pub fn native_btn_style(p: Palette, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => p.hover,
        _ => p.workspace,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: p.text_primary,
        border: Border {
            color: p.border_strong,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn primary_btn_style(p: Palette, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => p.accent_hover,
        _ => p.accent,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: p.accent,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn ghost_btn_style(p: Palette, active: bool, status: button::Status) -> button::Style {
    let (bg, txt) = if active {
        (p.accent_subtle, p.accent)
    } else if matches!(status, button::Status::Hovered) {
        (p.hover, p.text_primary)
    } else {
        (Color::TRANSPARENT, p.text_secondary)
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: txt,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn native_input_style(p: Palette, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => p.accent,
        _ => p.border_strong,
    };
    text_input::Style {
        background: Background::Color(p.input),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 5.0.into(),
        },
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: p.accent_subtle,
    }
}

pub fn danger_btn_style(p: Palette, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => p.error,
        _ => Color::from_rgb(0.78, 0.16, 0.16),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: p.error,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn native_checkbox_style(p: Palette, status: checkbox::Status) -> checkbox::Style {
    let (is_checked, hovered) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true),
        checkbox::Status::Disabled { is_checked } => (is_checked, false),
    };
    checkbox::Style {
        background: Background::Color(if is_checked {
            p.accent
        } else if hovered {
            p.hover
        } else {
            p.input
        }),
        icon_color: Color::WHITE,
        border: Border {
            color: if is_checked { p.accent } else { p.border_strong },
            width: 1.2,
            radius: 3.5.into(),
        },
        text_color: Some(p.text_primary),
    }
}

pub fn native_toggler_style(p: Palette, status: toggler::Status) -> toggler::Style {
    let (is_on, hovered) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false),
    };
    toggler::Style {
        background: Background::Color(if is_on {
            p.accent
        } else if hovered {
            p.border_strong
        } else {
            p.track
        }),
        background_border_width: 1.0,
        background_border_color: if is_on { p.accent } else { p.border_strong },
        foreground: Background::Color(Color::WHITE),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(p.text_primary),
        border_radius: None,
        padding_ratio: 0.12,
    }
}
