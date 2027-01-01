use std::{
    error::Error,
    fmt::{Display, Formatter, Result},
};

/// A grid could not be constructed or a staged input was invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LightGridError {
    /// Empty dimensions, too many cells or coordinates outside the supported range.
    InvalidBounds,
    /// The initial cell buffers could not be reserved.
    AllocationFailed,
    /// Invalid point light radius or power.
    InvalidLight,
    /// Invalid ambient lighting or directional light ray.
    InvalidSky,
}

impl Display for LightGridError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.write_str(match self {
            Self::InvalidBounds => "invalid grid dimensions or bounds",
            Self::AllocationFailed => "could not reserve illumination grid buffers",
            Self::InvalidLight => "invalid light radius or power",
            Self::InvalidSky => "invalid daylight levels or sun ray",
        })
    }
}

impl Error for LightGridError {}
