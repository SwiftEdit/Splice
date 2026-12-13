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
}

impl TransitionKind {
    pub fn default_ease(self) -> Ease {
        use TransitionKind::*;
        match self {
            CrossDissolve | DipToBlack | DipToWhite | Crossfade => Ease::Linear,
            WhipLeft | WhipRight => Ease::Sharp,
            Roll => Ease::Out,
            _ => Ease::InOut,
        }
    }
}
