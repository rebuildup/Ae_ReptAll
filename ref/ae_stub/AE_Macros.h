// ae_stub/AE_Macros.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AE_Macros.h (AEFX_CLR_STRUCT and friends; ERR/PF_ABORT live in
// the AE_Effect.h stub).
#ifndef AE_STUB_AE_MACROS_H
#define AE_STUB_AE_MACROS_H

#ifndef AEFX_CLR_STRUCT
#define AEFX_CLR_STRUCT(x) memset(&(x), 0, sizeof(x))
#endif

/* MIN / MAX as Adobe defines them in AE_Macros.h (used by the legacy kernel's
 * clamp expressions; evaluation form preserved for bit-identical results). */
#ifndef MIN
#define MIN(a, b) (((b) < (a)) ? (b) : (a))
#endif
#ifndef MAX
#define MAX(a, b) (((b) > (a)) ? (b) : (a))
#endif

#endif
