// ref/render_api.cpp — C ABI over the verbatim legacy kernel, for the criterion
// bench comparison (Rust render-core vs ref harness, SUPERVISION 5.4).
// Built into libreptall_ref.a by `make -C ref lib`; never linked together with
// harness_main.cpp (both include the legacy TU).

#include "legacy/ReptAll.cpp" // verbatim legacy kernel (static functions visible)
#include "render_case.h"

extern "C" {

/* Render one frame through the legacy path. depth: 8/16/32.
 * Returns the legacy PF_Err (0 = success). Buffers must be sized by the caller:
 * in: in_rowbytes * height, out: out_rowbytes * height. */
int reptall_ref_render_frame(const RefParams *p,
	void *input_data, long in_rowbytes,
	void *output_data, long out_rowbytes,
	long width, long height, int depth)
{
	if (!p || !input_data || !output_data) return 3; /* PF_Err_BAD_CALLBACK_PARAM */
	return ref_render_case(p, input_data, in_rowbytes, output_data, out_rowbytes,
		width, height, depth);
}

/* Deterministic pattern generation shared with the golden harness. */
void reptall_ref_generate(void *data, long rowbytes, long width, long height,
	int depth, int pattern_id, unsigned seed)
{
	ref_generate_pattern(data, rowbytes, width, height, depth, pattern_id, seed);
}

void reptall_ref_prefill(void *data, unsigned long bytes, unsigned seed)
{
	ref_prefill(data, (size_t)bytes, seed);
}

} /* extern "C" */
