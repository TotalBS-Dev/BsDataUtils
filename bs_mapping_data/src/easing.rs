use std::f32::consts::{PI, FRAC_PI_2};

use serde::{Deserialize, Serialize};

macro_rules! easing {
    (
        $Easing:ident, $x:tt
        $( $display:literal : $sentinel:literal : $name:tt => $func:expr )*
    ) => {
        #[allow(non_camel_case_types)]
        #[cfg_attr(feature = "debug", derive(Debug))]
        #[derive(Serialize, Deserialize, Default, Hash, PartialEq, Eq, Copy, Clone)]
        #[repr(i16)]
        pub enum $Easing {
            #[default] $(
            $name = $sentinel,
        )*}

        impl ::std::str::FromStr for $Easing {
            type Err = ParseEasingError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( stringify!($name) => Ok(Self::$name), )*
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
                    Self::$name => stringify!($name),
                )*}
            }

            #[cfg(feature = "beatcraft")]
            pub fn iter_all() -> impl Iterator<Item = (&'static str, Self)> {
                [
                    $( ($display, Self::$name) ),*
                ].into_iter()
            }

            #[cfg(feature = "beatcraft")]
            pub const fn display_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $display,
                )*}
            }

        }
    };
    (
        $Easing:ident, $x:tt
        $( $display:literal : $name:tt => $func:expr )*
    ) => {
        #[allow(non_camel_case_types)]
        #[cfg_attr(feature = "debug", derive(Debug))]
        #[derive(Serialize, Deserialize, Default, Hash, PartialEq, Eq, Copy, Clone)]
        #[repr(C)]
        pub enum $Easing {
            #[default] $(
            $name,
        )*}

        impl ::std::str::FromStr for $Easing {
            type Err = ParseEasingError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( stringify!($name) => Ok(Self::$name), )*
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
                    Self::$name => stringify!($name),
                )*}
            }

            #[cfg(feature = "beatcraft")]
            pub fn iter_all() -> impl Iterator<Item = (&'static str, Self)> {
                [
                    $( ($display, Self::$name) ),*
                ].into_iter()
            }

            #[cfg(feature = "beatcraft")]
            pub const fn display_name(&self) -> &'static str {
                match self {$(
                    Self::$name => $display,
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
    "Step           ":  -1 : easeStep => if x >= 1. { 1. } else { 0. }
    "Linear         ":   0 : easeLinear => x
    "Quad       (I) ":   1 : easeInQuad => x * x
    "Quad        (O)":   2 : easeOutQuad => (2. - x) * x
    "Quad       (IO)":   3 : easeInOutQuad => { let x = x - 0.5; (x - x * x.abs()) * 2. + 0.5 }
    "Sine       (I) ":   4 : easeInSine => 1. - (x * FRAC_PI_2).cos()
    "Sine        (O)":   5 : easeOutSine => (x * FRAC_PI_2).sin()
    "Sine       (IO)":   6 : easeInOutSine => -((x * PI).cos() - 1.) / 2.
    "Cubic      (I) ":   7 : easeInCubic => x*x*x
    "Cubic       (O)":   8 : easeOutCubic => { let x = 1. - x; 1. - (x*x*x) }
    "Cubic      (IO)":   9 : easeInOutCubic => { let f = x - 0.5; let x = f.abs(); ((4. * x - 6.) * x + 3.) * f + 0.5 }
    "Quart      (I) ":  10 : easeInQuart => x*x*x*x
    "Quart       (O)":  11 : easeOutQuart => { let x = 1. - x; 1. - (x*x*x*x) }
    "Quart      (IO)":  12 : easeInOutQuart => { let f = x - 0.5; let x = f.abs(); (((x * -8. + 16.) * x - 12.) * x + 4.) * f + 0.5 }
    "Quint      (I) ":  13 : easeInQuint => x*x*x*x*x
    "Quint       (O)":  14 : easeOutQuint => { let x = 1. - x; 1. - (x*x*x*x*x) }
    "Quint      (IO)":  15 : easeInOutQuint => { let f = x - 0.5; let x = f.abs(); ((((x * 16. - 40.) * x + 40.) * x - 20.) * x + 5.) * f + 0.5 }
    "Expo       (I) ":  16 : easeInExpo => if x <= 0.0 { x } else { (10. * x).exp2() * S1 - S1 }
    "Expo        (O)":  17 : easeOutExpo => if x > 1. { x } else { S2 - S2 * (-10. * x).exp2() }
    "Expo       (IO)":  18 : easeInOutExpo => if x > 1. { x } else { let x = x * 20. - 10.; if x < 0. { 0.5 - (S3 - S3 * x.exp2()) } else { 0.5 + (S3 - S3 * (-x).exp2()) } }
    "Circ       (I) ":  19 : easeInCirc => 1. - (1. - x * x).max(SQRT_FLOOR).sqrt()
    "Circ        (O)":  20 : easeOutCirc => ((2. - x) * x).max(SQRT_FLOOR).sqrt()
    "Circ       (IO)":  21 : easeInOutCirc => if x < 0.5 { 0.5 - (0.25 - x * x).max(SQRT_FLOOR).sqrt() } else { let x = x - 1.; 0.5 + (0.25 - x * x).max(SQRT_FLOOR).sqrt() }
    "Back       (I) ":  22 : easeInBack => C3 * x*x*x - C1 * x*x
    "Back        (O)":  23 : easeOutBack => { let x = x - 1.; 1. + C3 * (x*x*x) + C1 * (x*x) }
    "Back       (IO)":  24 : easeInOutBack => if x < 0.5 { (2. * x).powi(2) * ((C2 + 1.) * 2. * x - C2) / 2. } else { ((2. * x - 2.).powi(2) * ((C2 + 1.) * (x * 2. - 2.) + C2) + 2.) / 2. }
    "Elastic    (I) ":  25 : easeInElastic => if x == 0. || x == 1. { x } else { -(10. * x - 10.).exp2() * ((x * 10. - 10.75) * C4).sin() }
    "Elastic     (O)":  26 : easeOutElastic => if x == 0. || x == 1. { x } else { (-10. * x).exp2() * ((x * 10. - 0.75) * C4).sin() + 1. }
    "Elastic    (IO)":  27 : easeInOutElastic => { let s = ((20. * x - 11.125) * C5).sin(); if x == 0. || x == 1. { x } else if x < 0.5 { -((20. * x - 10.).exp2() * s) / 2. } else { ((-20. * x + 10.).exp2() * s) / 2. + 1. } }
    "Bounce     (I) ":  28 : easeInBounce => 1. - Self::easeOutBounce.apply(1. - x)
    "Bounce      (O)":  29 : easeOutBounce => if x < 1. / D1 { N1 * x*x } else if x < 2. / D1 { N1 * (x - 1.5 / D1) * (x - 1.5 / D1) + 0.75 } else if x < 2.5 / D1 { N1 * (x - 2.25 / D1) * (x - 2.25 / D1) + 0.9375 } else { N1 * (x - 2.625 / D1) * (x - 2.625 / D1) + 0.984375 }
    "Bounce     (IO)":  30 : easeInOutBounce => if x < 0.5 { (1. - Self::easeOutBounce.apply(1. - 2. * x)) / 2. } else { (1. + Self::easeOutBounce.apply(2. * x - 1.)) / 2. }

    "BS Back    (IO)": 100 : easeBeatSaberInOutBack => if x < 0.517 { 5.014 * x * x * x } else { let x = 1.665 * (x - 0.4) - 1.; 1. + C3 * (x*x*x) + C1 * (x*x) }
    "BS Elastic (IO)": 101 : easeBeatSaberInOutElastic => if x < 0.3 { 37.037 * x * x * x } else { (-10. * (x - 0.2)).exp2() * (x * 10. * C4).sin() + 1. }
    "BS Bounce  (IO)": 102 : easeBeatSaberInOutBounce => if x < B2 {
        if x < B1 { 20.796 * x * x * x } else { let x = x - B4; 7.5625 * x * x + 0.75 }
    } else {
        if x < B3 { let x = x - B5; 7.5625 * x * x + 0.9375 } else { let x = x - (21. / 22.); 7.5625 * x * x + (63. / 64.) }
    }
}

easing! {NoodleEasing, x
    "Linear      ": easeLinear => x
    "Step        ": easeStep => x.floor()
    "Quad    (I )": easeInQuad => Easing::easeInQuad.apply(x)
    "Quad    ( O)": easeOutQuad => Easing::easeOutQuad.apply(x)
    "Quad    (IO)": easeInOutQuad => Easing::easeInOutQuad.apply(x)
    "Cubic   (I )": easeInCubic => Easing::easeInCubic.apply(x)
    "Cubic   ( O)": easeOutCubic => Easing::easeOutCubic.apply(x)
    "Cubic   (IO)": easeInOutCubic => Easing::easeInOutCubic.apply(x)
    "Quart   (I )": easeInQuart => Easing::easeInQuart.apply(x)
    "Quart   ( O)": easeOutQuart => Easing::easeOutQuart.apply(x)
    "Quart   (IO)": easeInOutQuart => Easing::easeInOutQuart.apply(x)
    "Quint   (I )": easeInQuint => Easing::easeInQuint.apply(x)
    "Quint   ( O)": easeOutQuint => Easing::easeOutQuint.apply(x)
    "Quint   (IO)": easeInOutQuint => Easing::easeInOutQuint.apply(x)
    "Sine    (I )": easeInSine => Easing::easeInSine.apply(x)
    "Sine    ( O)": easeOutSine => Easing::easeOutSine.apply(x)
    "Sine    (IO)": easeInOutSine => Easing::easeInOutSine.apply(x)
    "Circ    (I )": easeInCirc => Easing::easeInCirc.apply(x)
    "Circ    ( O)": easeOutCirc => Easing::easeOutCirc.apply(x)
    "Circ    (IO)": easeInOutCirc => Easing::easeInOutCirc.apply(x)
    "Expo    (I )": easeInExpo => Easing::easeInExpo.apply(x)
    "Expo    ( O)": easeOutExpo => Easing::easeOutExpo.apply(x)
    "Expo    (IO)": easeInOutExpo => Easing::easeInOutExpo.apply(x)

    "Elastic (I) ": easeInElastic => (13. * FRAC_PI_2 * x).sin() * (10. * (x - 1.)).exp2()
    "Elastic  (O)": easeOutElastic => ((-13. * FRAC_PI_2 * (x + 1.)).sin() * (-10. * x).exp2()) + 1.
    "Elastic (IO)": easeInOutElastic => if x < 0.5 { 0.5 * (13. * FRAC_PI_2 * (2. * x)).sin() * (10. * ((2. * x) - 1.)).exp2() } else { 0.5 * (((-13. * FRAC_PI_2 * (2. * x)).sin() * (-10. * ((2. * x) - 1.)).exp2()) + 2.) }
    "Back    (I) ": easeInBack => (x*x*x) - (x * (x * PI).sin())
    "Back     (O)": easeOutBack => { let x = 1. - x; 1. - ((x*x*x) - (x * (x * PI).sin())) }
    "Back    (IO)": easeInOutBack => if x < 0.5 { let x = 2. * x; 0.5 * ((x*x*x) - x * (x * PI).sin()) } else { let x = 1. - ((2. * x) - 1.); (0.5 * (1. - ((x * x * x) - (x * (x * PI).sin())))) + 0.5 }
    "Bounce  (I) ": easeInBounce => 1. - Self::easeOutBounce.apply(1. - x)
    "Bounce   (O)": easeOutBounce => {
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
    "Bounce  (IO)": easeInOutBounce => if x < 0.5 { 0.5 * Self::easeInBounce.apply(2. * x) } else { (0.5 * Self::easeOutBounce.apply((2. * x) - 1.)) + 0.5 }

}

impl Easing {
    /// Different parts of data will disagree on
    /// whether easeLinear or easeStep is the default,
    /// so methods for specifically those are provided too.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::easeStep)
    }

    pub const fn is_linear(&self) -> bool {
        matches!(self, Self::easeLinear)
    }
    pub const fn is_step(&self) -> bool {
        matches!(self, Self::easeStep)
    }

    pub const fn linear() -> Self {
        Self::easeLinear
    }
    pub const fn step() -> Self {
        Self::easeStep
    }

}

impl NoodleEasing {
    /// Different parts of data will disagree on
    /// whether easeLinear or easeStep is the default,
    /// so methods for specifically those are provided too.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::easeStep)
    }

    pub const fn is_linear(&self) -> bool {
        matches!(self, Self::easeLinear)
    }
    pub const fn is_step(&self) -> bool {
        matches!(self, Self::easeStep)
    }

    pub const fn linear() -> Self {
        Self::easeLinear
    }
    pub const fn step() -> Self {
        Self::easeStep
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
            NoodleEasing::easeStep => Self::easeStep,
            NoodleEasing::easeLinear => Self::easeLinear,
            NoodleEasing::easeInQuad => Self::easeInQuad,
            NoodleEasing::easeOutQuad => Self::easeOutQuad,
            NoodleEasing::easeInOutQuad => Self::easeInOutQuad,
            NoodleEasing::easeInSine => Self::easeInSine,
            NoodleEasing::easeOutSine => Self::easeOutSine,
            NoodleEasing::easeInOutSine => Self::easeInOutSine,
            NoodleEasing::easeInCubic => Self::easeInCubic,
            NoodleEasing::easeOutCubic => Self::easeOutCubic,
            NoodleEasing::easeInOutCubic => Self::easeInOutCubic,
            NoodleEasing::easeInQuart => Self::easeInQuart,
            NoodleEasing::easeOutQuart => Self::easeOutQuart,
            NoodleEasing::easeInOutQuart => Self::easeInOutQuart,
            NoodleEasing::easeInQuint => Self::easeInQuint,
            NoodleEasing::easeOutQuint => Self::easeOutQuint,
            NoodleEasing::easeInOutQuint => Self::easeInOutQuint,
            NoodleEasing::easeInExpo => Self::easeInExpo,
            NoodleEasing::easeOutExpo => Self::easeOutExpo,
            NoodleEasing::easeInOutExpo => Self::easeInOutExpo,
            NoodleEasing::easeInCirc => Self::easeInCirc,
            NoodleEasing::easeOutCirc => Self::easeOutCirc,
            NoodleEasing::easeInOutCirc => Self::easeInOutCirc,
            NoodleEasing::easeInBack => Self::easeInBack,
            NoodleEasing::easeOutBack => Self::easeOutBack,
            NoodleEasing::easeInOutBack => Self::easeInOutBack,
            NoodleEasing::easeInElastic => Self::easeInElastic,
            NoodleEasing::easeOutElastic => Self::easeOutElastic,
            NoodleEasing::easeInOutElastic => Self::easeInOutElastic,
            NoodleEasing::easeInBounce => Self::easeInBounce,
            NoodleEasing::easeOutBounce => Self::easeOutBounce,
            NoodleEasing::easeInOutBounce => Self::easeInOutBounce,
        }
    }
}

impl TryFrom<Easing> for NoodleEasing {
    type Error = ();
    fn try_from(value: Easing) -> Result<Self, Self::Error> {
        Ok(match value {
            Easing::easeStep => Self::easeStep,
            Easing::easeLinear => Self::easeLinear,
            Easing::easeInQuad => Self::easeInQuad,
            Easing::easeOutQuad => Self::easeOutQuad,
            Easing::easeInOutQuad => Self::easeInOutQuad,
            Easing::easeInSine => Self::easeInSine,
            Easing::easeOutSine => Self::easeOutSine,
            Easing::easeInOutSine => Self::easeInOutSine,
            Easing::easeInCubic => Self::easeInCubic,
            Easing::easeOutCubic => Self::easeOutCubic,
            Easing::easeInOutCubic => Self::easeInOutCubic,
            Easing::easeInQuart => Self::easeInQuart,
            Easing::easeOutQuart => Self::easeOutQuart,
            Easing::easeInOutQuart => Self::easeInOutQuart,
            Easing::easeInQuint => Self::easeInQuint,
            Easing::easeOutQuint => Self::easeOutQuint,
            Easing::easeInOutQuint => Self::easeInOutQuint,
            Easing::easeInExpo => Self::easeInExpo,
            Easing::easeOutExpo => Self::easeOutExpo,
            Easing::easeInOutExpo => Self::easeInOutExpo,
            Easing::easeInCirc => Self::easeInCirc,
            Easing::easeOutCirc => Self::easeOutCirc,
            Easing::easeInOutCirc => Self::easeInOutCirc,
            Easing::easeInBack => Self::easeInBack,
            Easing::easeOutBack => Self::easeOutBack,
            Easing::easeInOutBack => Self::easeInOutBack,
            Easing::easeInElastic => Self::easeInElastic,
            Easing::easeOutElastic => Self::easeOutElastic,
            Easing::easeInOutElastic => Self::easeInOutElastic,
            Easing::easeInBounce => Self::easeInBounce,
            Easing::easeOutBounce => Self::easeOutBounce,
            Easing::easeInOutBounce => Self::easeInOutBounce,
            Easing::easeBeatSaberInOutBack |
            Easing::easeBeatSaberInOutElastic |
            Easing::easeBeatSaberInOutBounce => return Err(()),
        })
    }
}

