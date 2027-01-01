//! render-core — pure render kernel for the ReptAll (3D Repeater) effect.
//!
//! Ported from the legacy C++ kernel (`ref/legacy/ReptAll.cpp` @ baseline
//! `44af0d364647fd9ff64f0817b65021e12fb42e1e`). Every arithmetic expression is
//! kept operation-for-operation identical to the legacy kernel so integer
//! depths (8/16bpp) render byte-identically; see `docs/spec/render-core-contract.md`.
//!
//! This crate must not depend on AE SDK types, FFI, or global mutable state.
//! All public entry points are pure functions over their arguments and are
//! safe to call concurrently (verified by `tests/concurrency.rs`).
//!
//! Depth conventions: logical 4-channel premultiplied; physical memory order
//! is AE-native (PF_Pixel = alpha, red, green, blue). No swizzle.
//! - 8bpp: 4 bytes/pixel, `u8` channels in `[0, 255]`
//! - 16bpp: 8 bytes/pixel, `u16` channels in `[0, 32768]` (AE 0..32768 scale)
//! - 32bpp: 16 bytes/pixel, `f32` channels in `[0, 1]`
//!
//! Floating point: the reference contract is the ref harness built with
//! `-ffp-contract=off`. Cross-platform bit-identity of the 32bpp path is NOT
//! guaranteed (the legacy kernel itself varies with FMA contraction);
//! 8/16bpp integer paths are contraction-insensitive and bit-identical.

pub mod kernel;
pub mod params;

/// Safe render entry: validates the `ImageView` invariants the kernel's
/// unchecked pixel accesses rely on, then dispatches to the kernel. The FFI
/// layer already validates every buffer before calling this, but safe callers
/// of render-core depend on this check for soundness
/// ([`RenderError::InvalidBuffer`]).
pub fn render(
    params: &CoreParams,
    input: &ImageView<'_>,
    output: &mut ImageViewMut<'_>,
) -> Result<(), RenderError> {
    if let Some(px) = pixel_size(input.depth) {
        if !validate_buffer_geometry(
            input.width,
            input.height,
            input.row_bytes,
            input.data.len(),
            px,
        ) || !validate_buffer_geometry(
            output.width,
            output.height,
            output.row_bytes,
            output.data.len(),
            px,
        ) {
            return Err(RenderError::InvalidBuffer);
        }
    }
    kernel::render(params, input, output)
}
pub use params::{CameraInfo, CoreParams, InvalidParams, MAX_COPIES};

/// Supported pixel depths.
pub const DEPTH_8: u8 = 8;
pub const DEPTH_16: u8 = 16;
pub const DEPTH_32: u8 = 32;

/// Bytes per pixel for a supported depth.
pub const fn pixel_size(depth: u8) -> Option<usize> {
    match depth {
        DEPTH_8 => Some(4),
        DEPTH_16 => Some(8),
        DEPTH_32 => Some(16),
        _ => None,
    }
}

/// Error returned by [`render`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// Parameter values failed validation (mirrors the legacy
    /// `PF_Err_BAD_CALLBACK_PARAM` checks in `Render()`).
    InvalidParams(InvalidParams),
    /// Input/output depth mismatch or an unsupported depth code.
    UnsupportedDepth,
    /// An [`ImageView`] invariant is violated: `row_bytes < width * px` or
    /// `data.len() < row_bytes * height` (checked arithmetic). The safe
    /// `render()` entry validates this so the kernel's unchecked pixel
    /// accesses stay sound for every safe caller.
    InvalidBuffer,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::InvalidParams(e) => write!(f, "invalid params: {e}"),
            RenderError::UnsupportedDepth => write!(f, "unsupported or mismatched depth"),
            RenderError::InvalidBuffer => {
                write!(f, "buffer geometry violates ImageView invariants")
            }
        }
    }
}

impl std::error::Error for RenderError {}

/// Buffer-geometry validation for the safe `render()` entry. Cold + outlined:
/// this must not perturb the kernel's hot loops' code layout (an inline form
/// of this check cost ~6% wall time on the paired bench).
#[cold]
#[inline(never)]
fn validate_buffer_geometry(
    width: u32,
    height: u32,
    row_bytes: usize,
    len: usize,
    px: usize,
) -> bool {
    row_bytes >= width as usize * px
        && match (row_bytes as u64).checked_mul(height as u64) {
            Some(need) => len as u64 >= need,
            None => false,
        }
}

/// Read-only view of a pixel buffer. `data` holds `row_bytes * height` bytes;
/// each row's first `width * pixel_size(depth)` bytes are pixels, the rest is
/// padding that render() never reads or writes.
#[derive(Clone, Copy, Debug)]
pub struct ImageView<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub depth: u8,
}

impl<'a> ImageView<'a> {
    /// Trusted constructor: the caller must uphold the invariants documented
    /// on the struct (`pixel_size(depth)` is `Some`, `row_bytes >=
    /// width * pixel_size(depth)`, `data.len() >= row_bytes * height`).
    /// Debug builds assert them; release builds trust them (the FFI layer
    /// validates every buffer before calling this, and `render()` re-checks
    /// at its safe entry — see `RenderError::InvalidBuffer`).
    pub fn new(data: &'a [u8], width: u32, height: u32, row_bytes: usize, depth: u8) -> Self {
        if cfg!(debug_assertions) {
            if let Some(px) = pixel_size(depth) {
                debug_assert!(row_bytes >= width as usize * px, "row_bytes < width * px");
                let need = (row_bytes as u64) * (height as u64);
                debug_assert!(
                    data.len() as u64 >= need,
                    "data shorter than row_bytes * height"
                );
            }
        }
        Self {
            data,
            width,
            height,
            row_bytes,
            depth,
        }
    }
}

/// Mutable counterpart of [`ImageView`]. Padding bytes are preserved.
#[derive(Debug)]
pub struct ImageViewMut<'a> {
    pub data: &'a mut [u8],
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub depth: u8,
}

impl<'a> ImageViewMut<'a> {
    /// Trusted constructor: same invariants as [`ImageView::new`].
    pub fn new(data: &'a mut [u8], width: u32, height: u32, row_bytes: usize, depth: u8) -> Self {
        if cfg!(debug_assertions) {
            if let Some(px) = pixel_size(depth) {
                debug_assert!(row_bytes >= width as usize * px, "row_bytes < width * px");
                let need = (row_bytes as u64) * (height as u64);
                debug_assert!(
                    data.len() as u64 >= need,
                    "data shorter than row_bytes * height"
                );
            }
        }
        Self {
            data,
            width,
            height,
            row_bytes,
            depth,
        }
    }
}
