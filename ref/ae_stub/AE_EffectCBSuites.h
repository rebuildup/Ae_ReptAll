// ae_stub/AE_EffectCBSuites.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AE_EffectCBSuites.h (suite selectors and the FillMatteSuite2 /
// PF_WorldSuite2 shapes as called by the legacy kernel).
#ifndef AE_STUB_AE_EFFECTCBSUITES_H
#define AE_STUB_AE_EFFECTCBSUITES_H

#include "AE_Effect.h"

/* Suite selectors used by the legacy code. */
#define kPFWorldSuite "PF World Suite"
#define kPFWorldSuiteVersion2 2

/* PF_WorldSuite2 — only PF_GetPixelFormat is called. */
typedef struct PF_WorldSuite2 {
	PF_Err (*PF_GetPixelFormat)(PF_EffectWorld *worldP, PF_PixelFormat *pixel_formatP);
} PF_WorldSuite2;

/* FillMatteSuite2 — fill / fill16 / fill_float with the call shapes used by
 * RenderCopies (clear-to-transparent). Stub implementation honors rowbytes. */
typedef struct FillMatteSuite2 {
	PF_Err (*fill)(void *ref, const PF_Pixel *clearP, const void *maskP, PF_EffectWorld *worldP);
	PF_Err (*fill16)(void *ref, const PF_Pixel16 *clearP, const void *maskP, PF_EffectWorld *worldP);
	PF_Err (*fill_float)(void *ref, const PF_PixelFloat *clearP, const void *maskP, PF_EffectWorld *worldP);
} FillMatteSuite2;

#endif
