//! Colors of a document, shared by the desktop readers. The Apple apps keep the
//! same values in apps/apple/MdSuite/Theme.swift. Every color is `0xRRGGBB`.

use mdsuite_engine::{Alert, TokenKind};

pub struct Theme {
    headings: [u32; 3],
    pub inline_code: u32,
    pub highlight: u32,
    alerts: [u32; 5],
    tokens: [u32; 9],
}

pub static LIGHT: Theme = Theme {
    headings: [0x0550ae, 0x0f766e, 0x8250df],
    inline_code: 0xb3256b,
    highlight: 0xfff1a3,
    alerts: [0x0969da, 0x1a7f37, 0x8250df, 0x9a6700, 0xd1242f],
    tokens: [
        0xcf222e, 0x0a5080, 0x59636e, 0x0550ae, 0x953800, 0x8250df, 0x116329, 0x1a7f37, 0xd1242f,
    ],
};

pub static DARK: Theme = Theme {
    headings: [0x79c0ff, 0x5eead4, 0xd2a8ff],
    inline_code: 0xf2a2c8,
    highlight: 0x5c4a00,
    alerts: [0x4493f8, 0x3fb950, 0xab7df8, 0xd29922, 0xf85149],
    tokens: [
        0xff7b72, 0xa5d6ff, 0x9198a1, 0x79c0ff, 0xffa657, 0xd2a8ff, 0x7ee787, 0x3fb950, 0xf85149,
    ],
};

impl Theme {
    pub fn get(dark: bool) -> &'static Self {
        if dark {
            &DARK
        } else {
            &LIGHT
        }
    }

    pub fn heading(&self, level: u8) -> u32 {
        self.headings[usize::from(level.clamp(1, 3)) - 1]
    }

    pub fn alert(&self, alert: Alert) -> u32 {
        self.alerts[match alert {
            Alert::Note => 0,
            Alert::Tip => 1,
            Alert::Important => 2,
            Alert::Warning => 3,
            Alert::Caution => 4,
        }]
    }

    pub fn token(&self, kind: TokenKind) -> u32 {
        self.tokens[match kind {
            TokenKind::Keyword => 0,
            TokenKind::String => 1,
            TokenKind::Comment => 2,
            TokenKind::Number => 3,
            TokenKind::Type => 4,
            TokenKind::Function => 5,
            TokenKind::Property => 6,
            TokenKind::Added => 7,
            TokenKind::Removed => 8,
        }]
    }
}
