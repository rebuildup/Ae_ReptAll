// ae_stub/AEGP_SuiteHandler.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AEGP_SuiteHandler.h. Only the suite members the legacy ReptAll
// code calls are declared. AcquireSuite resolves to the stub implementations in
// ae_stub/stub_impl.cpp (substituted suite calls are listed in ref/README.md).
//
// Note: the accessor methods keep Adobe's idiom (method named after the suite
// typedef). Static members are declared first so the type names still resolve.
#ifndef AE_STUB_AEGP_SUITEHANDLER_H
#define AE_STUB_AEGP_SUITEHANDLER_H

#include "AE_GeneralPlug.h"
#include "AE_Effect.h"
#include "AE_EffectCBSuites.h"

/* ANSICallbacksSuite1 — sprintf as used by About(). */
typedef struct ANSICallbacksSuite1 {
	char *(*sprintf)(char *dst, const char *fmt, ...);
} ANSICallbacksSuite1;

/* PFInterfaceSuite1 — effect<->AEGP bridge used by the camera path. */
typedef struct PFInterfaceSuite1 {
	A_Err (*AEGP_ConvertEffectToCompTime)(PF_ExtendedRef effect_ref, A_long current_time,
		A_long time_scale, A_Time *comp_timePT);
	A_Err (*AEGP_GetEffectCamera)(PF_ExtendedRef effect_ref, const A_Time *comp_timePT,
		AEGP_LayerH *camera_layerH);
} PFInterfaceSuite1;

/* LayerSuite5 — camera layer-to-world transform. */
typedef struct AEGPLayerSuite5 {
	A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH layerH, const A_Time *comp_timePT,
		A_Matrix4 *xform);
} AEGPLayerSuite5;

/* StreamSuite2 — camera zoom (focal length) stream. */
typedef struct AEGPStreamSuite2 {
	A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH layerH, AEGP_LayerStream stream,
		AEGP_LTimeMode mode, const A_Time *timePT, A_Boolean return_deps,
		AEGP_StreamVal *valueP, A_long *depsP);
} AEGPStreamSuite2;

class AEGP_SuiteHandler {
private:
	/* Shared instances: the harness configures stub state before Render(). */
	static ANSICallbacksSuite1 g_stub_ansi;
	static PFInterfaceSuite1 g_stub_pf_interface;
	static AEGPLayerSuite5 g_stub_layer;
	static AEGPStreamSuite2 g_stub_stream;
	static FillMatteSuite2 g_stub_fill_matte;
	static PF_WorldSuite2 g_stub_world;

public:
	explicit AEGP_SuiteHandler(SPBasicSuite *basicP);

	ANSICallbacksSuite1 *ANSICallbacksSuite1() { return &g_stub_ansi; }
	PFInterfaceSuite1 *PFInterfaceSuite1() { return &g_stub_pf_interface; }
	AEGPLayerSuite5 *LayerSuite5() { return &g_stub_layer; }
	AEGPStreamSuite2 *StreamSuite2() { return &g_stub_stream; }
	FillMatteSuite2 *FillMatteSuite2() { return &g_stub_fill_matte; }
	PF_WorldSuite2 *WorldSuite2() { return &g_stub_world; }

	/* Access to the static world suite for the SPBasicSuite stub (the legacy
	 * kernel acquires kPFWorldSuite directly through pica_basicP). */
	static PF_WorldSuite2 *StubWorldSuite() { return &g_stub_world; }
};

#endif
