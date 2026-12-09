use eframe::egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppTheme {
    EmeraldDark,
    CyberNeon,
    NordicFrost,
    RosePine,
    OledBlack,
    Synthwave,
    Gruvbox,
    Custom,
}

impl Default for AppTheme {
    fn default() -> Self {
        Self::EmeraldDark
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    pub bg_app: Color32,
    pub bg_recessed: Color32,
    pub bg_card: Color32,
    pub bg_elevated: Color32,
    pub bg_sidebar: Color32,
    pub bg_header: Color32,
    pub bg_bottom_bar: Color32,
    pub accent: Color32,
    pub accent_subtle: Color32,
    pub accent_hover: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub border: Color32,
    pub card_stroke: Color32,
}

impl AppTheme {
    pub fn all() -> &'static [AppTheme] {
        &[
            AppTheme::EmeraldDark,
            AppTheme::CyberNeon,
            AppTheme::NordicFrost,
            AppTheme::RosePine,
            AppTheme::OledBlack,
            AppTheme::Synthwave,
            AppTheme::Gruvbox,
            AppTheme::Custom,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::EmeraldDark => "Emerald Dark",
            Self::CyberNeon => "Cyber Neon",
            Self::NordicFrost => "Nordic Frost",
            Self::RosePine => "Rosé Pine",
            Self::OledBlack => "OLED Pure Black",
            Self::Synthwave => "Synthwave Sunset",
            Self::Gruvbox => "Warm Gruvbox",
            Self::Custom => "Custom Accent",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::EmeraldDark => Self::CyberNeon,
            Self::CyberNeon => Self::NordicFrost,
            Self::NordicFrost => Self::RosePine,
            Self::RosePine => Self::OledBlack,
            Self::OledBlack => Self::Synthwave,
            Self::Synthwave => Self::Gruvbox,
            Self::Gruvbox => Self::Custom,
            Self::Custom => Self::EmeraldDark,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EmeraldDark => "emerald_dark",
            Self::CyberNeon => "cyber_neon",
            Self::NordicFrost => "nordic_frost",
            Self::RosePine => "rose_pine",
            Self::OledBlack => "oled_black",
            Self::Synthwave => "synthwave",
            Self::Gruvbox => "gruvbox",
            Self::Custom => "custom",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "cyber_neon" | "cyber" | "neon" => Self::CyberNeon,
            "nordic_frost" | "nord" | "frost" => Self::NordicFrost,
            "rose_pine" | "rose" | "pine" => Self::RosePine,
            "oled_black" | "oled" | "pure_black" | "black" => Self::OledBlack,
            "synthwave" | "synthwave_sunset" | "magenta" => Self::Synthwave,
            "gruvbox" | "amber" | "warm" => Self::Gruvbox,
            "custom" | "user" => Self::Custom,
            _ => Self::EmeraldDark,
        }
    }

    pub fn colors(&self) -> ThemeColors {
        match self {
            Self::EmeraldDark => ThemeColors {
                bg_app: Color32::from_rgb(9, 9, 11),
                bg_recessed: Color32::from_rgb(12, 12, 15),
                bg_card: Color32::from_rgb(17, 17, 21),
                bg_elevated: Color32::from_rgb(24, 24, 30),
                bg_sidebar: Color32::from_rgb(12, 12, 15),
                bg_header: Color32::from_rgb(12, 12, 15),
                bg_bottom_bar: Color32::from_rgb(15, 15, 19),
                accent: Color32::from_rgb(16, 185, 129),
                accent_subtle: Color32::from_rgba_unmultiplied(16, 185, 129, 36),
                accent_hover: Color32::from_rgb(52, 211, 153),
                text_primary: Color32::from_rgb(244, 244, 245),
                text_secondary: Color32::from_rgb(161, 161, 170),
                text_muted: Color32::from_rgb(113, 113, 122),
                border: Color32::from_rgb(30, 30, 36),
                card_stroke: Color32::from_rgb(40, 40, 48),
            },
            Self::CyberNeon => ThemeColors {
                bg_app: Color32::from_rgb(7, 11, 20),
                bg_recessed: Color32::from_rgb(9, 14, 26),
                bg_card: Color32::from_rgb(13, 19, 33),
                bg_elevated: Color32::from_rgb(20, 29, 49),
                bg_sidebar: Color32::from_rgb(10, 15, 28),
                bg_header: Color32::from_rgb(10, 15, 28),
                bg_bottom_bar: Color32::from_rgb(13, 19, 33),
                accent: Color32::from_rgb(6, 182, 212),
                accent_subtle: Color32::from_rgba_unmultiplied(6, 182, 212, 38),
                accent_hover: Color32::from_rgb(56, 189, 248),
                text_primary: Color32::from_rgb(240, 249, 255),
                text_secondary: Color32::from_rgb(147, 197, 253),
                text_muted: Color32::from_rgb(100, 116, 139),
                border: Color32::from_rgb(23, 37, 65),
                card_stroke: Color32::from_rgb(33, 52, 88),
            },
            Self::NordicFrost => ThemeColors {
                bg_app: Color32::from_rgb(36, 41, 51),
                bg_recessed: Color32::from_rgb(31, 36, 45),
                bg_card: Color32::from_rgb(46, 52, 64),
                bg_elevated: Color32::from_rgb(56, 63, 78),
                bg_sidebar: Color32::from_rgb(41, 46, 57),
                bg_header: Color32::from_rgb(41, 46, 57),
                bg_bottom_bar: Color32::from_rgb(43, 49, 61),
                accent: Color32::from_rgb(136, 192, 208),
                accent_subtle: Color32::from_rgba_unmultiplied(136, 192, 208, 42),
                accent_hover: Color32::from_rgb(143, 188, 187),
                text_primary: Color32::from_rgb(236, 239, 244),
                text_secondary: Color32::from_rgb(216, 222, 233),
                text_muted: Color32::from_rgb(144, 155, 172),
                border: Color32::from_rgb(59, 66, 82),
                card_stroke: Color32::from_rgb(72, 81, 100),
            },
            Self::RosePine => ThemeColors {
                bg_app: Color32::from_rgb(25, 23, 36),
                bg_recessed: Color32::from_rgb(21, 19, 31),
                bg_card: Color32::from_rgb(31, 29, 46),
                bg_elevated: Color32::from_rgb(40, 37, 59),
                bg_sidebar: Color32::from_rgb(28, 26, 42),
                bg_header: Color32::from_rgb(28, 26, 42),
                bg_bottom_bar: Color32::from_rgb(31, 29, 46),
                accent: Color32::from_rgb(235, 111, 146),
                accent_subtle: Color32::from_rgba_unmultiplied(235, 111, 146, 40),
                accent_hover: Color32::from_rgb(246, 193, 119),
                text_primary: Color32::from_rgb(224, 222, 244),
                text_secondary: Color32::from_rgb(196, 167, 231),
                text_muted: Color32::from_rgb(144, 140, 170),
                border: Color32::from_rgb(42, 39, 63),
                card_stroke: Color32::from_rgb(56, 52, 82),
            },
            Self::OledBlack => ThemeColors {
                bg_app: Color32::from_rgb(0, 0, 0),
                bg_recessed: Color32::from_rgb(4, 4, 5),
                bg_card: Color32::from_rgb(10, 10, 12),
                bg_elevated: Color32::from_rgb(18, 18, 22),
                bg_sidebar: Color32::from_rgb(5, 5, 6),
                bg_header: Color32::from_rgb(5, 5, 6),
                bg_bottom_bar: Color32::from_rgb(8, 8, 10),
                accent: Color32::from_rgb(34, 197, 94),
                accent_subtle: Color32::from_rgba_unmultiplied(34, 197, 94, 40),
                accent_hover: Color32::from_rgb(74, 222, 128),
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(212, 212, 216),
                text_muted: Color32::from_rgb(113, 113, 122),
                border: Color32::from_rgb(30, 30, 36),
                card_stroke: Color32::from_rgb(42, 42, 48),
            },
            Self::Synthwave => ThemeColors {
                bg_app: Color32::from_rgb(17, 9, 32),
                bg_recessed: Color32::from_rgb(13, 7, 25),
                bg_card: Color32::from_rgb(28, 14, 50),
                bg_elevated: Color32::from_rgb(39, 20, 68),
                bg_sidebar: Color32::from_rgb(22, 11, 40),
                bg_header: Color32::from_rgb(22, 11, 40),
                bg_bottom_bar: Color32::from_rgb(28, 14, 50),
                accent: Color32::from_rgb(217, 70, 239),
                accent_subtle: Color32::from_rgba_unmultiplied(217, 70, 239, 40),
                accent_hover: Color32::from_rgb(244, 63, 94),
                text_primary: Color32::from_rgb(250, 232, 255),
                text_secondary: Color32::from_rgb(232, 121, 249),
                text_muted: Color32::from_rgb(168, 85, 247),
                border: Color32::from_rgb(56, 24, 90),
                card_stroke: Color32::from_rgb(75, 32, 118),
            },
            Self::Gruvbox => ThemeColors {
                bg_app: Color32::from_rgb(29, 32, 33),
                bg_recessed: Color32::from_rgb(24, 26, 27),
                bg_card: Color32::from_rgb(40, 40, 40),
                bg_elevated: Color32::from_rgb(50, 48, 47),
                bg_sidebar: Color32::from_rgb(35, 37, 38),
                bg_header: Color32::from_rgb(35, 37, 38),
                bg_bottom_bar: Color32::from_rgb(40, 40, 40),
                accent: Color32::from_rgb(254, 128, 25),
                accent_subtle: Color32::from_rgba_unmultiplied(254, 128, 25, 42),
                accent_hover: Color32::from_rgb(250, 189, 47),
                text_primary: Color32::from_rgb(235, 219, 178),
                text_secondary: Color32::from_rgb(213, 196, 161),
                text_muted: Color32::from_rgb(168, 153, 132),
                border: Color32::from_rgb(60, 56, 54),
                card_stroke: Color32::from_rgb(80, 73, 69),
            },
            Self::Custom => Self::custom_colors(Color32::from_rgb(139, 92, 246)),
        }
    }

    pub fn custom_colors(accent: Color32) -> ThemeColors {
        let hr = (accent.r() as u16 + 35).min(255) as u8;
        let hg = (accent.g() as u16 + 35).min(255) as u8;
        let hb = (accent.b() as u16 + 35).min(255) as u8;
        ThemeColors {
            bg_app: Color32::from_rgb(9, 9, 12),
            bg_recessed: Color32::from_rgb(12, 12, 16),
            bg_card: Color32::from_rgb(17, 17, 22),
            bg_elevated: Color32::from_rgb(24, 24, 31),
            bg_sidebar: Color32::from_rgb(13, 13, 17),
            bg_header: Color32::from_rgb(13, 13, 17),
            bg_bottom_bar: Color32::from_rgb(16, 16, 21),
            accent,
            accent_subtle: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
            accent_hover: Color32::from_rgb(hr, hg, hb),
            text_primary: Color32::from_rgb(244, 244, 245),
            text_secondary: Color32::from_rgb(161, 161, 170),
            text_muted: Color32::from_rgb(113, 113, 122),
            border: Color32::from_rgb(31, 31, 38),
            card_stroke: Color32::from_rgb(41, 41, 50),
        }
    }
}
