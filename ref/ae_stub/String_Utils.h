// ae_stub/String_Utils.h — minimal AE SDK stub for the reference harness (ref/).
// Replaces: Adobe String_Utils.h (STR macro). The legacy ReptAll_Strings.cpp
// provides GetStringPtr; the stub STR resolves through it.
#ifndef AE_STUB_STRING_UTILS_H
#define AE_STUB_STRING_UTILS_H

#define STR(x) GetStringPtr(x)

#ifdef __cplusplus
extern "C" {
#endif
char *GetStringPtr(int strNum);
#ifdef __cplusplus
}
#endif

#endif
