// ae_stub/Param_Utils.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe Param_Utils.h. PF_ADD_SLIDER / PF_ADD_FLOAT_SLIDERX record
// registration data into g_param_registry instead of touching AE callback data.
// The legacy ParamsSetup body is compiled verbatim against these macros.
#ifndef AE_STUB_PARAM_UTILS_H
#define AE_STUB_PARAM_UTILS_H

#ifdef __cplusplus
extern "C" {
#endif

void reptall_stub_add_slider(const char *name, double a1, double a2, double a3,
	double a4, double dflt, long disk_id);
void reptall_stub_add_float(const char *name, double a1, double a2, double a3,
	double a4, double dflt, long precision, long slider_flags,
	long display_flags, long disk_id);
void reptall_stub_add_float3(const char *name, double a1, double a2, double a3,
	double a4, double dflt, long precision, long slider_flags,
	long display_flags, long extra_flags, long disk_id);

#ifdef __cplusplus
}
#endif

/* PF_ADD_SLIDER(NAME, min, max, valid_min, valid_max, dflt, disk_id)
 * (bounds written as in ParamsSetup; slider range == valid range for all
 * legacy registrations, so the pair order ambiguity is contract-neutral). */
#define PF_ADD_SLIDER(NAME, A1, A2, A3, A4, DFLT, DISK_ID) \
	reptall_stub_add_slider((NAME), (A1), (A2), (A3), (A4), (DFLT), (DISK_ID))

/* PF_ADD_FLOAT_SLIDERX has two call shapes in ParamsSetup:
 *   10 args: (NAME, mn, mx, vmn, vmx, dflt, precision, sflags, dflags, disk_id)
 *   11 args: (NAME, mn, mx, vmn, vmx, dflt, precision, sflags, dflags,
 *             PF_ValueDisplayFlag_PERCENT, disk_id)
 * Dispatch on argument count. */
#define _AFSX_N(_1, _2, _3, _4, _5, _6, _7, _8, _9, _10, _11, _12, N, ...) N
#define _AFSX_COUNT(...) _AFSX_N(__VA_ARGS__, 12, 11, 10)
#define _AFSX_CAT_(a, b) a##b
#define _AFSX_CAT(a, b) _AFSX_CAT_(a, b)
#define _AFSX_10(NAME, A1, A2, A3, A4, DFLT, PREC, SFL, DFLG, DISK_ID) \
	reptall_stub_add_float((NAME), (A1), (A2), (A3), (A4), (DFLT), (PREC), (SFL), (DFLG), (DISK_ID))
#define _AFSX_11(NAME, A1, A2, A3, A4, DFLT, PREC, SFL, DFLG0, DFLG1, DISK_ID) \
	reptall_stub_add_float3((NAME), (A1), (A2), (A3), (A4), (DFLT), (PREC), (SFL), (DFLG0), (DFLG1), (DISK_ID))
#define PF_ADD_FLOAT_SLIDERX(...) \
	_AFSX_CAT(_AFSX_, _AFSX_COUNT(__VA_ARGS__))(__VA_ARGS__)

#endif
