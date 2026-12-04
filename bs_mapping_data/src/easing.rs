use std::f32::consts::{PI, FRAC_PI_2};

use serde::{Deserialize, Serialize};

macro_rules! easing {
    (
        $Easing:ident, $x:tt
        $( $display:literal : $sentinel:literal : $disp:literal : $name:tt => $func:expr )*
    ) => {
        #[cfg_attr(feature = "debug", derive(Debug))]
        #[derive(Serialize, Deserialize, Default, Hash, PartialEq, Eq, Copy, Clone)]
        #[serde(rename_all = "camelCase")]
        #[repr(i16)]
        pub enum $Easing {
            #[default] $(
            $name = $sentinel,
        )*}

        impl ::std::str::FromStr for $Easing {
            type Err = ParseEasingError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $disp => Ok(Self::$name), )*
                    _ => Err(ParseEasingError(s.to_owned())),
                }
            }
        }

        impl EasingFunction for $Easing {

            fn interpolate(&self, $x: f32) -> f32 {
                self.apply($x)
            }

        }

        impl $Easing {
            pub fn parse(s: &str) -> Option<Self> {
                s.parse().ok()
            }

            pub fn apply(&self, $x: f32) -> f32 {
                match self {$(
                    Self::$name => $func,
                )*}
            }

            pub const fn data_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $disp,
                )*}
            }

            #[cfg(feature = "beatcraft")]
            pub fn iter_all() -> impl Iterator<Item = Self> {
                [
                    $( Self::$name ),*
                ].into_iter()
            }

            #[cfg(feature = "beatcraft")]
            pub const fn display_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $display,
                )*}
            }

        }

        impl ::std::fmt::Display for $Easing {
            fn fmt(&self, f: &mut ::std::fmt::Formatter) -> ::std::fmt::Result {
                match self {$(
                    Self::$name => write!(f, stringify!($name)),
                )*}
            }
        }

    };
    (
        $Easing:ident, $x:tt
        $( $display:literal : $disp:literal : $name:tt => $func:expr )*
    ) => {
        #[cfg_attr(feature = "debug", derive(Debug))]
        #[derive(Serialize, Deserialize, Default, Hash, PartialEq, Eq, Copy, Clone)]
        #[serde(rename_all = "camelCase")]
        #[repr(C)]
        pub enum $Easing {
            #[default] $(
            $name,
        )*}

        impl ::std::str::FromStr for $Easing {
            type Err = ParseEasingError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $disp => Ok(Self::$name), )*
                    _ => Err(ParseEasingError(s.to_owned())),
                }
            }
        }

        impl EasingFunction for $Easing {

            fn interpolate(&self, $x: f32) -> f32 {
                self.apply($x)
            }

        }

        impl $Easing {
            pub fn parse(s: &str) -> Option<Self> {
                s.parse().ok()
            }

            pub fn apply(&self, $x: f32) -> f32 {
                match self {$(
                    Self::$name => $func,
                )*}
            }

            pub const fn data_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $disp,
                )*}
            }

            #[cfg(feature = "beatcraft")]
            pub fn iter_all() -> impl Iterator<Item = Self> {
                [
                    $( Self::$name ),*
                ].into_iter()
            }

            #[cfg(feature = "beatcraft")]
            pub const fn display_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $display,
                )*}
            }

        }

        impl ::std::fmt::Display for $Easing {
            fn fmt(&self, f: &mut ::std::fmt::Formatter) -> ::std::fmt::Result {
                match self {$(
                    Self::$name => write!(f, stringify!($name)),
                )*}
            }
        }
    };
}

const C1: f32 = 1.70158;
const C2: f32 = C1 * 1.525;
const C3: f32 = C1 + 1.;
const C4: f32 = (2. * PI) / 3.;
const C5: f32 = (2. * PI) / 4.5;
const N1: f32 = 7.5625;
const D1: f32 = 2.75;
const S1: f32 = 1. / 1023.;
const S2: f32 = 1024. / 1023.;
const S3: f32 = 512. / 1023.;
const SQRT_FLOOR: f32 = f32::from_bits(1);
const B1: f32 = 372. / 1023.;
const B2: f32 = 744. / 1023.;
const B3: f32 = 930. / 1023.;
const B4: f32 = 558. / 1023.;
const B5: f32 = 837. / 1023.;

#[derive(Debug, thiserror::Error)]
#[error("Unknown easing variant: {0}")]
pub struct ParseEasingError(pub String);

pub trait EasingFunction {
    fn interpolate(&self, x: f32) -> f32;
}

easing! {Easing, x
    "Step           ":  -1 : "easeStep" : EaseStep => if x >= 1. { 1. } else { 0. }
    "Linear         ":   0 : "easeLinear" : EaseLinear => x
    "Quad       (I) ":   1 : "easeInQuad" : EaseInQuad => x * x
    "Quad        (O)":   2 : "easeOutQuad" : EaseOutQuad => (2. - x) * x
    "Quad       (IO)":   3 : "easeInOutQuad" : EaseInOutQuad => { let x = x - 0.5; (x - x * x.abs()) * 2. + 0.5 }
    "Sine       (I) ":   4 : "easeInSine" : EaseInSine => 1. - (x * FRAC_PI_2).cos()
    "Sine        (O)":   5 : "easeOutSine" : EaseOutSine => (x * FRAC_PI_2).sin()
    "Sine       (IO)":   6 : "easeInOutSine" : EaseInOutSine => -((x * PI).cos() - 1.) / 2.
    "Cubic      (I) ":   7 : "easeInCubic" : EaseInCubic => x*x*x
    "Cubic       (O)":   8 : "easeOutCubic" : EaseOutCubic => { let x = 1. - x; 1. - (x*x*x) }
    "Cubic      (IO)":   9 : "easeInOutCubic" : EaseInOutCubic => { let f = x - 0.5; let x = f.abs(); ((4. * x - 6.) * x + 3.) * f + 0.5 }
    "Quart      (I) ":  10 : "easeInQuart" : EaseInQuart => x*x*x*x
    "Quart       (O)":  11 : "easeOutQuart" : EaseOutQuart => { let x = 1. - x; 1. - (x*x*x*x) }
    "Quart      (IO)":  12 : "easeInOutQuart" : EaseInOutQuart => { let f = x - 0.5; let x = f.abs(); (((x * -8. + 16.) * x - 12.) * x + 4.) * f + 0.5 }
    "Quint      (I) ":  13 : "easeInQuint" : EaseInQuint => x*x*x*x*x
    "Quint       (O)":  14 : "easeOutQuint" : EaseOutQuint => { let x = 1. - x; 1. - (x*x*x*x*x) }
    "Quint      (IO)":  15 : "easeInOutQuint" : EaseInOutQuint => { let f = x - 0.5; let x = f.abs(); ((((x * 16. - 40.) * x + 40.) * x - 20.) * x + 5.) * f + 0.5 }
    "Expo       (I) ":  16 : "easeInExpo" : EaseInExpo => if x <= 0.0 { x } else { (10. * x).exp2() * S1 - S1 }
    "Expo        (O)":  17 : "easeOutExpo" : EaseOutExpo => if x > 1. { x } else { S2 - S2 * (-10. * x).exp2() }
    "Expo       (IO)":  18 : "easeInOutExpo" : EaseInOutExpo => if x > 1. { x } else { let x = x * 20. - 10.; if x < 0. { 0.5 - (S3 - S3 * x.exp2()) } else { 0.5 + (S3 - S3 * (-x).exp2()) } }
    "Circ       (I) ":  19 : "easeInCirc" : EaseInCirc => 1. - (1. - x * x).max(SQRT_FLOOR).sqrt()
    "Circ        (O)":  20 : "easeOutCirc" : EaseOutCirc => ((2. - x) * x).max(SQRT_FLOOR).sqrt()
    "Circ       (IO)":  21 : "easeInOutCirc" : EaseInOutCirc => if x < 0.5 { 0.5 - (0.25 - x * x).max(SQRT_FLOOR).sqrt() } else { let x = x - 1.; 0.5 + (0.25 - x * x).max(SQRT_FLOOR).sqrt() }
    "Back       (I) ":  22 : "easeInBack" : EaseInBack => C3 * x*x*x - C1 * x*x
    "Back        (O)":  23 : "easeOutBack" : EaseOutBack => { let x = x - 1.; 1. + C3 * (x*x*x) + C1 * (x*x) }
    "Back       (IO)":  24 : "easeInOutBack" : EaseInOutBack => if x < 0.5 { (2. * x).powi(2) * ((C2 + 1.) * 2. * x - C2) / 2. } else { ((2. * x - 2.).powi(2) * ((C2 + 1.) * (x * 2. - 2.) + C2) + 2.) / 2. }
    "Elastic    (I) ":  25 : "easeInElastic" : EaseInElastic => if x == 0. || x == 1. { x } else { -(10. * x - 10.).exp2() * ((x * 10. - 10.75) * C4).sin() }
    "Elastic     (O)":  26 : "easeOutElastic" : EaseOutElastic => if x == 0. || x == 1. { x } else { (-10. * x).exp2() * ((x * 10. - 0.75) * C4).sin() + 1. }
    "Elastic    (IO)":  27 : "easeInOutElastic" : EaseInOutElastic => { let s = ((20. * x - 11.125) * C5).sin(); if x == 0. || x == 1. { x } else if x < 0.5 { -((20. * x - 10.).exp2() * s) / 2. } else { ((-20. * x + 10.).exp2() * s) / 2. + 1. } }
    "Bounce     (I) ":  28 : "easeInBounce" : EaseInBounce => 1. - Self::EaseOutBounce.apply(1. - x)
    "Bounce      (O)":  29 : "easeOutBounce" : EaseOutBounce => if x < 1. / D1 { N1 * x*x } else if x < 2. / D1 { N1 * (x - 1.5 / D1) * (x - 1.5 / D1) + 0.75 } else if x < 2.5 / D1 { N1 * (x - 2.25 / D1) * (x - 2.25 / D1) + 0.9375 } else { N1 * (x - 2.625 / D1) * (x - 2.625 / D1) + 0.984375 }
    "Bounce     (IO)":  30 : "easeInOutBounce" : EaseInOutBounce => if x < 0.5 { (1. - Self::EaseOutBounce.apply(1. - 2. * x)) / 2. } else { (1. + Self::EaseOutBounce.apply(2. * x - 1.)) / 2. }

    "BS Back    (IO)": 100 : "easeBeatSaberInOutBack" : EaseBeatSaberInOutBack => if x < 0.517 { 5.014 * x * x * x } else { let x = 1.665 * (x - 0.4) - 1.; 1. + C3 * (x*x*x) + C1 * (x*x) }
    "BS Elastic (IO)": 101 : "easeBeatSaberInOutElastic" : EaseBeatSaberInOutElastic => if x < 0.3 { 37.037 * x * x * x } else { (-10. * (x - 0.2)).exp2() * (x * 10. * C4).sin() + 1. }
    "BS Bounce  (IO)": 102 : "easeBeatSaberInOutBounce" : EaseBeatSaberInOutBounce => if x < B2 {
        if x < B1 { 20.796 * x * x * x } else { let x = x - B4; 7.5625 * x * x + 0.75 }
    } else {
        if x < B3 { let x = x - B5; 7.5625 * x * x + 0.9375 } else { let x = x - (21. / 22.); 7.5625 * x * x + (63. / 64.) }
    }
}

easing! {NoodleEasing, x
    "Linear      ": "easeLinear" : EaseLinear => x
    "Step        ": "easeStep" : EaseStep => x.floor()
    "Quad    (I )": "easeInQuad" : EaseInQuad => Easing::EaseInQuad.apply(x)
    "Quad    ( O)": "easeOutQuad" : EaseOutQuad => Easing::EaseOutQuad.apply(x)
    "Quad    (IO)": "easeInOutQuad" : EaseInOutQuad => Easing::EaseInOutQuad.apply(x)
    "Cubic   (I )": "easeInCubic" : EaseInCubic => Easing::EaseInCubic.apply(x)
    "Cubic   ( O)": "easeOutCubic" : EaseOutCubic => Easing::EaseOutCubic.apply(x)
    "Cubic   (IO)": "easeInOutCubic" : EaseInOutCubic => Easing::EaseInOutCubic.apply(x)
    "Quart   (I )": "easeInQuart" : EaseInQuart => Easing::EaseInQuart.apply(x)
    "Quart   ( O)": "easeOutQuart" : EaseOutQuart => Easing::EaseOutQuart.apply(x)
    "Quart   (IO)": "easeInOutQuart" : EaseInOutQuart => Easing::EaseInOutQuart.apply(x)
    "Quint   (I )": "easeInQuint" : EaseInQuint => Easing::EaseInQuint.apply(x)
    "Quint   ( O)": "easeOutQuint" : EaseOutQuint => Easing::EaseOutQuint.apply(x)
    "Quint   (IO)": "easeInOutQuint" : EaseInOutQuint => Easing::EaseInOutQuint.apply(x)
    "Sine    (I )": "easeInSine" : EaseInSine => Easing::EaseInSine.apply(x)
    "Sine    ( O)": "easeOutSine" : EaseOutSine => Easing::EaseOutSine.apply(x)
    "Sine    (IO)": "easeInOutSine" : EaseInOutSine => Easing::EaseInOutSine.apply(x)
    "Circ    (I )": "easeInCirc" : EaseInCirc => Easing::EaseInCirc.apply(x)
    "Circ    ( O)": "easeOutCirc" : EaseOutCirc => Easing::EaseOutCirc.apply(x)
    "Circ    (IO)": "easeInOutCirc" : EaseInOutCirc => Easing::EaseInOutCirc.apply(x)
    "Expo    (I )": "easeInExpo" : EaseInExpo => Easing::EaseInExpo.apply(x)
    "Expo    ( O)": "easeOutExpo" : EaseOutExpo => Easing::EaseOutExpo.apply(x)
    "Expo    (IO)": "easeInOutExpo" : EaseInOutExpo => Easing::EaseInOutExpo.apply(x)

    "Elastic (I) ": "easeInElastic" : EaseInElastic => (13. * FRAC_PI_2 * x).sin() * (10. * (x - 1.)).exp2()
    "Elastic  (O)": "easeOutElastic" : EaseOutElastic => ((-13. * FRAC_PI_2 * (x + 1.)).sin() * (-10. * x).exp2()) + 1.
    "Elastic (IO)": "easeInOutElastic" : EaseInOutElastic => if x < 0.5 { 0.5 * (13. * FRAC_PI_2 * (2. * x)).sin() * (10. * ((2. * x) - 1.)).exp2() } else { 0.5 * (((-13. * FRAC_PI_2 * (2. * x)).sin() * (-10. * ((2. * x) - 1.)).exp2()) + 2.) }
    "Back    (I) ": "easeInBack" : EaseInBack => (x*x*x) - (x * (x * PI).sin())
    "Back     (O)": "easeOutBack" : EaseOutBack => { let x = 1. - x; 1. - ((x*x*x) - (x * (x * PI).sin())) }
    "Back    (IO)": "easeInOutBack" : EaseInOutBack => if x < 0.5 { let x = 2. * x; 0.5 * ((x*x*x) - x * (x * PI).sin()) } else { let x = 1. - ((2. * x) - 1.); (0.5 * (1. - ((x * x * x) - (x * (x * PI).sin())))) + 0.5 }
    "Bounce  (I) ": "easeInBounce" : EaseInBounce => 1. - Self::EaseOutBounce.apply(1. - x)
    "Bounce   (O)": "easeOutBounce" : EaseOutBounce => {
        let mut y = (121. / 16.) * x * x;
        let q1 = x - (6. / 11.);
        let b = (363. / 40.) * q1 * q1 + (7. / 10.);
        y = if b < y { b } else { y };
        let q2 = x - (179. / 220.);
        let c = (4356. / 361.) * q2 * q2 + (91. / 100.);
        y = if c < y { c } else { y };
        let q3 = x - (19. / 20.);
        let d = (54. / 5.) * q3 * q3 + (973. / 1000.);
        if d < y { d } else { y }
    }
    "Bounce  (IO)": "easeInOutBounce" : EaseInOutBounce => if x < 0.5 { 0.5 * Self::EaseInBounce.apply(2. * x) } else { (0.5 * Self::EaseOutBounce.apply((2. * x) - 1.)) + 0.5 }

}

impl Easing {
    /// Different parts of data will disagree on
    /// whether easeLinear or easeStep is the default,
    /// so methods for specifically those are provided too.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::EaseStep)
    }

    pub const fn is_linear(&self) -> bool {
        matches!(self, Self::EaseLinear)
    }
    pub const fn is_step(&self) -> bool {
        matches!(self, Self::EaseStep)
    }

    pub const fn linear() -> Self {
        Self::EaseLinear
    }
    pub const fn step() -> Self {
        Self::EaseStep
    }

}

impl NoodleEasing {
    /// Different parts of data will disagree on
    /// whether easeLinear or easeStep is the default,
    /// so methods for specifically those are provided too.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::EaseStep)
    }

    pub const fn is_linear(&self) -> bool {
        matches!(self, Self::EaseLinear)
    }
    pub const fn is_step(&self) -> bool {
        matches!(self, Self::EaseStep)
    }

    pub const fn linear() -> Self {
        Self::EaseLinear
    }
    pub const fn step() -> Self {
        Self::EaseStep
    }

}

impl TryFrom<i16> for Easing {
    type Error = super::BeatmapDataError;
    fn try_from(value: i16) -> Result<Self, Self::Error> {
        Ok(match value {
            -1..=30 | 100..=102 => unsafe { std::mem::transmute::<i16, Easing>(value) },
            _ => {
                return Err(super::BeatmapDataError::ToEnum {
                    enum_name: "Easing",
                    val: value as i32,
                });
            }
        })
    }
}

impl From<Easing> for i16 {
    fn from(value: Easing) -> Self {
        unsafe { std::mem::transmute::<Easing, i16>(value) }
    }
}

impl From<NoodleEasing> for Easing {
    fn from(value: NoodleEasing) -> Self {
        match value {
            NoodleEasing::EaseStep => Self::EaseStep,
            NoodleEasing::EaseLinear => Self::EaseLinear,
            NoodleEasing::EaseInQuad => Self::EaseInQuad,
            NoodleEasing::EaseOutQuad => Self::EaseOutQuad,
            NoodleEasing::EaseInOutQuad => Self::EaseInOutQuad,
            NoodleEasing::EaseInSine => Self::EaseInSine,
            NoodleEasing::EaseOutSine => Self::EaseOutSine,
            NoodleEasing::EaseInOutSine => Self::EaseInOutSine,
            NoodleEasing::EaseInCubic => Self::EaseInCubic,
            NoodleEasing::EaseOutCubic => Self::EaseOutCubic,
            NoodleEasing::EaseInOutCubic => Self::EaseInOutCubic,
            NoodleEasing::EaseInQuart => Self::EaseInQuart,
            NoodleEasing::EaseOutQuart => Self::EaseOutQuart,
            NoodleEasing::EaseInOutQuart => Self::EaseInOutQuart,
            NoodleEasing::EaseInQuint => Self::EaseInQuint,
            NoodleEasing::EaseOutQuint => Self::EaseOutQuint,
            NoodleEasing::EaseInOutQuint => Self::EaseInOutQuint,
            NoodleEasing::EaseInExpo => Self::EaseInExpo,
            NoodleEasing::EaseOutExpo => Self::EaseOutExpo,
            NoodleEasing::EaseInOutExpo => Self::EaseInOutExpo,
            NoodleEasing::EaseInCirc => Self::EaseInCirc,
            NoodleEasing::EaseOutCirc => Self::EaseOutCirc,
            NoodleEasing::EaseInOutCirc => Self::EaseInOutCirc,
            NoodleEasing::EaseInBack => Self::EaseInBack,
            NoodleEasing::EaseOutBack => Self::EaseOutBack,
            NoodleEasing::EaseInOutBack => Self::EaseInOutBack,
            NoodleEasing::EaseInElastic => Self::EaseInElastic,
            NoodleEasing::EaseOutElastic => Self::EaseOutElastic,
            NoodleEasing::EaseInOutElastic => Self::EaseInOutElastic,
            NoodleEasing::EaseInBounce => Self::EaseInBounce,
            NoodleEasing::EaseOutBounce => Self::EaseOutBounce,
            NoodleEasing::EaseInOutBounce => Self::EaseInOutBounce,
        }
    }
}

impl TryFrom<Easing> for NoodleEasing {
    type Error = ();
    fn try_from(value: Easing) -> Result<Self, Self::Error> {
        Ok(match value {
            Easing::EaseStep => Self::EaseStep,
            Easing::EaseLinear => Self::EaseLinear,
            Easing::EaseInQuad => Self::EaseInQuad,
            Easing::EaseOutQuad => Self::EaseOutQuad,
            Easing::EaseInOutQuad => Self::EaseInOutQuad,
            Easing::EaseInSine => Self::EaseInSine,
            Easing::EaseOutSine => Self::EaseOutSine,
            Easing::EaseInOutSine => Self::EaseInOutSine,
            Easing::EaseInCubic => Self::EaseInCubic,
            Easing::EaseOutCubic => Self::EaseOutCubic,
            Easing::EaseInOutCubic => Self::EaseInOutCubic,
            Easing::EaseInQuart => Self::EaseInQuart,
            Easing::EaseOutQuart => Self::EaseOutQuart,
            Easing::EaseInOutQuart => Self::EaseInOutQuart,
            Easing::EaseInQuint => Self::EaseInQuint,
            Easing::EaseOutQuint => Self::EaseOutQuint,
            Easing::EaseInOutQuint => Self::EaseInOutQuint,
            Easing::EaseInExpo => Self::EaseInExpo,
            Easing::EaseOutExpo => Self::EaseOutExpo,
            Easing::EaseInOutExpo => Self::EaseInOutExpo,
            Easing::EaseInCirc => Self::EaseInCirc,
            Easing::EaseOutCirc => Self::EaseOutCirc,
            Easing::EaseInOutCirc => Self::EaseInOutCirc,
            Easing::EaseInBack => Self::EaseInBack,
            Easing::EaseOutBack => Self::EaseOutBack,
            Easing::EaseInOutBack => Self::EaseInOutBack,
            Easing::EaseInElastic => Self::EaseInElastic,
            Easing::EaseOutElastic => Self::EaseOutElastic,
            Easing::EaseInOutElastic => Self::EaseInOutElastic,
            Easing::EaseInBounce => Self::EaseInBounce,
            Easing::EaseOutBounce => Self::EaseOutBounce,
            Easing::EaseInOutBounce => Self::EaseInOutBounce,
            Easing::EaseBeatSaberInOutBack |
            Easing::EaseBeatSaberInOutElastic |
            Easing::EaseBeatSaberInOutBounce => return Err(()),
        })
    }
}

