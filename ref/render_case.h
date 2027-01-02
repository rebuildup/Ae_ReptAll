// ref/render_case.h — shared case plumbing for the reference harness.
// This header is included by translation units that first include the verbatim
// legacy kernel (legacy/ReptAll.cpp). It provides deterministic input generation
// and the legacy-path render driver used by golden generation, the stability
// check and the bench comparison library.
#ifndef REF_RENDER_CASE_H
#define REF_RENDER_CASE_H

#include <stdint.h>
#include <string.h>
#include <vector>

#include "legacy/ReptAll.h"
#include "../external/adobe-sdk-stubs/stub_config.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Parameters as consumed by the legacy kernel path (host-side unit conversion
 * already applied: slider -> int, float slider -> double).
 * opacity_start/opacity_end: the legacy ExtractParameters hardcodes both to
 * 100.0 (the ramp params were never registered in ParamsSetup), so the plain
 * Render() path never sees a gradient. They are honored by the DIRECT path
 * (ref_render_case_direct), which drives ComputeCopyTransforms +
 * SortCopiesByDepth + RenderCopies with a hand-built ReptAllState — the only
 * way to exercise the legacy opacity ramp (independent review, Major-2). */
typedef struct RefParams {
	int copies_x;
	double step_x;
	double step_y;
	double step_z;
	double step_rot_x;
	double step_rot_y;
	double step_rot_z;
	double step_scale;
	int has_camera;
	double cam_pos[3];
	double cam_fwd_raw[3]; /* raw forward vector; legacy negates mat[2][*] to get it */
	double focal_length;
	double opacity_start;
	double opacity_end;
} RefParams;

/* Depth codes matching the render-core contract. */
#define REF_DEPTH_8 8
#define REF_DEPTH_16 16
#define REF_DEPTH_32 32

/* --- deterministic pattern generation (documented in ref/README.md) --- */

static uint32_t ref_lcg_next(uint32_t *state)
{
	*state = *state * 1664525u + 1013904223u;
	return *state;
}

/* Fill a world (data may be offset inside a larger allocation; padding bytes
 * are left as-is so tests can assert stride preservation). */
static void ref_generate_pattern(void *data, long rowbytes, long width, long height,
	int depth, int pattern_id, uint32_t seed)
{
	uint32_t s = seed ? seed : 1;
	for (long y = 0; y < height; y++) {
		unsigned char *row = (unsigned char *)data + (size_t)y * (size_t)rowbytes;
		for (long x = 0; x < width; x++) {
			/* 8-bit source values, then exact conversions per depth. */
			unsigned a8, r8, g8, b8;
			long bx = x / 8, by = y / 8;
			if (pattern_id == 1) {
				/* sparse: mostly fully transparent with a few opaque blocks */
				if ((bx % 5) == 1 && (by % 4) == 2) {
					a8 = 255;
					r8 = ref_lcg_next(&s) & 0xFF;
					g8 = ref_lcg_next(&s) & 0xFF;
					b8 = ref_lcg_next(&s) & 0xFF;
				} else if ((bx % 7) == 3 && (by % 3) == 1) {
					a8 = 96 + ((x + y) % 160);
					r8 = (unsigned)((x * 7) & 0xFF);
					g8 = (unsigned)((y * 11) & 0xFF);
					b8 = (unsigned)(((x + y) * 3) & 0xFF);
				} else {
					a8 = 0;
					r8 = g8 = b8 = 0;
				}
			} else {
				/* pattern 0: gradient + blocks, mixed alpha including 0 and 255 */
				if (((bx + by) % 7) == 3) {
					a8 = 0;
				} else if (((x * 13 + y * 7) % 11) == 0) {
					a8 = 255;
				} else {
					a8 = 64 + (unsigned)(((x * 5 + y * 3) + (bx * by) % 3 * 16) % 128);
				}
				r8 = (unsigned)((x * 7) & 0xFF);
				g8 = (unsigned)((y * 11) & 0xFF);
				b8 = (unsigned)(((x + y) * 3) & 0xFF);
			}
			if (depth == REF_DEPTH_8) {
				unsigned char *px = row + (size_t)x * 4;
				px[0] = (unsigned char)a8;
				px[1] = (unsigned char)(r8 * a8 / 255u);
				px[2] = (unsigned char)(g8 * a8 / 255u);
				px[3] = (unsigned char)(b8 * a8 / 255u);
			} else if (depth == REF_DEPTH_16) {
				unsigned short *px = (unsigned short *)(row + (size_t)x * 8);
				unsigned a16 = (a8 * 32768u + 127u) / 255u;
				unsigned r16 = (r8 * 32768u + 127u) / 255u;
				unsigned g16 = (g8 * 32768u + 127u) / 255u;
				unsigned b16 = (b8 * 32768u + 127u) / 255u;
				px[0] = (unsigned short)a16;
				px[1] = (unsigned short)(r16 * a16 / 32768u);
				px[2] = (unsigned short)(g16 * a16 / 32768u);
				px[3] = (unsigned short)(b16 * a16 / 32768u);
			} else {
				float *px = (float *)(row + (size_t)x * 16);
				float a = (float)((a8 * 32768u + 127u) / 255u) / 32768.0f;
				float r = (float)((r8 * 32768u + 127u) / 255u) / 32768.0f;
				float g = (float)((g8 * 32768u + 127u) / 255u) / 32768.0f;
				float b = (float)((b8 * 32768u + 127u) / 255u) / 32768.0f;
				px[0] = a;
				px[1] = r * a;
				px[2] = g * a;
				px[3] = b * a;
			}
		}
	}
}

/* Deterministic pre-fill for output buffers so padding/origin bytes are stable
 * in dumps and preservation is observable. */
static void ref_prefill(void *data, size_t bytes, uint32_t seed)
{
	uint32_t s = seed ? seed : 1;
	unsigned char *p = (unsigned char *)data;
	for (size_t i = 0; i < bytes; i++) {
		p[i] = (unsigned char)(ref_lcg_next(&s) & 0xFF);
	}
}

/* Configure the AE stubs for a case and drive the verbatim legacy Render(). */
static int ref_render_case(const RefParams *p, void *in_data, long in_rowbytes,
	void *out_data, long out_rowbytes, long width, long height, int depth)
{
	/* stub configuration */
	reptall_stub_reset();
	if (p->has_camera) {
		g_stub_config.camera_layerH = (AEGP_LayerH)1;
		for (int r = 0; r < 4; r++) {
			for (int c = 0; c < 4; c++) {
				g_stub_config.camera_matrix.mat[r][c] = (r == c) ? 1.0 : 0.0;
			}
		}
		for (int i = 0; i < 3; i++) {
			g_stub_config.camera_matrix.mat[3][i] = p->cam_pos[i];
			g_stub_config.camera_matrix.mat[2][i] = -p->cam_fwd_raw[i];
		}
		g_stub_config.focal_length = p->focal_length;
	} else {
		g_stub_config.camera_layerH = NULL;
	}
	g_stub_config.pixel_format = (depth == REF_DEPTH_32) ? PF_PixelFormat_ARGB128
		: (depth == REF_DEPTH_16) ? PF_PixelFormat_ARGB64
		: PF_PixelFormat_ARGB32;

	/* worlds */
	PF_EffectWorld in_world, out_world;
	memset(&in_world, 0, sizeof(in_world));
	memset(&out_world, 0, sizeof(out_world));
	in_world.data = in_data;
	in_world.rowbytes = in_rowbytes;
	in_world.width = width;
	in_world.height = height;
	out_world.data = out_data;
	out_world.rowbytes = out_rowbytes;
	out_world.width = width;
	out_world.height = height;
	if (depth == REF_DEPTH_16) {
		out_world.flags = PF_WORLD_FLAG_DEEP;
	}

	/* params array using the LEGACY enum indices (legacy ReptAll.h snapshot). */
	PF_ParamDef params[24];
	memset(params, 0, sizeof(params));
	params[REPTALL_INPUT].u.ld = in_world;
	params[REPTALL_COPIES_X].u.sd.value = p->copies_x;
	params[REPTALL_STEP_X].u.fs_d.value = p->step_x;
	params[REPTALL_STEP_Y].u.fs_d.value = p->step_y;
	params[REPTALL_STEP_Z].u.fs_d.value = p->step_z;
	params[REPTALL_STEP_ROTATE_X].u.fs_d.value = p->step_rot_x;
	params[REPTALL_STEP_ROTATE_Y].u.fs_d.value = p->step_rot_y;
	params[REPTALL_STEP_ROTATE_Z].u.fs_d.value = p->step_rot_z;
	params[REPTALL_STEP_SCALE].u.fs_d.value = p->step_scale;

	PF_InData in_data_s;
	memset(&in_data_s, 0, sizeof(in_data_s));
	in_data_s.effect_ref = (void *)1;
	in_data_s.appl_id = 0x41754943; /* 'AuIC' — not Premiere */
	in_data_s.current_time = 0;
	in_data_s.time_scale = 1;
	{
		/* declared once at TU scope in harness_main.cpp / render_api.cpp:
		 * extern "C" SPBasicSuite *reptall_stub_basic_suite(void); */
		extern SPBasicSuite *reptall_stub_basic_suite(void);
		in_data_s.pica_basicP = reptall_stub_basic_suite();
	}


	PF_OutData out_data_s;
	memset(&out_data_s, 0, sizeof(out_data_s));

	PF_LayerDef output = out_world;
	PF_ParamDef *param_ptrs[24];
	for (int i = 0; i < 24; i++) {
		param_ptrs[i] = &params[i];
	}

	/* Render() is static inside the included legacy TU; this header is only
	 * included in translation units that first include legacy/ReptAll.cpp. */
	return Render(&in_data_s, &out_data_s, param_ptrs, &output);
}

/* Drive the legacy kernel PHASES directly (ComputeCopyTransforms +
 * SortCopiesByDepth + RenderCopies) with a hand-built ReptAllState.
 *
 * The plain Render() path cannot exercise the per-copy opacity ramp:
 * ExtractParameters hardcodes opacity_start/opacity_end to 100.0 (the ramp
 * params were never registered in ParamsSetup), so a gradient is unreachable
 * through AE parameters. This direct path is the only way to compare the
 * legacy ramp against the Rust core for the 不透明度勾配 verification
 * condition (Issue #4 / independent review Major-2). It mirrors Render()'s
 * sequence for everything except ExtractParameters, which it replaces with
 * the explicit state below (values copied from ExtractParameters' defaults,
 * then overridden with the RefParams fields).
 */
static int ref_render_case_direct(const RefParams *p, void *in_data, long in_rowbytes,
	void *out_data, long out_rowbytes, long width, long height, int depth)
{
	/* stub configuration — identical to ref_render_case */
	reptall_stub_reset();
	if (p->has_camera) {
		g_stub_config.camera_layerH = (AEGP_LayerH)1;
		for (int r = 0; r < 4; r++) {
			for (int c = 0; c < 4; c++) {
				g_stub_config.camera_matrix.mat[r][c] = (r == c) ? 1.0 : 0.0;
			}
		}
		for (int i = 0; i < 3; i++) {
			g_stub_config.camera_matrix.mat[3][i] = p->cam_pos[i];
			g_stub_config.camera_matrix.mat[2][i] = -p->cam_fwd_raw[i];
		}
		g_stub_config.focal_length = p->focal_length;
	} else {
		g_stub_config.camera_layerH = NULL;
	}
	g_stub_config.pixel_format = (depth == REF_DEPTH_32) ? PF_PixelFormat_ARGB128
		: (depth == REF_DEPTH_16) ? PF_PixelFormat_ARGB64
		: PF_PixelFormat_ARGB32;

	PF_EffectWorld in_world, out_world;
	memset(&in_world, 0, sizeof(in_world));
	memset(&out_world, 0, sizeof(out_world));
	in_world.data = in_data;
	in_world.rowbytes = in_rowbytes;
	in_world.width = width;
	in_world.height = height;
	out_world.data = out_data;
	out_world.rowbytes = out_rowbytes;
	out_world.width = width;
	out_world.height = height;
	if (depth == REF_DEPTH_16) {
		out_world.flags = PF_WORLD_FLAG_DEEP;
	}

	PF_InData in_data_s;
	memset(&in_data_s, 0, sizeof(in_data_s));
	in_data_s.effect_ref = (void *)1;
	in_data_s.appl_id = 0x41754943; /* 'AuIC' — not Premiere */
	in_data_s.current_time = 0;
	in_data_s.time_scale = 1;
	{
		extern SPBasicSuite *reptall_stub_basic_suite(void);
		in_data_s.pica_basicP = reptall_stub_basic_suite();
	}

	PF_OutData out_data_s;
	memset(&out_data_s, 0, sizeof(out_data_s));

	/* Hand-built state: ExtractParameters' defaults, then RefParams overrides.
	 * (All of these fields exist in ReptAllState; see legacy/ReptAll.h.) */
	ReptAllState state;
	state.Clear();
	state.copies[0] = p->copies_x;
	state.copies[1] = 1;
	state.copies[2] = 1;
	state.step_position[0] = p->step_x;
	state.step_position[1] = p->step_y;
	state.step_position[2] = p->step_z;
	state.step_rotation[0] = p->step_rot_x;
	state.step_rotation[1] = p->step_rot_y;
	state.step_rotation[2] = p->step_rot_z;
	state.step_scale = p->step_scale;
	state.opacity_start = p->opacity_start;
	state.opacity_end = p->opacity_end;
	/* camera_aware TRUE = ExtractParameters default; with no stub camera the
	 * kernel takes the camera-less path (depth = position z). */

	if (state.copies[0] < 1 || state.copies[0] > MAX_COPIES) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	std::vector<CopyTransform> transforms((size_t)state.copies[0]);
	A_long transformCount = 0;
	PF_Err err = ComputeCopyTransforms(&state, transforms.data(), &transformCount,
		&in_data_s);
	if (err) {
		return err;
	}

	SortCopiesByDepth(transforms.data(), transformCount, state.camera_aware);

	PF_LayerDef output = out_world;
	return RenderCopies(&in_data_s, &out_data_s, &state, transforms.data(),
		transformCount, &in_world, &output);
}

#ifdef __cplusplus
}
#endif

#endif
