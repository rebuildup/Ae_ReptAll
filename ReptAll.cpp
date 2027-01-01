/*******************************************************************/
/*                                                                 */
/*                      ADOBE CONFIDENTIAL                         */
/*                   _ _ _ _ _ _ _ _ _ _ _ _ _                     */
/*                                                                 */
/* Copyright 2007-2023 Adobe Inc.                                  */
/* All Rights Reserved.                                            */
/*                                                                 */
/* NOTICE:  All information contained herein is, and remains the   */
/* property of Adobe Inc. and its suppliers, if                    */
/* any.  The intellectual and technical concepts contained         */
/* herein are proprietary to Adobe Inc. and its                    */
/* suppliers and may be covered by U.S. and Foreign Patents,       */
/* patents in process, and are protected by trade secret or        */
/* copyright law.  Dissemination of this information or            */
/* reproduction of this material is strictly forbidden unless      */
/* prior written permission is obtained from Adobe Inc.            */
/* Incorporated.                                                   */
/*                                                                 */
/*******************************************************************/

/*	ReptAll.cpp	
	
	3D Repeater - A plugin that creates multiple copies of a layer
	with incremental 3D transforms, optionally using camera information.
	
	Based on Skeleton sample, with 3D camera/light support from Resizer sample.
	
	Revision History

	Version		Change												Engineer	Date
	=======		======												========	======
	1.0			Initial 3D Repeater implementation						2024

*/

#include "ReptAll.h"
#include <cmath>
#include <algorithm>
#include <vector>
#include <cfloat>
#include "AE_EffectPixelFormat.h"
#include "reptall_ffi.h" // Rust render core C ABI (Issue #4)

#ifdef _MSC_VER
// Suppress C4984: 'if constexpr' is a C++17 language extension
#pragma warning(disable : 4984)
// Suppress C4244: conversion from PF_FpLong (double) to PF_FpShort (float)
// This is safe for floating-point color channel assignments
#pragma warning(disable : 4244)
#elif defined(__clang__)
// Suppress Clang warnings (used by Mac/Linux builds)
#pragma clang diagnostic push
// Suppress -Wc++17-extensions: 'if constexpr' is a C++17 language extension
#pragma clang diagnostic ignored "-Wc++17-extensions"
// Suppress -Wfloat-conversion: conversion from double to float in color assignments
#pragma clang diagnostic ignored "-Wfloat-conversion"
// Suppress -Wunused-variable: template parameters may not be used in all instantiations
#pragma clang diagnostic ignored "-Wunused-variable"
#endif

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

// Maximum copy count to prevent performance issues
#define MAX_COPIES 1000

static PF_Err 
About (	
	PF_InData		*in_data,
	PF_OutData		*out_data,
	PF_ParamDef		*params[],
	PF_LayerDef		*output )
{
	AEGP_SuiteHandler suites(in_data->pica_basicP);
	
	suites.ANSICallbacksSuite1()->sprintf(
        out_data->return_msg,
        "%s v%d.%d\r%s",
        STR(StrID_Name),
        MAJOR_VERSION,
        MINOR_VERSION,
        STR(StrID_Description));
        
	return PF_Err_NONE;
}

static PF_Err 
GlobalSetup (	
	PF_InData		*in_data,
	PF_OutData		*out_data,
	PF_ParamDef		*params[],
	PF_LayerDef		*output )
{
	out_data->my_version = PF_VERSION(	MAJOR_VERSION, 
										MINOR_VERSION,
										BUG_VERSION, 
										STAGE_VERSION, 
										BUILD_VERSION);

	out_data->out_flags =  PF_OutFlag_DEEP_COLOR_AWARE;
	
	// 3D camera/light support - always enabled
	// PiPL flags (0x1400): I_USE_3D_CAMERA | I_USE_3D_LIGHTS
	out_data->out_flags2 = PF_OutFlag2_I_USE_3D_CAMERA |
						   PF_OutFlag2_I_USE_3D_LIGHTS;
	
	return PF_Err_NONE;
}

static PF_Err 
ParamsSetup (	
	PF_InData		*in_data,
	PF_OutData		*out_data,
	PF_ParamDef		*params[],
	PF_LayerDef		*output )
{
	PF_Err		err		= PF_Err_NONE;
	PF_ParamDef	def;	

	// Copies X - number of copies in X direction
	AEFX_CLR_STRUCT(def);
	PF_ADD_SLIDER(	STR(StrID_CopiesX_Param_Name), 
					REPTALL_COUNT_MIN, 
					REPTALL_COUNT_MAX, 
					REPTALL_COUNT_MIN, 
					REPTALL_COUNT_MAX, 
					REPTALL_COUNT_DFLT,
					COPIES_X_DISK_ID);

	// Step X
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepX_Param_Name), 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_X_DISK_ID);

	// Step Y
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepY_Param_Name), 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_Y_DISK_ID);

	// Step Z
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepZ_Param_Name), 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_MIN, 
							REPTALL_TRANSLATE_MAX, 
							REPTALL_TRANSLATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_Z_DISK_ID);

	// Step Rotate X
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepRotateX_Param_Name), 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_ROTATE_X_DISK_ID);

	// Step Rotate Y
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepRotateY_Param_Name), 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_ROTATE_Y_DISK_ID);

	// Step Rotate Z
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepRotateZ_Param_Name), 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_MIN, 
							REPTALL_ROTATE_MAX, 
							REPTALL_ROTATE_DFLT,
							PF_Precision_TENTHS,
							0,
							0,
							STEP_ROTATE_Z_DISK_ID);

	// Step Scale
	AEFX_CLR_STRUCT(def);
	PF_ADD_FLOAT_SLIDERX(	STR(StrID_StepScale_Param_Name), 
							REPTALL_SCALE_MIN, 
							REPTALL_SCALE_MAX, 
							REPTALL_SCALE_MIN, 
							REPTALL_SCALE_MAX, 
							REPTALL_SCALE_DFLT,
							PF_Precision_TENTHS,
							0,
							PF_ValueDisplayFlag_PERCENT,
							STEP_SCALE_DISK_ID);

	out_data->num_params = REPTALL_NUM_PARAMS;
	
	return err;
}


// ============================================================================
// PHASE 1: Extract all parameters from UI into ReptAllState
// ============================================================================
PF_Err
ExtractParameters(
	PF_InData		*in_data,
	PF_ParamDef		*params[],
	ReptAllState	*outState)
{
	PF_Err err = PF_Err_NONE;

	if (!params || !outState) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	// Initialize state to defaults
	outState->Clear();

	// Validate required parameters
	if (!params[REPTALL_INPUT] || !params[REPTALL_COPIES_X] ||
		!params[REPTALL_STEP_X] || !params[REPTALL_STEP_Y] ||
		!params[REPTALL_STEP_Z] || !params[REPTALL_STEP_ROTATE_X] ||
		!params[REPTALL_STEP_ROTATE_Y] || !params[REPTALL_STEP_ROTATE_Z] ||
		!params[REPTALL_STEP_SCALE]) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	// Extract 3D grid count (currently only X supported, Y/Z reserved for future)
	outState->copies[0] = params[REPTALL_COPIES_X]->u.sd.value;
	outState->copies[1] = 1;  // Y dimension - future expansion
	outState->copies[2] = 1;  // Z dimension - future expansion

	// Extract step parameters
	outState->step_position[0] = params[REPTALL_STEP_X]->u.fs_d.value;
	outState->step_position[1] = params[REPTALL_STEP_Y]->u.fs_d.value;
	outState->step_position[2] = params[REPTALL_STEP_Z]->u.fs_d.value;
	outState->step_rotation[0] = params[REPTALL_STEP_ROTATE_X]->u.fs_d.value;
	outState->step_rotation[1] = params[REPTALL_STEP_ROTATE_Y]->u.fs_d.value;
	outState->step_rotation[2] = params[REPTALL_STEP_ROTATE_Z]->u.fs_d.value;

	// Extract scale step (uniform)
	outState->step_scale = params[REPTALL_STEP_SCALE]->u.fs_d.value;

	// Set defaults for other parameters (will be exposed in future parameters)
	outState->offset = 0.0;
	for (int i = 0; i < 3; i++) {
		outState->anchor[i] = 0.0;
		outState->position[i] = 0.0;
		outState->rotation[i] = 0.0;
	}
	outState->scale = 100.0;
	outState->opacity_start = 100.0;
	outState->opacity_end = 100.0;
	outState->camera_aware = TRUE;
	outState->composite_mode = 0;

	return err;
}
// ============================================================================
// Camera acquisition (host-side). Moved verbatim from the legacy
// ComputeCopyTransforms: AEGP suite calls stay in the host layer; the raw
// matrix values are handed to the Rust render core, which owns the forward
// normalization, per-copy stepping, depth sort and compositing
// (core/render-core, C ABI: core/render-ffi).
// ============================================================================
static void
AcquireCamera(
	PF_InData			*in_data,
	const ReptAllState	*state,
	ReptAllParams		*rp)
{
	AEGP_SuiteHandler suites(in_data->pica_basicP);

	rp->has_camera = 0;
	rp->camera_pos[0] = rp->camera_pos[1] = rp->camera_pos[2] = 0.0;
	/* raw forward: legacy computed camera_fwd = -camera_matrix.mat[2][*];
	 * the core reproduces that negation-free contract by receiving mat[2][*]
	 * unchanged negated here and normalizing on its side. */
	rp->camera_fwd_raw[0] = rp->camera_fwd_raw[1] = rp->camera_fwd_raw[2] = 0.0;
	rp->focal_length = 0.0;

	if (!state->camera_aware || in_data->appl_id == 'PrMr') {
		return;
	}

	A_Time comp_timeT = {0, 1};
	AEGP_LayerH camera_layerH = NULL;

	PF_Err err = PF_Err_NONE;
	ERR(suites.PFInterfaceSuite1()->AEGP_ConvertEffectToCompTime(
		in_data->effect_ref,
		in_data->current_time,
		in_data->time_scale,
		&comp_timeT));
	if (!err) {
		ERR(suites.PFInterfaceSuite1()->AEGP_GetEffectCamera(
			in_data->effect_ref,
			&comp_timeT,
			&camera_layerH));
	}

	if (camera_layerH && !err) {
		A_Matrix4 camera_matrix;
		AEFX_CLR_STRUCT(camera_matrix);

		ERR(suites.LayerSuite5()->AEGP_GetLayerToWorldXform(
			camera_layerH,
			&comp_timeT,
			&camera_matrix));

		if (!err) {
			AEGP_StreamVal stream_val;
			AEFX_CLR_STRUCT(stream_val);

			ERR(suites.StreamSuite2()->AEGP_GetLayerStreamValue(
				camera_layerH,
				AEGP_LayerStream_ZOOM,
				AEGP_LTimeMode_CompTime,
				&comp_timeT,
				FALSE,
				&stream_val,
				NULL));

			if (!err) {
				rp->focal_length = stream_val.one_d;
			}

			rp->camera_pos[0] = camera_matrix.mat[3][0];
			rp->camera_pos[1] = camera_matrix.mat[3][1];
			rp->camera_pos[2] = camera_matrix.mat[3][2];

			/* raw forward vector = -mat[2][*] (normalization happens in the core) */
			rp->camera_fwd_raw[0] = -camera_matrix.mat[2][0];
			rp->camera_fwd_raw[1] = -camera_matrix.mat[2][1];
			rp->camera_fwd_raw[2] = -camera_matrix.mat[2][2];

			rp->has_camera = 1;
		}
	}
}

// ============================================================================
// MAIN RENDER FUNCTION - host orchestration; the kernel lives in Rust
// ============================================================================
static PF_Err
Render (
	PF_InData		*in_data,
	PF_OutData		*out_data,
	PF_ParamDef		*params[],
	PF_LayerDef		*output )
{
	PF_Err				err			= PF_Err_NONE;

	// Validate inputs
	if (!params || !output) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	// Get source layer
	PF_EffectWorld *srcP = &params[REPTALL_INPUT]->u.ld;
	if (!srcP || !srcP->data || !output->data) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	// ========================================================================
	// PHASE 1: Extract parameters from UI
	// ========================================================================
	ReptAllState state;
	state.Clear();

	ERR(ExtractParameters(in_data, params, &state));
	if (err) return err;

	// ========================================================================
	// PHASE 2: Validate copy counts (unchanged legacy guards)
	// ========================================================================
	A_long totalX = state.copies[0];
	A_long totalY = state.copies[1];
	A_long totalZ = state.copies[2];

	if (totalX < 1 || totalX > MAX_COPIES ||
		totalY < 1 || totalY > MAX_COPIES ||
		totalZ < 1 || totalZ > MAX_COPIES) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	if (totalX > 0 && totalY > LONG_MAX / totalX) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}
	A_long totalXY = totalX * totalY;

	if (totalXY > 0 && totalZ > LONG_MAX / totalXY) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	A_long totalCopies = totalXY * totalZ;

	if (totalCopies > MAX_COPIES) {
		return PF_Err_BAD_CALLBACK_PARAM;
	}

	// ========================================================================
	// PHASE 3: Detect output depth (unchanged legacy detection)
	// ========================================================================
	PF_Boolean deepB = PF_WORLD_IS_DEEP(output);
	PF_Boolean floatB = FALSE;

	PF_PixelFormat pixfmt = PF_PixelFormat_INVALID;
	PF_WorldSuite2 *world_suiteP = NULL;
	A_Err suite_err = in_data->pica_basicP->AcquireSuite(
		kPFWorldSuite,
		kPFWorldSuiteVersion2,
		(const void**)&world_suiteP);

	if (suite_err == A_Err_NONE && world_suiteP) {
		PF_Err fmt_err = world_suiteP->PF_GetPixelFormat(output, &pixfmt);
		if (fmt_err == PF_Err_NONE && pixfmt == PF_PixelFormat_ARGB128) {
			floatB = TRUE;
		}
	}

	int depth = floatB ? 32 : (deepB ? 16 : 8);

	// ========================================================================
	// PHASE 4: Camera acquisition (host-side AEGP calls)
	// ========================================================================
	ReptAllParams rp;
	AEFX_CLR_STRUCT(rp);
	rp.copies[0] = totalX;
	rp.copies[1] = totalY;
	rp.copies[2] = totalZ;
	rp.base_position[0] = state.position[0];
	rp.base_position[1] = state.position[1];
	rp.base_position[2] = state.position[2];
	rp.base_rotation[0] = state.rotation[0];
	rp.base_rotation[1] = state.rotation[1];
	rp.base_rotation[2] = state.rotation[2];
	rp.base_scale = state.scale;
	rp.step_position[0] = state.step_position[0];
	rp.step_position[1] = state.step_position[1];
	rp.step_position[2] = state.step_position[2];
	rp.step_rotation[0] = state.step_rotation[0];
	rp.step_rotation[1] = state.step_rotation[1];
	rp.step_rotation[2] = state.step_rotation[2];
	rp.step_scale = state.step_scale;
	rp.opacity_start = state.opacity_start;
	rp.opacity_end = state.opacity_end;

	AcquireCamera(in_data, &state, &rp);

	// ========================================================================
	// PHASE 5: Render through the Rust core (reptall_render_frame).
	// The legacy per-row PF_ABORT could not survive the frame-level C ABI;
	// abort responsiveness is now per frame (documented in
	// docs/spec/render-core-contract.md and ADR-0004).
	// ========================================================================
	ReptAllBuffer inBuf;
	AEFX_CLR_STRUCT(inBuf);
	inBuf.ptr = (unsigned char*)srcP->data;
	inBuf.geom.width = (uint32_t)srcP->width;
	inBuf.geom.height = (uint32_t)srcP->height;
	inBuf.geom.row_bytes = (size_t)srcP->rowbytes;
	inBuf.depth = (uint8_t)depth;

	ReptAllBuffer outBuf;
	AEFX_CLR_STRUCT(outBuf);
	outBuf.ptr = (unsigned char*)output->data;
	outBuf.geom.width = (uint32_t)output->width;
	outBuf.geom.height = (uint32_t)output->height;
	outBuf.geom.row_bytes = (size_t)output->rowbytes;
	outBuf.depth = (uint8_t)depth;

	ReptAllStatus ac_err = ReptAll_Ok;
	ReptAllStatus st = reptall_render_frame(&rp, &inBuf, &outBuf, NULL, &ac_err);
	if (st != ReptAll_Ok) {
		// Status mapping: see docs/spec/render-core-contract.md. Param ranges
		// were validated above, so any failure here is a buffer/depth/geometry
		// problem the host cannot recover from.
		return PF_Err_INTERNAL_STRUCT_DAMAGED;
	}

	return err;
}




extern "C" DllExport
PF_Err PluginDataEntryFunction2(
	PF_PluginDataPtr inPtr,
	PF_PluginDataCB2 inPluginDataCallBackPtr,
	SPBasicSuite* inSPBasicSuitePtr,
	const char* inHostName,
	const char* inHostVersion)
{
	PF_Err result = PF_Err_INVALID_CALLBACK;

	result = PF_REGISTER_EFFECT_EXT2(
		inPtr,
		inPluginDataCallBackPtr,
		"ReptAll", // Name
		"361do ReptAll", // Match Name
		"361do_plugins", // Category
		AE_RESERVED_INFO, // Reserved Info
		"EffectMain",	// Entry point
		"https://github.com/rebuildup/Ae_ReptAll");	// support URL

	return result;
}


PF_Err
EffectMain(
	PF_Cmd			cmd,
	PF_InData		*in_data,
	PF_OutData		*out_data,
	PF_ParamDef		*params[],
	PF_LayerDef		*output,
	void			*extra)
{
	PF_Err		err = PF_Err_NONE;

	// PF_Err is NOT meant to be thrown as exception - return errors directly
	switch (cmd) {
		case PF_Cmd_ABOUT:
			err = About(in_data,
						out_data,
						params,
						output);
			break;

		case PF_Cmd_GLOBAL_SETUP:
			err = GlobalSetup(in_data,
								out_data,
								params,
								output);
			break;

		case PF_Cmd_PARAMS_SETUP:
			err = ParamsSetup(in_data,
								out_data,
								params,
								output);
			break;

		case PF_Cmd_RENDER:
			err = Render(in_data,
						out_data,
						params,
						output);
			break;
	}

	return err;
}

#ifdef __clang__
#pragma clang diagnostic pop
#endif
