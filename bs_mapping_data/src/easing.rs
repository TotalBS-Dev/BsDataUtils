use std::f32::consts::{PI, FRAC_PI_2};

use serde::{Deserialize, Serialize};

macro_rules! easing {
    (
        $x:tt
        $( $display:literal : $sentinel:literal : $name:tt => $func:expr )*
    ) => {
        #[allow(non_camel_case_types)]
        #[cfg_attr(feature = "debug", derive(Debug))]
        #[derive(Serialize, Deserialize, Default, Hash, PartialEq, Eq, Copy, Clone)]
        #[repr(i8)]
        pub enum Easing {
            #[default] $(
            $name = $sentinel,
        )*}

        #[derive(Debug, thiserror::Error)]
        #[error("Unknown easing variant: {0}")]
        pub struct ParseEasingError(pub String);

        impl ::std::str::FromStr for Easing {
            type Err = ParseEasingError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( stringify!($name) => Ok(Self::$name), )*
                    _ => Err(ParseEasingError(s.to_owned())),
                }
            }
        }

        impl Easing {
            pub fn parse(s: &str) -> Option<Self> {
                s.parse().ok()
            }
            
            pub fn apply(&self, $x: f32) -> f32 {
                match self {$(
                    Self::$name => $func,
                )*}
            }

            pub fn data_name(&self) -> &'static str {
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
            pub fn display_name(&self) -> &'static str {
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

easing! {x
    "Step           ":  -1 : easeStep => if x >= 1. { 1. } else { 0. }
    "Linear         ":   0 : easeLinear => x
    "Quad       (I) ":   1 : easeInQuad => x * x
    "Quad        (O)":   2 : easeOutQuad => (2. - x) * x
    "Quad       (IO)":   3 : easeInOutQuad => { let x = x - 0.5; (x - x * x.abs()) * x. + 0.5 }
    "Sine       (I) ":   4 : easeInSine => 1. - (x * FRAC_PI_2).cos()
    "Sine        (O)":   5 : easeOutSine => (x * FRAC_PI_2).sin()
    "Sine       (IO)":   6 : easeInOutSine => -((x * PI).cos() - 1.) / 2.
    "Cubic      (I) ":   7 : easeInCubic => x*x*x
    "Cubic       (O)":   8 : easeOutCubic => { let x = 1. - x; 1. - (x*x*x) }
    "Cubic      (IO)":   9 : easeInOutCubic => { let f = x - 0.5; let x = f.abs(); ((4. * x - 6.) * x + 3.) * f + 0.5 }
    "Quart      (I) ":  10 : easeInQuart => x*x*x*x
    "Quart       (O)":  11 : easeOutQuart => 1. - (1. - x).powi(4)
    "Quart      (IO)":  12 : easeInOutQuart => { let f = x - 0.5; let x = f.abs(); (((x * -8. + 16.) * x - 12.) * x + 4.) * f + 0.5 }
    "Quint      (I) ":  13 : easeInQuint => x*x*x*x*x
    "Quint       (O)":  14 : easeOutQuint => { let x = 1. - x; 1. - (x*x*x*x*x) }
    "Quint      (IO)":  15 : easeInOutQuint => { let f = x - 0.5; let x = f.abs(); ((((x * 16. - 40.) * x + 40.) * x - 20.) * x + 5.) * f + 0.5 }
    "Expo       (I) ":  16 : easeInExpo => if x <= 0.0 { x } else { 2f32.powf(10. * x) * S1 - S1 }
    "Expo        (O)":  17 : easeOutExpo => if x > 1. { x } else { S2 - S2 * 2f32.powf(-10. * x) }
    "Expo       (IO)":  18 : easeInOutExpo => if x > 1. { x } else { let x = x * 20. - 10.; if x < 0. { 0.5 - (S3 - S3 * 2f32.powf(x)) } else { 0.5 + (S3 - S3 * 2f32.powf(-x)) } }
    "Circ       (I) ":  19 : easeInCirc => 1. - (1. - x * x).max(SQRT_FLOOR).sqrt()
    "Circ        (O)":  20 : easeOutCirc => ((2. - x) * x).max(SQRT_FLOOR).sqrt()
    "Circ       (IO)":  21 : easeInOutCirc => if x < 0.5 { 0.5 - (0.25 - x * x).max(SQRT_FLOOR).sqrt() } else { let x = x - 1.; 0.5 + (0.25 - x * x).max(SQRT_FLOOR).sqrt() }
    "Back       (I) ":  22 : easeInBack => C3 * x*x*x - C1 * x*x
    "Back        (O)":  23 : easeOutBack => 1. + C3 * (x - 1.).powi(3) + C1 * (x - 1.).powi(2)
    "Back       (IO)":  24 : easeInOutBack => if x < 0.5 { (2. * x).powi(2) * ((C2 + 1.) * 2. * x - C2) / 2. } else { ((2. * x - 2.).powi(2) * ((C2 + 1.) * (x * 2. - 2.) + C2) + 2.) / 2. }
    "Elastic    (I) ":  25 : easeInElastic => if x == 0. || x == 1. { x } else { -2f32.powf(10. * x - 10.) * ((x * 10. - 10.75) * C4).sin() }
    "Elastic     (O)":  26 : easeOutElastic => if x == 0. || x == 1. { x } else { 2f32.powf(-10. * x) * ((x * 10. - 0.75) * C4).sin() + 1. }
    "Elastic    (IO)":  27 : easeInOutElastic => { let s = ((20. * x - 11.125) * C5).sin(); if x == 0. || x == 1. { x } else if x < 0.5 { -(2f32.powf(20. * x - 10.) * s) / 2. } else { (2f32.powf(-20. * x + 10.) * s) / 2. + 1. } }
    "Bounce     (I) ":  28 : easeInBounce => 1. - Self::easeOutBounce.apply(1. - x)
    "Bounce      (O)":  29 : easeOutBounce => if x < 1. / D1 { N1 * x*x } else if x < 2. / D1 { N1 * (x - 1.5 / D1) * (x - 1.5 / D1) + 0.75 } else if x < 2.5 / D1 { N1 * (x - 2.25 / D1) * (x - 2.25 / D1) + 0.9375 } else { N1 * (x - 2.625 / D1) * (x - 2.625 / D1) + 0.984375 }
    "Bounce     (IO)":  30 : easeInOutBounce => if x < 0.5 { (1. - Self::easeOutBounce.apply(1. - 2. * x)) / 2. } else { (1. + Self::easeOutBounce.apply(2. * x - 1.)) / 2. }

    "BS Back    (IO)": 100 : easeBeatSaberInOutBack => Self::easeInOutBack.apply(x)
    "BS Elastic (IO)": 101 : easeBeatSaberInOutElastic => Self::easeInOutElastic.apply(x)
    "BS Bounce  (IO)": 102 : easeBeatSaberInOutBounce => Self::easeInOutBounce.apply(x)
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

impl TryFrom<i8> for Easing {
    type Error = super::BeatmapDataError;
    fn try_from(value: i8) -> Result<Self, Self::Error> {
        Ok(match value {
            -1..=30 | 100..=102 => unsafe { std::mem::transmute::<i8, Easing>(value) },
            _ => {
                return Err(super::BeatmapDataError::ToEnum {
                    enum_name: "Easing",
                    val: value as i32,
                });
            }
        })
    }
}

impl From<Easing> for i8 {
    fn from(value: Easing) -> Self {
        unsafe { std::mem::transmute::<Easing, i8>(value) }
    }
}
