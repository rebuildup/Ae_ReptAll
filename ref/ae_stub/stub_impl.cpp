// ae_stub/stub_impl.cpp — stub suite implementations for the reference harness (ref/).
//
// SUBSTITUTED SUITE CALLS (all in legacy ReptAll.cpp, kept byte-identical; the
// AE suite machinery behind them is replaced by these stubs):
//   1. AEGP_ConvertEffectToCompTime  -> returns {0,1}
//   2. AEGP_GetEffectCamera          -> returns g_stub_config.camera_layerH
//   3. AEGP_GetLayerToWorldXform    -> copies g_stub_config.camera_matrix
//   4. AEGP_GetLayerStreamValue(ZOOM)-> returns g_stub_config.focal_length
//   5. FillMatteSuite2 fill/fill16/fill_float -> row-wise clear honoring rowbytes
//   6. PF_WorldSuite2 PF_GetPixelFormat -> returns g_stub_config.pixel_format
//   7. ANSICallbacksSuite1 sprintf  -> vsnprintf
//   8. PF_ABORT / ERR               -> no-op abort; ERR idiom unchanged
//   9. PF_REGISTER_EFFECT_EXT2      -> records identity into g_param_registry

#include "stub_config.h"
#include "AEGP_SuiteHandler.h"

#include <cstdarg>
#include <cstdio>
#include <cstring>

RefStubConfig g_stub_config;
RefParamRegistry g_param_registry;

void reptall_stub_reset(void)
{
	memset(&g_stub_config, 0, sizeof(g_stub_config));
	memset(&g_param_registry, 0, sizeof(g_param_registry));
	/* A_Matrix4 identity by default (mirrors AEFX_CLR_STRUCT usage: the legacy
	 * code clears it before calling GetLayerToWorldXform, so identity here is
	 * only a defensive default). */
	for (int r = 0; r < 4; r++) {
		for (int c = 0; c < 4; c++) {
			g_stub_config.camera_matrix.mat[r][c] = (r == c) ? 1.0 : 0.0;
		}
	}
	g_stub_config.pixel_format = PF_PixelFormat_ARGB32;
}

/* --- suite function bodies --- */

static A_Err stub_convert_effect_to_comp_time(PF_ExtendedRef, A_long, A_long, A_Time *t)
{
	if (t) {
		t->value = 0;
		t->scale = 1;
	}
	return A_Err_NONE;
}

static A_Err stub_get_effect_camera(PF_ExtendedRef, const A_Time *, AEGP_LayerH *h)
{
	if (h) *h = g_stub_config.camera_layerH;
	return A_Err_NONE;
}

static A_Err stub_get_layer_to_world_xform(AEGP_LayerH, const A_Time *, A_Matrix4 *m)
{
	if (m) *m = g_stub_config.camera_matrix;
	return A_Err_NONE;
}

static A_Err stub_get_layer_stream_value(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode,
	const A_Time *, A_Boolean, AEGP_StreamVal *v, A_long *)
{
	if (v) v->one_d = g_stub_config.focal_length;
	return A_Err_NONE;
}

static PF_Err stub_fill(void *, const PF_Pixel *clearP, const void *, PF_EffectWorld *w)
{
	if (!w || !w->data) return PF_Err_INTERNAL_STRUCT_DAMAGED;
	PF_Pixel c = clearP ? *clearP : PF_Pixel{0, 0, 0, 0};
	unsigned char bytes[4] = {c.alpha, c.red, c.green, c.blue};
	for (A_long y = 0; y < w->height; y++) {
		unsigned char *row = (unsigned char *)w->data + (size_t)y * (size_t)w->rowbytes;
		for (A_long x = 0; x < w->width; x++) {
			memcpy(row + (size_t)x * 4, bytes, 4);
		}
	}
	return PF_Err_NONE;
}

static PF_Err stub_fill16(void *, const PF_Pixel16 *clearP, const void *, PF_EffectWorld *w)
{
	if (!w || !w->data) return PF_Err_INTERNAL_STRUCT_DAMAGED;
	PF_Pixel16 c = clearP ? *clearP : PF_Pixel16{0, 0, 0, 0};
	unsigned short chans[4] = {c.alpha, c.red, c.green, c.blue};
	for (A_long y = 0; y < w->height; y++) {
		unsigned char *row = (unsigned char *)w->data + (size_t)y * (size_t)w->rowbytes;
		for (A_long x = 0; x < w->width; x++) {
			memcpy(row + (size_t)x * 8, chans, 8);
		}
	}
	return PF_Err_NONE;
}

static PF_Err stub_fill_float(void *, const PF_PixelFloat *clearP, const void *, PF_EffectWorld *w)
{
	if (!w || !w->data) return PF_Err_INTERNAL_STRUCT_DAMAGED;
	PF_PixelFloat c = clearP ? *clearP : PF_PixelFloat{0.0f, 0.0f, 0.0f, 0.0f};
	float chans[4] = {c.alpha, c.red, c.green, c.blue};
	for (A_long y = 0; y < w->height; y++) {
		unsigned char *row = (unsigned char *)w->data + (size_t)y * (size_t)w->rowbytes;
		for (A_long x = 0; x < w->width; x++) {
			memcpy(row + (size_t)x * 16, chans, 16);
		}
	}
	return PF_Err_NONE;
}

static PF_Err stub_get_pixel_format(PF_EffectWorld *, PF_PixelFormat *fmt)
{
	if (fmt) *fmt = g_stub_config.pixel_format;
	return PF_Err_NONE;
}

static char *stub_sprintf(char *dst, const char *fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	vsnprintf(dst, 256, fmt, ap);
	va_end(ap);
	return dst;
}

/* --- static suite instances referenced by AEGP_SuiteHandler --- */

ANSICallbacksSuite1 AEGP_SuiteHandler::g_stub_ansi = {stub_sprintf};
PFInterfaceSuite1 AEGP_SuiteHandler::g_stub_pf_interface = {
	stub_convert_effect_to_comp_time, stub_get_effect_camera};
AEGPLayerSuite5 AEGP_SuiteHandler::g_stub_layer = {stub_get_layer_to_world_xform};
AEGPStreamSuite2 AEGP_SuiteHandler::g_stub_stream = {stub_get_layer_stream_value};
FillMatteSuite2 AEGP_SuiteHandler::g_stub_fill_matte = {
	stub_fill, stub_fill16, stub_fill_float};
PF_WorldSuite2 AEGP_SuiteHandler::g_stub_world = {stub_get_pixel_format};

AEGP_SuiteHandler::AEGP_SuiteHandler(SPBasicSuite *)
{
	/* Suite instances are static; nothing to acquire. */
}

/* --- SPBasicSuite for PF_InData (RenderCopies uses it for the WorldSuite) --- */

static A_Err stub_acquire_suite(const char *, long, const void **suite)
{
	/* Only the WorldSuite is acquired directly via pica_basicP in the legacy
	 * code; point it at the same static instance the handler exposes. */
	*suite = AEGP_SuiteHandler::StubWorldSuite();
	return A_Err_NONE;
}

static A_Err stub_release_suite(const char *, long)
{
	return A_Err_NONE;
}

static SPBasicSuite g_basic_suite = {stub_acquire_suite, stub_release_suite};

extern "C" SPBasicSuite *reptall_stub_basic_suite(void)
{
	return &g_basic_suite;
}

/* --- registration + parameter recording (Param_Utils.h stub macros) --- */

extern "C" void reptall_stub_add_slider(const char *name, double a1, double a2,
	double a3, double a4, double dflt, long disk_id)
{
	if (g_param_registry.count >= REF_MAX_PARAMS) return;
	RefParamRecord *r = &g_param_registry.params[g_param_registry.count++];
	snprintf(r->name, sizeof(r->name), "%s", name ? name : "");
	snprintf(r->kind, sizeof(r->kind), "slider");
	r->arg1 = a1; r->arg2 = a2; r->arg3 = a3; r->arg4 = a4;
	r->dflt = dflt;
	r->precision = 0;
	r->slider_flags = 0;
	r->display_flags = 0;
	r->extra_flags = 0;
	r->disk_id = disk_id;
}

extern "C" void reptall_stub_add_float(const char *name, double a1, double a2,
	double a3, double a4, double dflt, long precision, long slider_flags,
	long display_flags, long disk_id)
{
	if (g_param_registry.count >= REF_MAX_PARAMS) return;
	RefParamRecord *r = &g_param_registry.params[g_param_registry.count++];
	snprintf(r->name, sizeof(r->name), "%s", name ? name : "");
	snprintf(r->kind, sizeof(r->kind), "float_slider");
	r->arg1 = a1; r->arg2 = a2; r->arg3 = a3; r->arg4 = a4;
	r->dflt = dflt;
	r->precision = precision;
	r->slider_flags = slider_flags;
	r->display_flags = display_flags;
	r->extra_flags = 0;
	r->disk_id = disk_id;
}

extern "C" void reptall_stub_add_float3(const char *name, double a1, double a2,
	double a3, double a4, double dflt, long precision, long slider_flags,
	long display_flags, long extra_flags, long disk_id)
{
	if (g_param_registry.count >= REF_MAX_PARAMS) return;
	RefParamRecord *r = &g_param_registry.params[g_param_registry.count++];
	snprintf(r->name, sizeof(r->name), "%s", name ? name : "");
	snprintf(r->kind, sizeof(r->kind), "float_slider");
	r->arg1 = a1; r->arg2 = a2; r->arg3 = a3; r->arg4 = a4;
	r->dflt = dflt;
	r->precision = precision;
	r->slider_flags = slider_flags;
	r->display_flags = display_flags;
	r->extra_flags = extra_flags;
	r->disk_id = disk_id;
}

extern "C" A_Err reptall_stub_register_effect(const char *name, const char *match_name,
	const char *category, const char * /*reserved_info*/, const char *entry_point,
	const char *support_url)
{
	snprintf(g_param_registry.register_name, sizeof(g_param_registry.register_name),
		"%s", name ? name : "");
	snprintf(g_param_registry.match_name, sizeof(g_param_registry.match_name),
		"%s", match_name ? match_name : "");
	snprintf(g_param_registry.category, sizeof(g_param_registry.category),
		"%s", category ? category : "");
	snprintf(g_param_registry.entry_point, sizeof(g_param_registry.entry_point),
		"%s", entry_point ? entry_point : "");
	snprintf(g_param_registry.support_url, sizeof(g_param_registry.support_url),
		"%s", support_url ? support_url : "");
	return A_Err_NONE;
}
