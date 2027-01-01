// ae_stub/AE_GeneralPlug.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe AE_GeneralPlug.h. Like the real header this stub owns the base
// scalar types (A_long, A_Err, ...) plus the SPBasicSuite and AEGP handle types
// used by the legacy kernel's camera path and registration callback.
#ifndef AE_STUB_AE_GENERALPLUG_H
#define AE_STUB_AE_GENERALPLUG_H

#include <stddef.h>

/* --- base scalar types (as Adobe defines them in AE_GeneralPlug.h) --- */
typedef char A_char;
typedef signed char A_schar;
typedef short A_short;
typedef long A_long;
typedef unsigned char A_uchar;
typedef unsigned char A_u_char;
typedef unsigned short A_u_short;
typedef unsigned short A_ushort;
typedef unsigned long A_u_long;
typedef long A_int32;
typedef unsigned long A_u_int32;
typedef unsigned char A_Boolean;

typedef A_long A_Err;
#define A_Err_NONE 0

#ifndef TRUE
#define TRUE 1
#define FALSE 0
#endif

/* --- AEGP handles / values --- */
typedef void *AEGP_PluginID;
typedef void *AEGP_LayerH;
typedef void *AEGP_CompH;
typedef void *AEGP_ItemH;
typedef void *AEGP_StreamRefH;

typedef struct A_Time {
	A_long value;
	A_u_long scale;
} A_Time;

typedef double A_FpLong;

/* 4x4 matrix, row-major as Adobe A_Matrix4 (mat[row][column]) */
typedef struct A_Matrix4 {
	A_FpLong mat[4][4];
} A_Matrix4;

typedef enum {
	AEGP_LayerStream_ZOOM = 0
} AEGP_LayerStream;

typedef enum {
	AEGP_LTimeMode_LayerTime = 0,
	AEGP_LTimeMode_CompTime = 1
} AEGP_LTimeMode;

typedef union AEGP_StreamVal {
	double one_d;
	A_long two_d[2];
} AEGP_StreamVal;

/* SPBasicSuite: the only member the legacy code exercises is AcquireSuite. */
typedef struct SPBasicSuite {
	A_Err (*AcquireSuite)(const char *name, long version, const void **suite);
	A_Err (*ReleaseSuite)(const char *name, long version);
} SPBasicSuite;

typedef void *PF_PluginDataPtr;
typedef void *PF_ExtendedRef;

/* Adobe's callback typedef; the legacy registration callback only receives it. */
typedef A_Err (*PF_PluginDataCB1)(void *caller, ...);
typedef A_Err (*PF_PluginDataCB2)(void *caller, ...);

/* Registration stub: records identity into the harness registry (stub substitution). */

#ifdef __cplusplus
extern "C" {
#endif
A_Err reptall_stub_register_effect(const char *name, const char *match_name,
	const char *category, const char *reserved_info, const char *entry_point,
	const char *support_url);
#ifdef __cplusplus
}
#endif

#define AE_RESERVED_INFO "Reserved"

/* Legacy call shape (8 arguments): (inPtr, cb, NAME, MATCH_NAME, CATEGORY,
 * RESERVED_INFO, ENTRY_POINT, SUPPORT_URL). */
#define PF_REGISTER_EFFECT_EXT2(inPtr, cb, name, matchName, category, reservedInfo, \
	entryPoint, supportURL) \
	reptall_stub_register_effect((name), (matchName), (category), (reservedInfo), \
		(entryPoint), (supportURL))

#endif
