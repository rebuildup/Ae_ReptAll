// ae_stub/AE_EffectPixelFormat.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AE_EffectPixelFormat.h (PF_PixelFormat constants used by the kernel).
#ifndef AE_STUB_AE_EFFECTPIXELFORMAT_H
#define AE_STUB_AE_EFFECTPIXELFORMAT_H

typedef enum {
	PF_PixelFormat_INVALID = 0,
	PF_PixelFormat_ARGB32 = 1,
	PF_PixelFormat_ARGB64 = 2,
	PF_PixelFormat_ARGB128 = 3
} PF_PixelFormat;

#endif
