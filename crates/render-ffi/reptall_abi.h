/* reptall_abi.h — C header for the ReptAll render-core staticlib (Issue #4).
 *
 * Kept in sync with crates/render-ffi/src/lib.rs (AcStatus / AcGeometry /
 * AcBuffer / AcParams / reptall_render_frame). The staticlib is built with
 * `cargo build --release` in the workspace root (see docs/build-rust-core.md) and linked
 * from the Win vcxproj / Mac XcodeGen project.
 *
 * Buffer conventions: logical 4-channel premultiplied; physical memory
 * order is AE-native (PF_Pixel = alpha, red, green, blue). No swizzle.
 *   depth  8: 4 bytes/pixel, u8 channels in [0, 255]
 *   depth 16: 8 bytes/pixel, u16 channels in [0, 32768] (AE 0..32768 scale)
 *   depth 32: 16 bytes/pixel, f32 channels in [0, 1]
 * row_bytes may include padding (>= width * pixel_size); padding is preserved.
 */

#ifndef REPTALL_FFI_H
#define REPTALL_FFI_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum ReptAllStatus {
    ReptAll_Ok = 0,
    ReptAll_NullArgument = 1,
    ReptAll_InvalidGeometry = 2,
    ReptAll_BufferTooSmall = 3,
    ReptAll_UnsupportedDepth = 4,
    ReptAll_Misaligned = 5,
    ReptAll_Aliased = 6,
    ReptAll_Overflow = 7,
    ReptAll_Panic = 8,
    ReptAll_Internal = 9
} ReptAllStatus;

typedef struct ReptAllGeometry {
    uint32_t width;
    uint32_t height;
    size_t row_bytes;
} ReptAllGeometry;

typedef struct ReptAllBuffer {
    unsigned char *ptr;
    ReptAllGeometry geom;
    uint8_t depth; /* 8 / 16 / 32 */
} ReptAllBuffer;

typedef struct ReptAllParams {
    int32_t copies[3];
    double base_position[3];
    double base_rotation[3];
    double base_scale;
    double step_position[3];
    double step_rotation[3];
    double step_scale;
    double opacity_start;
    double opacity_end;
    int32_t has_camera;
    double camera_pos[3];
    double camera_fwd_raw[3]; /* negated camera matrix row 2 (kernel normalizes) */
    double focal_length;
} ReptAllParams;

/* Render one frame. `temp` is unused by ReptAll; pass NULL. `err`, when
 * non-NULL, always receives the same value as the return value.
 * Returns ReptAll_Ok(0) on success. Buffers must not alias and must stay
 * valid and unmutated by other threads for the duration of the call. */
ReptAllStatus reptall_render_frame(const ReptAllParams *params,
                                   const ReptAllBuffer *input,
                                   ReptAllBuffer *output,
                                   ReptAllBuffer *temp,
                                   ReptAllStatus *err);

#ifdef __cplusplus
}
#endif

#endif /* REPTALL_FFI_H */
