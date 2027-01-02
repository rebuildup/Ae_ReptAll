// ae_stub/AE_Effect.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AE_Effect.h (core effect types). Only symbols referenced by the
// legacy ReptAll sources are defined. Base scalar types come from AE_GeneralPlug.h
// (as in the real SDK include order). Substitutions are recorded in ref/README.md.
#ifndef AE_STUB_AE_EFFECT_H
#define AE_STUB_AE_EFFECT_H

#include <stddef.h>
#include <string.h>
#include <climits>

#include "AE_GeneralPlug.h"
#include "AE_EffectPixelFormat.h"

/* PF_Boolean mirrors Adobe: a distinct name over A_Boolean. */
typedef A_Boolean PF_Boolean;

/* Adobe fixed and floating types */
typedef double PF_FpLong;       /* Adobe: 64-bit double */
typedef float PF_FpShort;       /* Adobe: 32-bit float */
typedef double PF_FpFloat;

/* --- errors --- */
typedef A_long PF_Err;
#define PF_Err_NONE 0
#define PF_Err_OUT_OF_MEMORY 1
#define PF_Err_INTERNAL_STRUCT_DAMAGED 2
#define PF_Err_INVALID_CALLBACK_PARAM 3
#define PF_Err_BAD_CALLBACK_PARAM PF_Err_INVALID_CALLBACK_PARAM
#define PF_Err_INVALID_CALLBACK 5
#define PF_Err_USER_ABORTED 6

/* --- commands --- */
typedef enum {
	PF_Cmd_ABOUT = 0,
	PF_Cmd_GLOBAL_SETUP = 1,
	PF_Cmd_PARAMS_SETUP = 2,
	PF_Cmd_DO_DIALOG = 3,
	PF_Cmd_RENDER = 4
} PF_Cmd;

/* --- pixels (memory channel order: alpha, red, green, blue) --- */
typedef struct PF_Pixel {
	A_u_char alpha;
	A_u_char red;
	A_u_char green;
	A_u_char blue;
} PF_Pixel;

typedef struct PF_Pixel16 {
	A_u_short alpha;
	A_u_short red;
	A_u_short green;
	A_u_short blue;
} PF_Pixel16;

typedef struct PF_PixelFloat {
	PF_FpShort alpha;
	PF_FpShort red;
	PF_FpShort green;
	PF_FpShort blue;
} PF_PixelFloat;

/* AEFX_ChannelDepthTpl.h constants (kept here + AEFX_ChannelDepthTpl.h for include parity) */
#define PF_MAX_CHAN8 255
#define PF_MAX_CHAN16 32768
#define PF_MAX_CHAN32 1.0

/* --- worlds --- */
/* Stub convention: `flags` bit0 = deep (16bpc). Real AE derives this from the
 * world; the harness sets it directly. Substituted symbol: PF_WORLD_IS_DEEP. */
typedef struct PF_EffectWorld {
	void *data;
	A_long rowbytes;
	A_long width;
	A_long height;
	A_long flags;
} PF_EffectWorld;

typedef PF_EffectWorld PF_LayerDef;
#define PF_WORLD_FLAG_DEEP 0x02
#define PF_WORLD_IS_DEEP(w) ((((w))->flags & PF_WORLD_FLAG_DEEP) != 0)

/* --- parameter definitions (subset: slider + float slider + layer) --- */
typedef struct PF_SliderDef {
	A_long value;
} PF_SliderDef;

typedef struct PF_FSliderDef {
	PF_FpLong value;
} PF_FSliderDef;

typedef union PF_ParamVal {
	PF_LayerDef ld;
	PF_SliderDef sd;
	PF_FSliderDef fs_d;
} PF_ParamVal;

typedef struct PF_ParamDef {
	PF_ParamVal u;
} PF_ParamDef;

/* --- in/out data --- */
typedef struct PF_InData {
	void *effect_ref;
	A_long appl_id;            /* four-char code; stub harness sets a non-Premiere id */
	A_long current_time;
	A_long time_scale;
	SPBasicSuite *pica_basicP;
} PF_InData;

typedef struct PF_OutData {
	char return_msg[256];
	A_long my_version;
	A_long out_flags;
	A_long out_flags2;
	A_long num_params;
} PF_OutData;

/* --- out flags used by the legacy code --- */
#define PF_OutFlag_DEEP_COLOR_AWARE 0x02000000L
#define PF_OutFlag2_I_USE_3D_CAMERA 0x00000002L
#define PF_OutFlag2_I_USE_3D_LIGHTS 0x00000004L

/* --- precision / display flags used by ParamsSetup --- */
#define PF_Precision_TENTHS 1
#define PF_ValueDisplayFlag_PERCENT 0x00000001L

/* --- version --- */
#define PF_Stage_DEVELOP 0
#define PF_VERSION(major, minor, bug, stage, build) \
	((((A_long)(major) & 0xFFFF) << 16) | (((A_long)(minor) & 0x0F) << 12) | \
	(((A_long)(bug) & 0x0F) << 8) | (((A_long)(stage) & 0x0F) << 4) | ((A_long)(build) & 0x0F))

/* --- macros --- */
/* Adobe: PF_ABORT checks the user-abort callback via in_data. Stub: no host, no abort. */
#define PF_ABORT(in_dataP) (PF_Err_NONE)

/* Adobe: ERR() short-circuit assignment idiom. */
#define ERR(expr) do { if (err == PF_Err_NONE) err = (expr); } while (0)

/* AEFX_CLR_STRUCT: zero a struct. Adobe defines this in AE_Macros.h. */
#ifndef AEFX_CLR_STRUCT
#define AEFX_CLR_STRUCT(x) memset(&(x), 0, sizeof(x))
#endif

#endif
