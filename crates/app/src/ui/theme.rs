//! Look of the windows, reproducing Awakened PoE Trade's Tailwind palette
//! (`renderer/tailwind.config.js`) and its window colours (`PriceCheckWindow.vue`:
//! `bg-gray-800`, `text-gray-200`, title bar `bg-gray-900`).

use iced::theme::Palette;
use iced::{Color, Theme};

/// Tailwind colours of APT, `GRAY_800` being `gray-800`.
#[allow(
    dead_code,
    reason = "complete palette, colours are used as the UI is ported"
)]
pub mod palette {
    use iced::Color;

    pub const GRAY_100: Color = Color::from_rgb8(0xf7, 0xfa, 0xfc);
    pub const GRAY_200: Color = Color::from_rgb8(0xed, 0xf2, 0xf7);
    pub const GRAY_300: Color = Color::from_rgb8(0xe2, 0xe8, 0xf0);
    pub const GRAY_400: Color = Color::from_rgb8(0xcb, 0xd5, 0xe0);
    pub const GRAY_500: Color = Color::from_rgb8(0xa0, 0xae, 0xc0);
    pub const GRAY_600: Color = Color::from_rgb8(0x71, 0x80, 0x96);
    pub const GRAY_700: Color = Color::from_rgb8(0x4a, 0x55, 0x68);
    pub const GRAY_800: Color = Color::from_rgb8(0x2d, 0x37, 0x48);
    pub const GRAY_900: Color = Color::from_rgb8(0x1a, 0x20, 0x2c);
    pub const RED_100: Color = Color::from_rgb8(0xff, 0xf5, 0xf5);
    pub const RED_200: Color = Color::from_rgb8(0xfe, 0xd7, 0xd7);
    pub const RED_300: Color = Color::from_rgb8(0xfe, 0xb2, 0xb2);
    pub const RED_400: Color = Color::from_rgb8(0xfc, 0x81, 0x81);
    pub const RED_500: Color = Color::from_rgb8(0xf5, 0x65, 0x65);
    pub const RED_600: Color = Color::from_rgb8(0xe5, 0x3e, 0x3e);
    pub const RED_700: Color = Color::from_rgb8(0xc5, 0x30, 0x30);
    pub const RED_800: Color = Color::from_rgb8(0x9b, 0x2c, 0x2c);
    pub const RED_900: Color = Color::from_rgb8(0x74, 0x2a, 0x2a);
    pub const ORANGE_100: Color = Color::from_rgb8(0xff, 0xfa, 0xf0);
    pub const ORANGE_200: Color = Color::from_rgb8(0xfe, 0xeb, 0xc8);
    pub const ORANGE_300: Color = Color::from_rgb8(0xfb, 0xd3, 0x8d);
    pub const ORANGE_400: Color = Color::from_rgb8(0xf6, 0xad, 0x55);
    pub const ORANGE_500: Color = Color::from_rgb8(0xed, 0x89, 0x36);
    pub const ORANGE_600: Color = Color::from_rgb8(0xdd, 0x6b, 0x20);
    pub const ORANGE_700: Color = Color::from_rgb8(0xc0, 0x56, 0x21);
    pub const ORANGE_800: Color = Color::from_rgb8(0x9c, 0x42, 0x21);
    pub const ORANGE_900: Color = Color::from_rgb8(0x7b, 0x34, 0x1e);
    pub const YELLOW_100: Color = Color::from_rgb8(0xff, 0xff, 0xf0);
    pub const YELLOW_200: Color = Color::from_rgb8(0xfe, 0xfc, 0xbf);
    pub const YELLOW_300: Color = Color::from_rgb8(0xfa, 0xf0, 0x89);
    pub const YELLOW_400: Color = Color::from_rgb8(0xf6, 0xe0, 0x5e);
    pub const YELLOW_500: Color = Color::from_rgb8(0xec, 0xc9, 0x4b);
    pub const YELLOW_600: Color = Color::from_rgb8(0xd6, 0x9e, 0x2e);
    pub const YELLOW_700: Color = Color::from_rgb8(0xb7, 0x79, 0x1f);
    pub const YELLOW_800: Color = Color::from_rgb8(0x97, 0x5a, 0x16);
    pub const YELLOW_900: Color = Color::from_rgb8(0x74, 0x42, 0x10);
    pub const GREEN_100: Color = Color::from_rgb8(0xf0, 0xff, 0xf4);
    pub const GREEN_200: Color = Color::from_rgb8(0xc6, 0xf6, 0xd5);
    pub const GREEN_300: Color = Color::from_rgb8(0x9a, 0xe6, 0xb4);
    pub const GREEN_400: Color = Color::from_rgb8(0x68, 0xd3, 0x91);
    pub const GREEN_500: Color = Color::from_rgb8(0x48, 0xbb, 0x78);
    pub const GREEN_600: Color = Color::from_rgb8(0x38, 0xa1, 0x69);
    pub const GREEN_700: Color = Color::from_rgb8(0x2f, 0x85, 0x5a);
    pub const GREEN_800: Color = Color::from_rgb8(0x27, 0x67, 0x49);
    pub const GREEN_900: Color = Color::from_rgb8(0x22, 0x54, 0x3d);
    pub const TEAL_100: Color = Color::from_rgb8(0xe6, 0xff, 0xfa);
    pub const TEAL_200: Color = Color::from_rgb8(0xb2, 0xf5, 0xea);
    pub const TEAL_300: Color = Color::from_rgb8(0x81, 0xe6, 0xd9);
    pub const TEAL_400: Color = Color::from_rgb8(0x4f, 0xd1, 0xc5);
    pub const TEAL_500: Color = Color::from_rgb8(0x38, 0xb2, 0xac);
    pub const TEAL_600: Color = Color::from_rgb8(0x31, 0x97, 0x95);
    pub const TEAL_700: Color = Color::from_rgb8(0x2c, 0x7a, 0x7b);
    pub const TEAL_800: Color = Color::from_rgb8(0x28, 0x5e, 0x61);
    pub const TEAL_900: Color = Color::from_rgb8(0x23, 0x4e, 0x52);
    pub const BLUE_100: Color = Color::from_rgb8(0xeb, 0xf8, 0xff);
    pub const BLUE_200: Color = Color::from_rgb8(0xbe, 0xe3, 0xf8);
    pub const BLUE_300: Color = Color::from_rgb8(0x90, 0xcd, 0xf4);
    pub const BLUE_400: Color = Color::from_rgb8(0x63, 0xb3, 0xed);
    pub const BLUE_500: Color = Color::from_rgb8(0x42, 0x99, 0xe1);
    pub const BLUE_600: Color = Color::from_rgb8(0x31, 0x82, 0xce);
    pub const BLUE_700: Color = Color::from_rgb8(0x2b, 0x6c, 0xb0);
    pub const BLUE_800: Color = Color::from_rgb8(0x2c, 0x52, 0x82);
    pub const BLUE_900: Color = Color::from_rgb8(0x2a, 0x43, 0x65);
    pub const INDIGO_100: Color = Color::from_rgb8(0xeb, 0xf4, 0xff);
    pub const INDIGO_200: Color = Color::from_rgb8(0xc3, 0xda, 0xfe);
    pub const INDIGO_300: Color = Color::from_rgb8(0xa3, 0xbf, 0xfa);
    pub const INDIGO_400: Color = Color::from_rgb8(0x7f, 0x9c, 0xf5);
    pub const INDIGO_500: Color = Color::from_rgb8(0x66, 0x7e, 0xea);
    pub const INDIGO_600: Color = Color::from_rgb8(0x5a, 0x67, 0xd8);
    pub const INDIGO_700: Color = Color::from_rgb8(0x4c, 0x51, 0xbf);
    pub const INDIGO_800: Color = Color::from_rgb8(0x43, 0x41, 0x90);
    pub const INDIGO_900: Color = Color::from_rgb8(0x3c, 0x36, 0x6b);
    pub const PURPLE_100: Color = Color::from_rgb8(0xfa, 0xf5, 0xff);
    pub const PURPLE_200: Color = Color::from_rgb8(0xe9, 0xd8, 0xfd);
    pub const PURPLE_300: Color = Color::from_rgb8(0xd6, 0xbc, 0xfa);
    pub const PURPLE_400: Color = Color::from_rgb8(0xb7, 0x94, 0xf4);
    pub const PURPLE_500: Color = Color::from_rgb8(0x9f, 0x7a, 0xea);
    pub const PURPLE_600: Color = Color::from_rgb8(0x80, 0x5a, 0xd5);
    pub const PURPLE_700: Color = Color::from_rgb8(0x6b, 0x46, 0xc1);
    pub const PURPLE_800: Color = Color::from_rgb8(0x55, 0x3c, 0x9a);
    pub const PURPLE_900: Color = Color::from_rgb8(0x44, 0x33, 0x7a);
    pub const PINK_100: Color = Color::from_rgb8(0xff, 0xf5, 0xf7);
    pub const PINK_200: Color = Color::from_rgb8(0xfe, 0xd7, 0xe2);
    pub const PINK_300: Color = Color::from_rgb8(0xfb, 0xb6, 0xce);
    pub const PINK_400: Color = Color::from_rgb8(0xf6, 0x87, 0xb3);
    pub const PINK_500: Color = Color::from_rgb8(0xed, 0x64, 0xa6);
    pub const PINK_600: Color = Color::from_rgb8(0xd5, 0x3f, 0x8c);
    pub const PINK_700: Color = Color::from_rgb8(0xb8, 0x32, 0x80);
    pub const PINK_800: Color = Color::from_rgb8(0x97, 0x26, 0x6d);
    pub const PINK_900: Color = Color::from_rgb8(0x70, 0x24, 0x59);
}

/// Background of the price check window (`bg-gray-800`).
pub const WINDOW_BG: Color = palette::GRAY_800;
/// Background of the title bar and inset blocks (`bg-gray-900`).
pub const TITLEBAR_BG: Color = palette::GRAY_900;
/// Default text colour of the price check window (`text-gray-200`).
pub const TEXT: Color = palette::GRAY_200;
/// Secondary text (`text-gray-500`).
pub const TEXT_MUTED: Color = palette::GRAY_500;

/// The iced theme built from APT's colours.
#[must_use]
pub fn theme() -> Theme {
    Theme::custom(
        "Awakened PoE Trade",
        Palette {
            background: WINDOW_BG,
            text: TEXT,
            primary: palette::BLUE_600,
            success: palette::GREEN_500,
            warning: palette::ORANGE_500,
            danger: palette::RED_600,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_tailwind() {
        assert_eq!(palette::GRAY_800, Color::from_rgb8(0x2d, 0x37, 0x48));
        assert_eq!(palette::GRAY_900, Color::from_rgb8(0x1a, 0x20, 0x2c));
        assert_eq!(theme().palette().background, WINDOW_BG);
    }
}
