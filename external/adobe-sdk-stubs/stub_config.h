// ae_stub/stub_config.h — harness-controlled stub state (ref/).
// The stub suite functions read this state; harness main configures it before
// calling the legacy Render(). Substituted suite calls are listed in ref/README.md.
#ifndef AE_STUB_STUB_CONFIG_H
#define AE_STUB_STUB_CONFIG_H

#include "AE_Effect.h"
#include "AE_GeneralPlug.h"
#include "AE_EffectCBSuites.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Parameter registration record (populated by the Param_Utils.h stub macros). */
typedef struct RefParamRecord {
	char name[256];
	char kind[32];      /* "slider" | "float_slider" */
	double arg1, arg2;  /* first min/max pair as written in ParamsSetup */
	double arg3, arg4;  /* second min/max pair as written in ParamsSetup */
	double dflt;
	long precision;
	long slider_flags;
	long display_flags;
	long extra_flags;   /* third flags slot (percent display) when present, else 0 */
	long disk_id;
} RefParamRecord;

#define REF_MAX_PARAMS 64

typedef struct RefParamRegistry {
	int count;
	RefParamRecord params[REF_MAX_PARAMS];
	char register_name[256];
	char match_name[256];
	char category[256];
	char entry_point[256];
	char support_url[256];
} RefParamRegistry;

/* Camera / world stub configuration. */
typedef struct RefStubConfig {
	AEGP_LayerH camera_layerH;   /* NULL = no camera */
	A_Matrix4 camera_matrix;
	double focal_length;
	PF_PixelFormat pixel_format; /* what PF_GetPixelFormat reports for the output */
} RefStubConfig;

extern RefStubConfig g_stub_config;
extern RefParamRegistry g_param_registry;

/* Reset to a no-camera, 8bpc default. */
void reptall_stub_reset(void);

#ifdef __cplusplus
}
#endif

#endif
