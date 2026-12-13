//! Colour correction of a clip and the ready-made looks (filters).

use serde::{Deserialize, Serialize};

/// Basic colour controls. All 0 = unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorAdjust {
    /// Stops, -3..3.
    pub exposure: f32,
    /// -1..1 for all of the following.
    pub contrast: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub temperature: f32,
    pub tint: f32,
    pub highlights: f32,
    pub shadows: f32,
    /// Lifted blacks, 0..1.
    pub fade: f32,
    /// Degrees, -180..180.
    pub hue: f32,
}

impl ColorAdjust {
    pub fn is_neutral(&self) -> bool {
        *self == Self::default()
    }
}

/// Split toning: colours added to the shadows and the highlights.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Toning {
    pub shadows: [f32; 3],
    pub highlights: [f32; 3],
    pub amount: f32,
    pub mono: bool,
}

/// A look on a clip with its strength (0..1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub kind: LookKind,
    pub amount: f32,
}

macro_rules! looks {
    ($( $group:literal => [ $( $v:ident = $name:literal ),* $(,)? ] ),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum LookKind { $( $( $v, )* )* }

        impl LookKind {
            pub const GROUPS: &'static [(&'static str, &'static [LookKind])] = &[
                $( ($group, &[ $( LookKind::$v, )* ]), )*
            ];

            pub fn name(self) -> &'static str {
                match self { $( $( LookKind::$v => $name, )* )* }
            }
        }
    };
}

looks! {
    "Natural" => [Bright = "Bright", Warm = "Warm", Cool = "Cool", Vivid = "Vivid", Soft = "Soft", Clear = "Clear", Fresh = "Fresh"],
    "Cinematic" => [TealOrange = "Teal & Orange", Blockbuster = "Blockbuster", Moody = "Moody", Thriller = "Cold Thriller", GoldenHour = "Golden Hour", NightCity = "Night City", Desert = "Desert", BleachBypass = "Bleach Bypass"],
    "Vintage" => [Faded = "Faded", Seventies = "70s", InstantFilm = "Instant Film", WarmFilm = "Warm Film", CrossProcess = "Cross Process", OldPhoto = "Old Photo", Matte = "Matte"],
    "Black & White" => [Mono = "Mono", Noir = "Noir", SoftMono = "Soft Mono", Silver = "Silver", Cyanotype = "Cyanotype", SepiaMono = "Sepia"],
    "Creative" => [Pastel = "Pastel", Neon = "Neon Night", DreamPink = "Dream Pink", Matrix = "Code Green", Sunset = "Sunset", Arctic = "Arctic", Cyber = "Cyber", Autumn = "Autumn", Forest = "Forest"],
}

#[allow(clippy::too_many_arguments)]
fn adj(exposure: f32, contrast: f32, saturation: f32, temperature: f32, tint: f32, highlights: f32, shadows: f32, fade: f32) -> ColorAdjust {
    ColorAdjust { exposure, contrast, saturation, temperature, tint, highlights, shadows, fade, ..Default::default() }
}

fn tone(shadows: [f32; 3], highlights: [f32; 3], amount: f32) -> Toning {
    Toning { shadows, highlights, amount, mono: false }
}

fn mono(shadows: [f32; 3], highlights: [f32; 3], amount: f32) -> Toning {
    Toning { shadows, highlights, amount, mono: true }
}

const N: [f32; 3] = [0.5, 0.5, 0.5];
const TEAL: [f32; 3] = [0.2, 0.55, 0.65];
const ORANGE: [f32; 3] = [0.85, 0.55, 0.3];

impl LookKind {
    /// The correction and toning that make up this look.
    pub fn grade(self) -> (ColorAdjust, Toning) {
        use LookKind::*;
        let none = Toning::default();
        match self {
            Bright => (adj(0.35, 0.05, 0.1, 0.05, 0.0, -0.2, 0.25, 0.0), none),
            Warm => (adj(0.0, 0.05, 0.05, 0.45, 0.05, 0.0, 0.0, 0.0), none),
            Cool => (adj(0.0, 0.05, 0.0, -0.45, -0.05, 0.0, 0.0, 0.0), none),
            Vivid => (ColorAdjust { vibrance: 0.6, ..adj(0.05, 0.2, 0.25, 0.0, 0.0, -0.1, 0.1, 0.0) }, none),
            Soft => (adj(0.1, -0.25, -0.1, 0.1, 0.0, -0.3, 0.2, 0.15), none),
            Clear => (adj(0.05, 0.3, 0.1, -0.05, 0.0, -0.25, 0.15, 0.0), none),
            Fresh => (adj(0.15, 0.1, 0.15, -0.15, -0.15, 0.0, 0.1, 0.0), tone([0.4, 0.55, 0.5], [0.55, 0.6, 0.45], 0.25)),
            TealOrange => (adj(0.0, 0.2, 0.1, 0.1, 0.0, -0.1, 0.0, 0.0), tone(TEAL, ORANGE, 0.55)),
            Blockbuster => (adj(-0.1, 0.4, 0.2, 0.15, 0.0, -0.2, -0.1, 0.0), tone(TEAL, ORANGE, 0.85)),
            Moody => (adj(-0.3, 0.25, -0.35, -0.1, 0.05, -0.3, -0.1, 0.1), tone([0.35, 0.45, 0.5], [0.55, 0.5, 0.45], 0.3)),
            Thriller => (adj(-0.15, 0.3, -0.4, -0.5, -0.1, -0.1, 0.0, 0.0), tone([0.3, 0.5, 0.55], [0.5, 0.58, 0.55], 0.4)),
            GoldenHour => (adj(0.15, 0.1, 0.15, 0.6, 0.1, -0.15, 0.1, 0.0), tone([0.5, 0.42, 0.4], [0.75, 0.55, 0.3], 0.45)),
            NightCity => (adj(-0.25, 0.3, 0.2, -0.3, 0.2, 0.1, -0.15, 0.0), tone([0.3, 0.35, 0.65], [0.7, 0.45, 0.65], 0.5)),
            Desert => (adj(0.2, 0.15, -0.1, 0.55, 0.0, -0.2, 0.1, 0.05), tone([0.55, 0.45, 0.35], [0.7, 0.6, 0.4], 0.35)),
            BleachBypass => (adj(0.0, 0.45, -0.6, 0.0, 0.0, -0.1, -0.1, 0.0), none),
            Faded => (adj(0.05, -0.2, -0.25, 0.05, 0.0, -0.1, 0.1, 0.5), none),
            Seventies => (adj(0.05, -0.05, -0.1, 0.45, 0.1, -0.15, 0.1, 0.35), tone([0.5, 0.45, 0.35], [0.7, 0.55, 0.35], 0.5)),
            InstantFilm => (adj(0.15, -0.1, -0.15, 0.2, -0.1, -0.2, 0.2, 0.4), tone([0.4, 0.5, 0.5], [0.65, 0.6, 0.45], 0.4)),
            WarmFilm => (adj(0.0, 0.15, 0.05, 0.35, 0.05, -0.2, 0.0, 0.2), tone([0.45, 0.42, 0.38], [0.65, 0.55, 0.4], 0.35)),
            CrossProcess => (adj(0.05, 0.3, 0.2, -0.1, -0.25, 0.0, 0.0, 0.1), tone([0.3, 0.4, 0.65], [0.7, 0.7, 0.35], 0.6)),
            OldPhoto => (adj(0.05, -0.1, -0.6, 0.4, 0.0, -0.2, 0.1, 0.45), tone([0.45, 0.4, 0.35], [0.7, 0.62, 0.5], 0.5)),
            Matte => (adj(0.0, -0.15, -0.1, 0.0, 0.0, -0.2, 0.15, 0.6), none),
            Mono => (adj(0.0, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), mono(N, N, 0.0)),
            Noir => (adj(-0.15, 0.7, 0.0, 0.0, 0.0, 0.1, -0.3, 0.0), mono(N, N, 0.0)),
            SoftMono => (adj(0.1, -0.25, 0.0, 0.0, 0.0, -0.2, 0.2, 0.3), mono(N, N, 0.0)),
            Silver => (adj(0.1, 0.25, 0.0, 0.0, 0.0, -0.1, 0.0, 0.1), mono([0.45, 0.48, 0.52], [0.52, 0.52, 0.5], 0.3)),
            Cyanotype => (adj(0.05, 0.15, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1), mono([0.1, 0.3, 0.6], [0.7, 0.85, 0.95], 0.9)),
            SepiaMono => (adj(0.0, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0, 0.15), mono([0.4, 0.3, 0.2], [0.75, 0.65, 0.5], 0.8)),
            Pastel => (adj(0.3, -0.35, -0.2, 0.05, 0.1, -0.2, 0.3, 0.35), tone([0.55, 0.5, 0.6], [0.65, 0.55, 0.6], 0.3)),
            Neon => (ColorAdjust { vibrance: 0.5, ..adj(-0.1, 0.35, 0.4, -0.2, 0.3, 0.1, -0.2, 0.0) }, tone([0.4, 0.2, 0.7], [0.3, 0.75, 0.8], 0.5)),
            DreamPink => (adj(0.25, -0.2, -0.05, 0.1, 0.35, -0.2, 0.2, 0.25), tone([0.6, 0.45, 0.6], [0.75, 0.6, 0.65], 0.45)),
            Matrix => (adj(-0.1, 0.3, -0.5, -0.1, -0.5, 0.0, -0.1, 0.0), tone([0.2, 0.5, 0.3], [0.5, 0.75, 0.45], 0.7)),
            Sunset => (adj(0.05, 0.15, 0.2, 0.55, 0.25, -0.1, 0.05, 0.0), tone([0.55, 0.35, 0.5], [0.85, 0.5, 0.3], 0.55)),
            Arctic => (adj(0.25, 0.1, -0.3, -0.6, 0.0, -0.1, 0.2, 0.1), tone([0.35, 0.5, 0.6], [0.6, 0.65, 0.7], 0.35)),
            Cyber => (adj(-0.05, 0.3, 0.25, -0.2, 0.35, 0.0, -0.1, 0.0), tone([0.25, 0.55, 0.65], [0.8, 0.35, 0.7], 0.65)),
            Autumn => (adj(0.0, 0.15, 0.1, 0.4, 0.05, -0.1, 0.05, 0.05), Toning { shadows: [0.45, 0.35, 0.3], highlights: [0.75, 0.5, 0.25], amount: 0.5, mono: false }),
            Forest => (adj(-0.05, 0.15, 0.0, -0.05, -0.3, -0.15, 0.05, 0.05), tone([0.3, 0.45, 0.35], [0.55, 0.65, 0.4], 0.45)),
        }
    }
}
