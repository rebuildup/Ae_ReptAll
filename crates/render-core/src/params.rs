//! Kernel parameters for the ReptAll render core.
//!
//! These mirror the legacy `ReptAllState` after host-side extraction
//! (`ExtractParameters` + the camera block of `ComputeCopyTransforms` in
//! `ref/legacy/ReptAll.cpp`). Unit conversion (slider value, float slider
//! value) is already applied by the host; no AE fixed-point math lives here.

/// Maximum copy count per dimension, as in the legacy kernel (`MAX_COPIES`).
pub const MAX_COPIES: i32 = 1000;

/// Camera information extracted host-side (AEGP suite calls stay in the host).
/// `fwd_raw` is the raw camera forward vector: the legacy kernel computes it as
/// `-camera_matrix.mat[2][*]` and normalizes it itself; pass the negated matrix
/// row unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraInfo {
    pub has_camera: bool,
    pub pos: [f64; 3],
    pub fwd_raw: [f64; 3],
    pub focal_length: f64,
}

impl Default for CameraInfo {
    fn default() -> Self {
        Self {
            has_camera: false,
            pos: [0.0; 3],
            fwd_raw: [0.0; 3],
            focal_length: 0.0,
        }
    }
}

/// Kernel parameters (post unit-conversion).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreParams {
    /// Copies per axis. The host currently registers only Copies X; Y/Z are
    /// hardcoded to 1 there, but the kernel keeps the 3D loop as the legacy
    /// code did.
    pub copies: [i32; 3],
    /// Base (per-frame) transform. The host passes the legacy defaults
    /// (position/rotation 0, scale 100) until those params are registered.
    pub base_position: [f64; 3],
    pub base_rotation: [f64; 3],
    pub base_scale: f64,
    /// Per-copy step values.
    pub step_position: [f64; 3],
    pub step_rotation: [f64; 3],
    pub step_scale: f64,
    /// Opacity ramp (percent). Host passes 100/100 (legacy defaults).
    pub opacity_start: f64,
    pub opacity_end: f64,
    pub camera: CameraInfo,
}

impl Default for CoreParams {
    fn default() -> Self {
        Self {
            copies: [3, 1, 1],
            base_position: [0.0; 3],
            base_rotation: [0.0; 3],
            base_scale: 100.0,
            step_position: [0.0; 3],
            step_rotation: [0.0; 3],
            step_scale: 100.0,
            opacity_start: 100.0,
            opacity_end: 100.0,
            camera: CameraInfo::default(),
        }
    }
}

/// Parameter validation failure. Mirrors the legacy `Render()` guards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidParams {
    /// A copies axis is outside `1..=MAX_COPIES`.
    CopiesOutOfRange,
    /// `x*y*z` exceeds `MAX_COPIES` (or would overflow).
    TotalCopiesOutOfRange,
}

impl std::fmt::Display for InvalidParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InvalidParams::CopiesOutOfRange => {
                write!(f, "copies per axis must be within 1..={MAX_COPIES}")
            }
            InvalidParams::TotalCopiesOutOfRange => {
                write!(f, "total copy count exceeds {MAX_COPIES}")
            }
        }
    }
}

impl std::error::Error for InvalidParams {}

impl CoreParams {
    /// Validate exactly like the legacy `Render()` overflow checks.
    pub fn validate(&self) -> Result<(), InvalidParams> {
        for c in self.copies {
            if !(1..=MAX_COPIES).contains(&c) {
                return Err(InvalidParams::CopiesOutOfRange);
            }
        }
        let total_x = self.copies[0] as i64;
        let total_y = self.copies[1] as i64;
        let total_z = self.copies[2] as i64;
        let total_xy = total_x
            .checked_mul(total_y)
            .ok_or(InvalidParams::TotalCopiesOutOfRange)?;
        let total = total_xy
            .checked_mul(total_z)
            .ok_or(InvalidParams::TotalCopiesOutOfRange)?;
        if total > MAX_COPIES as i64 {
            return Err(InvalidParams::TotalCopiesOutOfRange);
        }
        Ok(())
    }
}
