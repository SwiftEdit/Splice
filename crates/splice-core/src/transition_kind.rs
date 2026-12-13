//! The list of transitions, grouped for the effects library.

use crate::ease::Ease;
use serde::{Deserialize, Serialize};

macro_rules! kinds {
    ($( $group:literal => [ $( $v:ident = $name:literal : $desc:literal ),* $(,)? ] ),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum TransitionKind { $( $( $v, )* )* }

        impl TransitionKind {
            pub const GROUPS: &'static [(&'static str, &'static [TransitionKind])] = &[
                $( ($group, &[ $( TransitionKind::$v, )* ]), )*
            ];

            pub fn name(self) -> &'static str {
                match self { $( $( TransitionKind::$v => $name, )* )* }
            }

            pub fn description(self) -> &'static str {
                match self { $( $( TransitionKind::$v => $desc, )* )* }
            }
        }
    };
}

kinds! {
    "Dissolves" => [
        CrossDissolve = "Cross Dissolve": "Blend smoothly into the next clip",
        DipToBlack = "Dip to Black": "Fade out to black, then in",
        DipToWhite = "Dip to White": "Fade out to white, then in",
        Flash = "Flash": "Bright white flash at the cut",
        Crossfade = "Audio Crossfade": "Equal-power fade between two sounds",
        GreyFade = "Fade Through Grey": "Colour drains out, then comes back",
        DitherDissolve = "Dither Dissolve": "Pixels switch over at random",
        LumaFade = "Luma Fade": "Bright parts of the next clip appear first",
    ],
    "Wipes" => [
        WipeLeft = "Wipe Left": "Hard edge moving to the left",
        WipeRight = "Wipe Right": "Hard edge moving to the right",
        WipeUp = "Wipe Up": "Hard edge moving up",
        WipeDown = "Wipe Down": "Hard edge moving down",
        SoftWipeLeft = "Soft Wipe Left": "Feathered edge moving to the left",
        SoftWipeRight = "Soft Wipe Right": "Feathered edge moving to the right",
        DiagonalDown = "Diagonal Wipe": "Edge from top left to bottom right",
        DiagonalUp = "Diagonal Wipe Up": "Edge from bottom left to top right",
        ClockWipe = "Clock Wipe": "Sweeps around like a clock hand",
        BlindsH = "Blinds": "Horizontal slats open",
        BlindsV = "Vertical Blinds": "Vertical slats open",
        Checkerboard = "Checkerboard": "Squares appear across the picture",
        BandWipe = "Band Wipe": "Bands wipe in from alternating sides",
        RadialWipe = "Radial Wipe": "Sweeps around from the top left corner",
        ZigZag = "Zig-Zag Wipe": "Toothed edge moving across",
        Stripes = "Diagonal Stripes": "Slanted stripes grow together",
    ],
    "Slides" => [
        PushLeft = "Push Left": "Next clip pushes this one out to the left",
        PushRight = "Push Right": "Next clip pushes this one out to the right",
        PushUp = "Push Up": "Next clip pushes this one up",
        PushDown = "Push Down": "Next clip pushes this one down",
        SlideLeft = "Slide Left": "Next clip slides in from the right",
        SlideRight = "Slide Right": "Next clip slides in from the left",
        SlideUp = "Slide Up": "Next clip slides in from below",
        SlideDown = "Slide Down": "Next clip slides in from above",
        RevealLeft = "Reveal Left": "This clip slides away to the left",
        RevealRight = "Reveal Right": "This clip slides away to the right",
        WhipLeft = "Whip Pan Left": "Fast pan with motion blur",
        WhipRight = "Whip Pan Right": "Fast pan with motion blur",
        BandSlide = "Band Slide": "Bands slide in from alternating sides",
        WhipUp = "Whip Pan Up": "Fast vertical pan with motion blur",
        WhipDown = "Whip Pan Down": "Fast vertical pan with motion blur",
        Swap = "Swap": "The two clips trade places",
    ],
    "Shapes" => [
        IrisRound = "Circle Open": "Next clip grows in a circle",
        CircleClose = "Circle Close": "This clip shrinks in a circle",
        IrisBox = "Box Open": "Next clip grows as a rectangle",
        IrisDiamond = "Diamond": "Next clip grows as a diamond",
        BarnDoorH = "Barn Doors": "Picture splits and opens left and right",
        BarnDoorV = "Barn Doors Vertical": "Picture splits and opens up and down",
        SplitH = "Split": "Next clip opens from the centre line",
        SplitV = "Split Vertical": "Next clip opens from the horizon",
        Heart = "Heart": "Next clip grows in a heart",
        Star = "Star": "Next clip grows in a star",
        Hexagon = "Hexagon": "Next clip grows in a hexagon",
        Triangle = "Triangle": "Next clip grows in a triangle",
        Plus = "Cross": "Next clip grows in a cross",
        Eye = "Eye": "Opens like an eye",
        Dots = "Dots": "Growing dots fill the picture",
        DiamondGrid = "Diamond Grid": "Growing diamonds fill the picture",
        RandomBlocks = "Random Blocks": "Blocks switch over in random order",
    ],
    "Zoom & Spin" => [
        ZoomIn = "Zoom In": "Push into the picture and through",
        ZoomOut = "Zoom Out": "Pull out of the picture",
        Spin = "Spin": "Turns away and the next clip turns in",
        SpinZoom = "Spin Zoom": "Rotating zoom blend",
        Roll = "Roll": "Next clip rolls in from the corner",
        Shrink = "Shrink": "This clip shrinks to the centre",
        Grow = "Grow": "Next clip grows from the centre",
        Squeeze = "Squeeze": "Squeezes sideways into the next clip",
        Stretch = "Stretch": "Stretches wide and blends",
    ],
    "Blur & Light" => [
        BlurDissolve = "Blur Dissolve": "Goes out of focus and blends",
        ZoomBlurIn = "Zoom Blur In": "Fast zoom with streaks into the next clip",
        ZoomBlurOut = "Zoom Blur Out": "Pulls back with streaks",
        SpinBlur = "Spin Blur": "Fast turn with rotational blur",
        LightFlash = "Exposure Flash": "Overexposes, then settles on the next clip",
        FilmBurn = "Film Burn": "Burning film light at the cut",
        LightLeak = "Light Leak": "Warm light washes over the cut",
    ],
    "Glitch & Distort" => [
        Glitch = "Glitch": "Digital errors flicker between the clips",
        RgbSplit = "RGB Split": "Colour channels pull apart and back",
        Pixelate = "Pixelate": "Turns into large pixels and back",
        Ripple = "Ripple": "Rings ripple through the picture",
        Wave = "Wave": "Wavy distortion between the clips",
        Swirl = "Swirl": "Twists into the next clip",
        Shake = "Shake": "Hard camera shake at the cut",
    ],
    "3D" => [
        CubeLeft = "Cube Left": "Turns like a cube to the left",
        CubeRight = "Cube Right": "Turns like a cube to the right",
        CubeUp = "Cube Up": "Turns like a cube upwards",
        CubeDown = "Cube Down": "Turns like a cube downwards",
        FlipH = "Flip": "Flips over like a card",
        FlipV = "Flip Vertical": "Flips over top to bottom",
        DoorOpen = "Door Open": "Swings open like a door",
        DoorClose = "Door Close": "Next clip swings shut like a door",
        FallBack = "Fall Back": "Tips over backwards",
        SwingIn = "Swing In": "Next clip swings down from the top",
    ],
}

impl TransitionKind {
    pub fn default_ease(self) -> Ease {
        use TransitionKind::*;
        match self {
            CrossDissolve | DipToBlack | DipToWhite | Crossfade => Ease::Linear,
            WhipLeft | WhipRight | WhipUp | WhipDown | ZoomBlurIn | ZoomBlurOut | SpinBlur | Shake => Ease::Sharp,
            GreyFade | DitherDissolve | LumaFade | BlurDissolve | FilmBurn | LightLeak | Glitch | RgbSplit | Pixelate => Ease::Linear,
            Roll => Ease::Out,
            _ => Ease::InOut,
        }
    }
}
