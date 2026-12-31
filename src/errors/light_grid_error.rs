use std::{
    error::Error,
    fmt::{Display, Formatter, Result},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightGridError {
    /// Invalid point light radius or power.
    InvalidLight,
    /// Invalid ambient lighting or directional light ray.
    InvalidSky,
}

impl Display for LightGridError {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::InvalidLight => "invalid light radius or power",
            Self::InvalidSky => "invalid daylight levels or sun ray",
        })
    }
}

impl Error for LightGridError {}
