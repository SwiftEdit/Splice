//! The list of video effects with their parameters, grouped for the
//! effects library. Sizes are in percent of the picture height, so an
//! effect looks the same in the viewer (small frames) and in the render.

use serde::{Deserialize, Serialize};

/// One parameter: name, range, default and step (0 = continuous).
#[derive(Clone, Copy, Debug)]
pub struct FxParam {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub step: f32,
}

macro_rules! fx_kinds {
    ($( $group:literal => [ $( $v:ident = $name:literal : $desc:literal { $( $pn:literal ($lo:expr, $hi:expr, $def:expr, $st:expr) ),* } ),* $(,)? ] ),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum FxKind { $( $( $v, )* )* }

        impl FxKind {
            /// Library groups; the group "" holds effects only transitions use.
            pub const GROUPS: &'static [(&'static str, &'static [FxKind])] = &[
                $( ($group, &[ $( FxKind::$v, )* ]), )*
            ];

            pub fn name(self) -> &'static str {
                match self { $( $( FxKind::$v => $name, )* )* }
            }

            pub fn description(self) -> &'static str {
                match self { $( $( FxKind::$v => $desc, )* )* }
            }

            pub fn params(self) -> &'static [FxParam] {
                match self { $( $( FxKind::$v => &[ $( FxParam { name: $pn, min: $lo, max: $hi, default: $def, step: $st }, )* ], )* )* }
            }
        }
    };
}

fx_kinds! {
    "Blur" => [
        GaussianBlur = "Gaussian Blur": "Soft blur over the whole picture" { "Radius" (0.0, 10.0, 2.0, 0.0) },
        DirectionalBlur = "Directional Blur": "Blur along one direction, like fast motion" { "Length" (0.0, 10.0, 3.0, 0.0), "Angle" (0.0, 180.0, 0.0, 0.0) },
        ZoomBlur = "Zoom Blur": "Streaks out from the centre" { "Amount" (0.0, 1.0, 0.3, 0.0), "Centre X" (-0.5, 0.5, 0.0, 0.0), "Centre Y" (-0.5, 0.5, 0.0, 0.0) },
        SpinBlur = "Spin Blur": "Turning blur around the centre" { "Angle" (0.0, 30.0, 6.0, 0.0) },
        TiltShift = "Tilt-Shift": "Sharp band, blurred above and below" { "Blur" (0.0, 10.0, 3.0, 0.0), "Focus" (-0.5, 0.5, 0.0, 0.0), "Width" (0.05, 1.0, 0.3, 0.0) },
        Sharpen = "Sharpen": "Crisper edges and detail" { "Amount" (0.0, 3.0, 1.0, 0.0) },
        Dreamy = "Dreamy": "Soft, hazy glow over the picture" { "Amount" (0.0, 1.0, 0.5, 0.0), "Radius" (0.0, 10.0, 3.0, 0.0) },
        Glow = "Glow": "Bright areas bloom" { "Amount" (0.0, 2.0, 0.8, 0.0), "Threshold" (0.0, 1.0, 0.6, 0.0), "Radius" (0.0, 10.0, 3.0, 0.0) },
    ],
    "Color" => [
        Exposure = "Exposure": "Brighter or darker in stops" { "Stops" (-3.0, 3.0, 0.5, 0.0) },
        BlackWhite = "Black & White": "Removes the colour" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        Sepia = "Sepia": "Warm brown old-photo tone" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        ColorTint = "Colour Tint": "Washes the picture with one colour" { "Hue" (0.0, 360.0, 200.0, 0.0), "Amount" (0.0, 1.0, 0.35, 0.0) },
        Duotone = "Duotone": "Two-colour print look" { "Hue" (0.0, 360.0, 200.0, 0.0), "Contrast" (0.5, 2.0, 1.1, 0.0) },
        Invert = "Invert": "Negative picture" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        Posterize = "Posterize": "Fewer colour steps" { "Levels" (2.0, 16.0, 5.0, 1.0) },
        Thermal = "Thermal": "Heat camera colours" { "Amount" (0.0, 1.0, 1.0, 0.0) },
    ],
    "Stylize" => [
        Vignette = "Vignette": "Darker corners" { "Amount" (0.0, 1.0, 0.5, 0.0), "Size" (0.0, 1.0, 0.5, 0.0) },
        FilmGrain = "Film Grain": "Moving grain like film" { "Amount" (0.0, 1.0, 0.3, 0.0), "Size" (1.0, 4.0, 1.5, 0.0) },
        Sketch = "Sketch": "Pencil drawing from the edges" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        Neon = "Neon Edges": "Glowing outlines on black" { "Amount" (0.0, 1.0, 1.0, 0.0), "Glow" (0.0, 2.0, 1.0, 0.0) },
        Emboss = "Emboss": "Raised relief look" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        Halftone = "Halftone": "Printed dot pattern" { "Dot Size" (0.5, 5.0, 1.5, 0.0) },
        Mosaic = "Mosaic": "Large square pixels" { "Size" (0.2, 10.0, 2.0, 0.0) },
        Scanlines = "Scanlines": "Thin dark lines like a monitor" { "Amount" (0.0, 1.0, 0.4, 0.0), "Spacing" (0.2, 2.0, 0.5, 0.0) },
        Letterbox = "Cinema Bars": "Black bars for a wide format" { "Ratio" (1.0, 3.0, 2.39, 0.0) },
        Crop = "Crop": "Cuts away the edges" { "Left" (0.0, 0.5, 0.1, 0.0), "Right" (0.0, 0.5, 0.1, 0.0), "Top" (0.0, 0.5, 0.0, 0.0), "Bottom" (0.0, 0.5, 0.0, 0.0) },
    ],
    "Distort" => [
        Mirror = "Mirror": "Mirrors one half (0 sides, 1 top, 2 four ways)" { "Mode" (0.0, 2.0, 0.0, 1.0) },
        Kaleidoscope = "Kaleidoscope": "Repeating mirrored segments" { "Segments" (2.0, 12.0, 6.0, 1.0), "Rotation" (0.0, 360.0, 0.0, 0.0) },
        Wave = "Wave": "Wavy, moving distortion" { "Amount" (0.0, 5.0, 1.0, 0.0), "Frequency" (1.0, 20.0, 6.0, 0.0), "Speed" (0.0, 5.0, 1.0, 0.0) },
        Ripple = "Ripple": "Rings spreading from the centre" { "Amount" (0.0, 5.0, 1.0, 0.0), "Frequency" (1.0, 40.0, 12.0, 0.0), "Speed" (0.0, 5.0, 1.0, 0.0) },
        Swirl = "Swirl": "Twists the centre" { "Angle" (-720.0, 720.0, 180.0, 0.0), "Radius" (0.1, 1.0, 0.5, 0.0) },
        Fisheye = "Lens Distortion": "Bulges (or pinches) like a wide lens" { "Amount" (-1.0, 1.0, 0.5, 0.0) },
        Shake = "Camera Shake": "Hand-held shake" { "Amount" (0.0, 5.0, 1.0, 0.0), "Speed" (0.5, 20.0, 8.0, 0.0) },
        ChromaticAberration = "Chromatic Aberration": "Colour fringes towards the edges" { "Amount" (0.0, 3.0, 0.6, 0.0) },
        RgbSplit = "RGB Split": "Red and blue shifted apart" { "Amount" (0.0, 5.0, 1.0, 0.0), "Angle" (0.0, 360.0, 0.0, 0.0) },
    ],
    "Retro & Glitch" => [
        Glitch = "Glitch": "Digital errors, shifted slices" { "Amount" (0.0, 1.0, 0.5, 0.0), "Speed" (0.5, 20.0, 6.0, 0.0) },
        Vhs = "VHS": "Tape look with bleeding colours" { "Amount" (0.0, 1.0, 0.6, 0.0) },
        OldFilm = "Old Film": "Scratches, dust and flicker" { "Amount" (0.0, 1.0, 0.7, 0.0) },
        Crt = "CRT Screen": "Curved tube monitor" { "Amount" (0.0, 1.0, 0.6, 0.0) },
        NightVision = "Night Vision": "Green, grainy night camera" { "Amount" (0.0, 1.0, 1.0, 0.0) },
        LightLeak = "Light Leak": "Warm light drifting over the picture" { "Amount" (0.0, 1.0, 0.5, 0.0), "Speed" (0.0, 2.0, 0.3, 0.0) },
        Flicker = "Flicker": "Brightness flickers" { "Amount" (0.0, 1.0, 0.3, 0.0), "Speed" (1.0, 30.0, 10.0, 0.0) },
    ],
    "Keying" => [
        ChromaKey = "Chroma Key": "Removes a colour, e.g. a green screen" { "Hue" (0.0, 360.0, 120.0, 0.0), "Tolerance" (0.0, 1.0, 0.3, 0.0), "Softness" (0.0, 1.0, 0.1, 0.0), "Spill" (0.0, 1.0, 0.5, 0.0) },
        LumaKey = "Luma Key": "Removes dark (or bright) areas" { "Threshold" (-0.2, 1.2, 0.2, 0.0), "Softness" (0.0, 1.0, 0.1, 0.0), "Invert" (0.0, 1.0, 0.0, 1.0) },
    ],
    "" => [
        Burn = "Burn": "Film burn for transitions" { "Amount" (0.0, 1.0, 1.0, 0.0), "Phase" (0.0, 1.0, 0.0, 0.0), "Style" (0.0, 1.0, 0.0, 1.0) },
        Dither = "Dither": "Random pixel mask for transitions" { "Threshold" (0.0, 1.0, 0.5, 0.0) },
    ],
}

impl FxKind {
    /// Changes from frame to frame even on a still picture.
    pub fn animated(self) -> bool {
        use FxKind::*;
        matches!(self, FilmGrain | Wave | Ripple | Shake | Glitch | Vhs | OldFilm | Crt | NightVision | LightLeak | Flicker)
    }
}

/// One effect on a clip.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub kind: FxKind,
    pub params: [f32; 4],
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

impl Fx {
    pub fn new(kind: FxKind) -> Self {
        let mut params = [0.0; 4];
        for (p, spec) in params.iter_mut().zip(kind.params()) {
            *p = spec.default;
        }
        Self { kind, params, enabled: true }
    }

    pub fn with(kind: FxKind, values: &[f32]) -> Self {
        let mut fx = Self::new(kind);
        fx.params[..values.len()].copy_from_slice(values);
        fx
    }
}
