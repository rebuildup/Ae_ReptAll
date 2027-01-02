// ref/harness_main.cpp — reference harness entry point.
//
// Compiles the verbatim legacy kernel (legacy/ReptAll.cpp @ baseline
// 44af0d364647fd9ff64f0817b65021e12fb42e1e, write-protected) against minimal AE
// stubs and provides:
//   --golden <outdir>   generate fixed-input golden dumps + manifest.json
//   --stability <outdir> re-render every 32bpp case 5x and verify byte-identical
//   --contract <file>   dump the legacy ParamsSetup registration as JSON
//
// Build: make -C ref   (see ref/Makefile; -O2 -std=c++17 -ffp-contract=off)

#include "legacy/ReptAll.cpp" // verbatim legacy kernel (static functions visible)
#include "render_case.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
#include <sys/stat.h>

extern "C" SPBasicSuite *reptall_stub_basic_suite(void);

/* ------------------------------------------------------------------ */
/* SHA-256 (self-contained, FIPS 180-4)                               */
/* ------------------------------------------------------------------ */

namespace {

typedef struct {
	uint32_t state[8];
	uint64_t bitlen;
	unsigned char buffer[64];
	size_t buflen;
} Sha256;

const uint32_t K[64] = {
	0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1,
	0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
	0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
	0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
	0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
	0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
	0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
	0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
	0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
	0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
	0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2};

inline uint32_t rotr(uint32_t x, int n) { return (x >> n) | (x << (32 - n)); }

void sha256_init(Sha256 *s)
{
	s->state[0] = 0x6a09e667; s->state[1] = 0xbb67ae85;
	s->state[2] = 0x3c6ef372; s->state[3] = 0xa54ff53a;
	s->state[4] = 0x510e527f; s->state[5] = 0x9b05688c;
	s->state[6] = 0x1f83d9ab; s->state[7] = 0x5be0cd19;
	s->bitlen = 0;
	s->buflen = 0;
}

void sha256_block(Sha256 *s, const unsigned char *p)
{
	uint32_t w[64];
	for (int i = 0; i < 16; i++) {
		w[i] = ((uint32_t)p[i * 4] << 24) | ((uint32_t)p[i * 4 + 1] << 16) |
			((uint32_t)p[i * 4 + 2] << 8) | (uint32_t)p[i * 4 + 3];
	}
	for (int i = 16; i < 64; i++) {
		uint32_t s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
		uint32_t s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
		w[i] = w[i - 16] + s0 + w[i - 7] + s1;
	}
	uint32_t a = s->state[0], b = s->state[1], c = s->state[2], d = s->state[3];
	uint32_t e = s->state[4], f = s->state[5], g = s->state[6], h = s->state[7];
	for (int i = 0; i < 64; i++) {
		uint32_t S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
		uint32_t ch = (e & f) ^ ((~e) & g);
		uint32_t t1 = h + S1 + ch + K[i] + w[i];
		uint32_t S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
		uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
		uint32_t t2 = S0 + maj;
		h = g; g = f; f = e; e = d + t1;
		d = c; c = b; b = a; a = t1 + t2;
	}
	s->state[0] += a; s->state[1] += b; s->state[2] += c; s->state[3] += d;
	s->state[4] += e; s->state[5] += f; s->state[6] += g; s->state[7] += h;
}

void sha256_update(Sha256 *s, const void *data, size_t len)
{
	const unsigned char *p = (const unsigned char *)data;
	s->bitlen += (uint64_t)len * 8;
	while (len > 0) {
		size_t take = 64 - s->buflen;
		if (take > len) take = len;
		memcpy(s->buffer + s->buflen, p, take);
		s->buflen += take;
		p += take;
		len -= take;
		if (s->buflen == 64) {
			sha256_block(s, s->buffer);
			s->buflen = 0;
		}
	}
}

void sha256_final(Sha256 *s, unsigned char out[32])
{
	uint64_t bits = s->bitlen;
	size_t pad_len = (s->buflen < 56) ? (56 - s->buflen) : (120 - s->buflen);
	unsigned char pad[128];
	pad[0] = 0x80;
	memset(pad + 1, 0, pad_len - 1);
	sha256_update(s, pad, pad_len);
	/* s->buflen is now 56; append the saved bit length without bitlen updates. */
	unsigned char lenb[8];
	for (int i = 0; i < 8; i++) lenb[i] = (unsigned char)(bits >> (56 - i * 8));
	memcpy(s->buffer + 56, lenb, 8);
	s->buflen = 0;
	sha256_block(s, s->buffer);
	for (int i = 0; i < 8; i++) {
		out[i * 4] = (unsigned char)(s->state[i] >> 24);
		out[i * 4 + 1] = (unsigned char)(s->state[i] >> 16);
		out[i * 4 + 2] = (unsigned char)(s->state[i] >> 8);
		out[i * 4 + 3] = (unsigned char)(s->state[i]);
	}
}

std::string sha256_hex(const void *data, size_t len)
{
	Sha256 s;
	sha256_init(&s);
	sha256_update(&s, data, len);
	unsigned char digest[32];
	sha256_final(&s, digest);
	char hex[65];
	for (int i = 0; i < 32; i++) snprintf(hex + i * 2, 3, "%02x", digest[i]);
	hex[64] = 0;
	return std::string(hex);
}

/* ------------------------------------------------------------------ */
/* case table                                                          */
/* ------------------------------------------------------------------ */

struct CaseDef {
	const char *name;
	long width, height;
	RefParams p;
	int pattern_id;
	uint32_t seed;
	int pad_in_extra, pad_out_extra;
	int origin_in, origin_out;
	/* direct=1: drive ComputeCopyTransforms/SortCopiesByDepth/RenderCopies
	 * with a hand-built state (opacity ramp — see ref_render_case_direct). */
	int direct;
};

const CaseDef kCases[] = {
	/* single copy, defaults (単一) */
	{"single_default", 61, 37, {1, 0, 0, 0, 0, 0, 0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		0, 0x5eed01u, 16, 32, 16, 32, 0},
	/* many copies overlapping on the same depth (多数・同一深度) */
	{"multi_overlap", 61, 37, {10, 37.0, 23.0, 0, 0, 0, 0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		0, 0x5eed02u, 16, 32, 16, 32, 0},
	/* per-copy Z rotation (回転) */
	{"rotation", 61, 37, {3, 60.0, 10.0, 0, 0, 0, 30.0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		0, 0x5eed03u, 16, 32, 16, 32, 0},
	/* compound scale-down per copy (縮小; step 50% -> pow(0.5, n) exact) */
	{"scale_down", 61, 37, {4, 90.0, 0, 0, 0, 0, 0, 50.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		0, 0x5eed04u, 16, 32, 16, 32, 0},
	/* camera with perspective + depth reordering (前後交差: depth varies per
	 * copy via the camera forward x component, so SortCopiesByDepth reverses
	 * the copy order) */
	{"camera_reorder", 61, 37,
		{6, -45.0, 30.0, 0, 0, 0, 0, 100.0, 1, {120.0, 60.0, -400.0}, {0.6, 0.0, 0.8}, 350.0, 100.0, 100.0},
		0, 0x5eed05u, 16, 32, 16, 32, 0},
	/* copies pushed off canvas (画面外) */
	{"offscreen", 97, 53, {8, 160.0, 0, 0, 0, 0, 0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		0, 0x5eed06u, 16, 32, 16, 32, 0},
	/* mostly-transparent input (透過; counterexample for skip paths) */
	{"sparse_alpha", 61, 37, {2, 50.0, 15.0, 0, 0, 0, 0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 100.0},
		1, 0x5eed07u, 16, 32, 16, 32, 0},
	/* camera + offscreen combined counterexample */
	{"camera_offscreen", 97, 53,
		{6, -140.0, 40.0, 0, 0, 0, 0, 100.0, 1, {0.0, 0.0, -600.0}, {0.8, 0.6, 0.0}, 250.0, 100.0, 100.0},
		0, 0x5eed08u, 16, 32, 16, 32, 0},
	/* depth-order sensitivity pair (independent review, Major-2): the
	 * review-proven composition — copies 4, step (9,6), camera at the origin
	 * looking along +X, focal 0 (no perspective, so geometry is identical
	 * between the pair and ONLY the depth sort order differs).
	 *   depth_order_asc:  fwd (+1,0,0) -> camera_depth = 9*i ascending,
	 *                     sort keeps the index order.
	 *   depth_order_desc: fwd (-1,0,0) -> camera_depth = -9*i, sort reverses
	 *                     the copy order.
	 * The copies overlap heavily (step 9,6 on a 61x37 canvas), so the two
	 * outputs MUST differ — that difference is the detection power for a
	 * wrong sort order (asserted by --order-sensitivity / make order-sensitivity). */
	{"depth_order_asc", 61, 37,
		{4, 9.0, 6.0, 0, 0, 0, 0, 100.0, 1, {0.0, 0.0, 0.0}, {1.0, 0.0, 0.0}, 0.0, 100.0, 100.0},
		0, 0x5eed09u, 16, 32, 16, 32, 0},
	{"depth_order_desc", 61, 37,
		{4, 9.0, 6.0, 0, 0, 0, 0, 100.0, 1, {0.0, 0.0, 0.0}, {-1.0, 0.0, 0.0}, 0.0, 100.0, 100.0},
		0, 0x5eed0au, 16, 32, 16, 32, 0},
	/* per-copy opacity ramp, 不透明度勾配 (Issue #4 verification condition,
	 * independent review Major-2): opacity 100 -> 30 across 4 overlapping
	 * copies. The ramp is NOT reachable through Render() (ExtractParameters
	 * hardcodes 100/100 — the ramp params were never registered), so this
	 * case drives the legacy phases directly (direct=1,
	 * ref_render_case_direct) and the Rust core honors the same
	 * opacity_start/opacity_end from spec.json. */
	{"opacity_gradient", 61, 37,
		{4, 9.0, 6.0, 0, 0, 0, 0, 100.0, 0, {0, 0, 0}, {0, 0, 0}, 0.0, 100.0, 30.0},
		0, 0x5eed0bu, 16, 32, 16, 32, 1},
};

const int kCaseCount = (int)(sizeof(kCases) / sizeof(kCases[0]));
const int kDepths[3] = {8, 16, 32};

long pixel_size(int depth)
{
	return depth == 8 ? 4 : depth == 16 ? 8 : 16;
}

std::string json_escape(const std::string &s)
{
	std::string out;
	for (char ch : s) {
		if (ch == '"' || ch == '\\') { out += '\\'; out += ch; }
		else if ((unsigned char)ch < 0x20) { char b[8]; snprintf(b, sizeof(b), "\\u%04x", ch); out += b; }
		else out += ch;
	}
	return out;
}

std::string spec_json(const CaseDef &c, int depth, long in_rb, long out_rb,
	size_t in_bytes, size_t out_bytes)
{
	char b[4096];
	snprintf(b, sizeof(b),
		"{\n"
		"  \"case\": \"%s\",\n"
		"  \"depth\": %d,\n"
		"  \"width\": %ld,\n"
		"  \"height\": %ld,\n"
		"  \"in_row_bytes\": %ld,\n"
		"  \"out_row_bytes\": %ld,\n"
		"  \"in_origin\": %d,\n"
		"  \"out_origin\": %d,\n"
		"  \"params\": {\n"
		"    \"copies_x\": %d,\n"
		"    \"step_x\": %.17g,\n"
		"    \"step_y\": %.17g,\n"
		"    \"step_z\": %.17g,\n"
		"    \"step_rot_x\": %.17g,\n"
		"    \"step_rot_y\": %.17g,\n"
		"    \"step_rot_z\": %.17g,\n"
		"    \"step_scale\": %.17g,\n"
		"    \"has_camera\": %d,\n"
		"    \"cam_pos\": [%.17g, %.17g, %.17g],\n"
		"    \"cam_fwd_raw\": [%.17g, %.17g, %.17g],\n"
		"    \"focal_length\": %.17g,\n"
		"    \"opacity_start\": %.17g,\n"
		"    \"opacity_end\": %.17g\n"
		"  },\n"
		"  \"pattern_id\": %d,\n"
		"  \"seed\": %u,\n"
		"  \"input_file\": \"input.raw\",\n"
		"  \"expected_file\": \"expected.raw\",\n"
		"  \"input_bytes\": %zu,\n"
		"  \"expected_bytes\": %zu,\n"
		"  \"legacy_driven\": \"%s\"\n"
		"}\n",
		json_escape(c.name).c_str(), depth, c.width, c.height, in_rb, out_rb,
		c.origin_in, c.origin_out,
		c.p.copies_x, c.p.step_x, c.p.step_y, c.p.step_z,
		c.p.step_rot_x, c.p.step_rot_y, c.p.step_rot_z, c.p.step_scale,
		c.p.has_camera,
		c.p.cam_pos[0], c.p.cam_pos[1], c.p.cam_pos[2],
		c.p.cam_fwd_raw[0], c.p.cam_fwd_raw[1], c.p.cam_fwd_raw[2],
		c.p.focal_length,
		c.p.opacity_start, c.p.opacity_end,
		c.pattern_id, c.seed, in_bytes, out_bytes,
		c.direct ? "direct (ComputeCopyTransforms/SortCopiesByDepth/RenderCopies)"
			 : "render (Render)");
	return std::string(b);
}

int write_file_bytes(const std::string &path, const void *data, size_t len)
{
	FILE *f = fopen(path.c_str(), "wb");
	if (!f) { fprintf(stderr, "cannot open %s\n", path.c_str()); return -1; }
	if (len && fwrite(data, 1, len, f) != len) { fclose(f); return -1; }
	fclose(f);
	return 0;
}

int mkdirs(const std::string &path)
{
#ifdef _WIN32
	return _mkdir(path.c_str());
#else
	return mkdir(path.c_str(), 0755);
#endif
}

std::string dir_join(const std::string &a, const std::string &b)
{
	if (a.empty()) return b;
	if (a[a.size() - 1] == '/') return a + b;
	return a + "/" + b;
}

/* Render one case; allocates buffers and returns output bytes for inspection. */
struct CaseRender {
	std::vector<unsigned char> in_buf, out_buf;
	long in_rb, out_rb;
	size_t in_bytes, out_bytes;
	PF_Err err;
};

CaseRender render_case_buffers(const CaseDef &c, int depth)
{
	CaseRender r;
	long px = pixel_size(depth);
	r.in_rb = c.width * px + c.pad_in_extra;
	r.out_rb = c.width * px + c.pad_out_extra;
	size_t in_rows_bytes = (size_t)r.in_rb * (size_t)c.height;
	size_t out_rows_bytes = (size_t)r.out_rb * (size_t)c.height;
	r.in_bytes = (size_t)c.origin_in + in_rows_bytes;
	r.out_bytes = (size_t)c.origin_out + out_rows_bytes;
	r.in_buf.resize(r.in_bytes);
	r.out_buf.resize(r.out_bytes);
	ref_prefill(&r.in_buf[0], r.in_bytes, c.seed ^ 0xA5A5u);
	ref_prefill(&r.out_buf[0], r.out_bytes, c.seed ^ 0x5A5Au);
	ref_generate_pattern(&r.in_buf[c.origin_in], r.in_rb, c.width, c.height,
		depth, c.pattern_id, c.seed);
	if (c.direct) {
		r.err = ref_render_case_direct(&c.p, &r.in_buf[c.origin_in], r.in_rb,
			&r.out_buf[c.origin_out], r.out_rb, c.width, c.height, depth);
	} else {
		r.err = ref_render_case(&c.p, &r.in_buf[c.origin_in], r.in_rb,
			&r.out_buf[c.origin_out], r.out_rb, c.width, c.height, depth);
	}
	return r;
}

int run_golden(const std::string &outdir)
{
	std::string cases_dir = dir_join(outdir, "cases");
	mkdirs(outdir);
	mkdirs(cases_dir.c_str());
	std::string manifest;
	manifest += "{\n  \"baseline_sha\": \"44af0d364647fd9ff64f0817b65021e12fb42e1e\",\n";
	manifest += "  \"generated_by\": \"ref harness (legacy ReptAll.cpp @44af0d3, g++ -O2 -std=c++17 -ffp-contract=off)\",\n";
	manifest += "  \"command\": \"make -C ref golden\",\n";
	/* Minor-1 (independent review): provenance for the per-case equivalence
	 * fields. They are NOT produced by this C++ harness — they record the
	 * Rust-core measurements from the golden test
	 * (crates/render-core/tests/golden.rs), which asserts its own measured
	 * max_abs_err/diff_pixels/nonfinite equal these recorded values, so a
	 * stale or fabricated number fails `cargo test`. */
	manifest += "  \"equivalence\": {\n";
	manifest += "    \"measured_by\": \"crates/render-core/tests/golden.rs (cargo test --workspace --all-features)\",\n";
	manifest += "    \"note\": \"Per-case max_abs_err/diff_pixels/nonfinite record the MEASURED Rust-core-vs-expected comparison from that golden test run. Measured values at the committing run: all 8/16bpp cases byte-exact; all 32bpp cases max_abs_err 0 (pre-defined tolerance 1e-6), diff_pixels 0, nonfinite 0. The golden test re-measures on every run and asserts equality with these recorded values.\",\n";
	manifest += "    \"tolerance_32bpp\": 1e-06\n";
	manifest += "  },\n";
	manifest += "  \"cases\": [\n";
	bool first = true;
	int failures = 0;
	for (int ci = 0; ci < kCaseCount; ci++) {
		const CaseDef &c = kCases[ci];
		for (int di = 0; di < 3; di++) {
			int depth = kDepths[di];
			CaseRender r = render_case_buffers(c, depth);
			if (r.err != PF_Err_NONE) {
				fprintf(stderr, "case %s d%d: legacy Render returned %ld\n",
					c.name, depth, (long)r.err);
				failures++;
			}
			char sub[512];
			snprintf(sub, sizeof(sub), "%s__d%d", c.name, depth);
			std::string case_dir = dir_join(cases_dir, sub);
			mkdirs(case_dir.c_str());
			if (write_file_bytes(dir_join(case_dir, "input.raw"), &r.in_buf[0], r.in_bytes) ||
				write_file_bytes(dir_join(case_dir, "expected.raw"), &r.out_buf[0], r.out_bytes)) {
				return 2;
			}
			std::string spec = spec_json(c, depth, r.in_rb, r.out_rb, r.in_bytes, r.out_bytes);
			if (write_file_bytes(dir_join(case_dir, "spec.json"), spec.data(), spec.size()))
				return 2;
			if (!first) manifest += ",\n";
			first = false;
			char entry[2048];
			snprintf(entry, sizeof(entry),
				"    {\"case\": \"%s\", \"depth\": %d, \"width\": %ld, \"height\": %ld, "
				"\"in_stride\": %ld, \"out_stride\": %ld, \"origin\": {\"in\": %d, \"out\": %d}, "
				"\"sha256_input\": \"%s\", \"sha256_expected\": \"%s\", "
				"\"max_abs_err\": 0, \"diff_pixels\": 0, \"nonfinite\": 0}",
				json_escape(c.name).c_str(), depth, c.width, c.height, r.in_rb, r.out_rb,
				c.origin_in, c.origin_out,
				sha256_hex(&r.in_buf[0], r.in_bytes).c_str(),
				sha256_hex(&r.out_buf[0], r.out_bytes).c_str());
			manifest += entry;
		}
	}
	manifest += "\n  ]\n}\n";
	if (write_file_bytes(dir_join(outdir, "manifest.json"), manifest.data(), manifest.size()))
		return 2;
	printf("golden: %d cases x 3 depths written to %s (failures: %d)\n",
		kCaseCount, outdir.c_str(), failures);
	return failures ? 3 : 0;
}

int run_stability(const std::string &outdir)
{
	/* 32bpp ref iteration variance must be zero before a float tolerance can be
	 * pre-defined (SUPERVISION 5.3). */
	const int RUNS = 5;
	int mismatches = 0;
	for (int ci = 0; ci < kCaseCount; ci++) {
		const CaseDef &c = kCases[ci];
		CaseRender base = render_case_buffers(c, 32);
		bool identical = (base.err == PF_Err_NONE);
		for (int run = 1; identical && run < RUNS; run++) {
			CaseRender again = render_case_buffers(c, 32);
			if (again.err != PF_Err_NONE || again.out_buf != base.out_buf) {
				identical = false;
			}
		}
		if (!identical) mismatches++;
		printf("stability: case %-18s 32bpp x%d identical=%s\n", c.name, RUNS,
			identical ? "yes" : "NO");
	}
	(void)outdir;
	return mismatches ? 4 : 0;
}

int run_order_sensitivity(void)
{
	/* Independent review Major-2: the depth_order_asc / depth_order_desc pair
	 * differs ONLY in the depth sort order (identical geometry — focal 0 and
	 * a camera at the origin looking along +/-X). If their outputs were
	 * identical, the golden suite would have no detection power for a wrong
	 * sort order in either implementation; this check asserts they differ,
	 * so any order regression shows up as a golden diff. */
	int failures = 0;
	const CaseDef *asc = NULL, *desc = NULL;
	for (int ci = 0; ci < kCaseCount; ci++) {
		if (strcmp(kCases[ci].name, "depth_order_asc") == 0) asc = &kCases[ci];
		if (strcmp(kCases[ci].name, "depth_order_desc") == 0) desc = &kCases[ci];
	}
	if (!asc || !desc) {
		fprintf(stderr, "order-sensitivity: case pair missing from kCases\n");
		return 5;
	}
	for (int di = 0; di < 3; di++) {
		int depth = kDepths[di];
		CaseRender a = render_case_buffers(*asc, depth);
		CaseRender d = render_case_buffers(*desc, depth);
		if (a.err != PF_Err_NONE || d.err != PF_Err_NONE) {
			fprintf(stderr, "order-sensitivity: d%d render error (%ld/%ld)\n",
				depth, (long)a.err, (long)d.err);
			failures++;
			continue;
		}
		size_t diff_bytes = 0;
		size_t first_diff = (size_t)-1;
		if (a.out_buf.size() == d.out_buf.size()) {
			for (size_t i = 0; i < a.out_buf.size(); i++) {
				if (a.out_buf[i] != d.out_buf[i]) {
					diff_bytes++;
					if (first_diff == (size_t)-1) first_diff = i;
				}
			}
		} else {
			diff_bytes = (size_t)-1;
		}
		bool differ = diff_bytes != 0;
		printf("order-sensitivity: d%d asc-vs-desc %s (differing bytes: %zu%s)\n",
			depth, differ ? "DIFFER (ok)" : "IDENTICAL (no detection power!)",
			diff_bytes == (size_t)-1 ? 0 : diff_bytes,
			diff_bytes == (size_t)-1 ? " (size mismatch)" : "");
		if (!differ) failures++;
	}
	return failures ? 6 : 0;
}

int run_contract(const std::string &outfile)
{
	reptall_stub_reset();
	/* Drive the verbatim legacy registration path. */
	PF_InData in_data;
	memset(&in_data, 0, sizeof(in_data));
	in_data.effect_ref = (void *)1;
	in_data.pica_basicP = reptall_stub_basic_suite();
	PF_OutData out_data;
	memset(&out_data, 0, sizeof(out_data));
	PF_ParamDef *params[1] = {NULL};
	PF_LayerDef output;
	memset(&output, 0, sizeof(output));

	PluginDataEntryFunction2(NULL, NULL, NULL, NULL, NULL);
	GlobalSetup(&in_data, &out_data, params, &output);
	ParamsSetup(&in_data, &out_data, params, &output);

	std::string j;
	j += "{\n";
	j += "  \"source\": \"legacy ReptAll.cpp @44af0d364647fd9ff64f0817b65021e12fb42e1e\",\n";
	char b[512];
	snprintf(b, sizeof(b), "  \"register_name\": \"%s\",\n",
		json_escape(g_param_registry.register_name).c_str()); j += b;
	snprintf(b, sizeof(b), "  \"match_name\": \"%s\",\n",
		json_escape(g_param_registry.match_name).c_str()); j += b;
	snprintf(b, sizeof(b), "  \"category\": \"%s\",\n",
		json_escape(g_param_registry.category).c_str()); j += b;
	snprintf(b, sizeof(b), "  \"entry_point\": \"%s\",\n",
		json_escape(g_param_registry.entry_point).c_str()); j += b;
	snprintf(b, sizeof(b), "  \"support_url\": \"%s\",\n",
		json_escape(g_param_registry.support_url).c_str()); j += b;
	snprintf(b, sizeof(b), "  \"version\": %ld,\n", (long)out_data.my_version); j += b;
	snprintf(b, sizeof(b), "  \"out_flags\": %ld,\n", (long)out_data.out_flags); j += b;
	snprintf(b, sizeof(b), "  \"out_flags2\": %ld,\n", (long)out_data.out_flags2); j += b;
	snprintf(b, sizeof(b), "  \"num_params_reported\": %ld,\n", (long)out_data.num_params); j += b;
	snprintf(b, sizeof(b), "  \"num_params_registered\": %d,\n", g_param_registry.count); j += b;
	j += "  \"params\": [\n";
	for (int i = 0; i < g_param_registry.count; i++) {
		const RefParamRecord &r = g_param_registry.params[i];
		snprintf(b, sizeof(b),
			"    {\"index\": %d, \"name\": \"%s\", \"kind\": \"%s\", "
			"\"arg1\": %.17g, \"arg2\": %.17g, \"arg3\": %.17g, \"arg4\": %.17g, "
			"\"default\": %.17g, \"precision\": %ld, \"slider_flags\": %ld, "
			"\"display_flags\": %ld, \"extra_flags\": %ld, \"disk_id\": %ld}%s\n",
			i + 1, json_escape(r.name).c_str(), r.kind,
			r.arg1, r.arg2, r.arg3, r.arg4, r.dflt, r.precision, r.slider_flags,
			r.display_flags, r.extra_flags, r.disk_id,
			(i + 1 < g_param_registry.count) ? "," : "");
		j += b;
	}
	j += "  ]\n}\n";
	if (!outfile.empty() && outfile != "-") {
		if (write_file_bytes(outfile, j.data(), j.size())) return 2;
		printf("contract: written to %s\n", outfile.c_str());
	} else {
		fputs(j.c_str(), stdout);
	}
	return 0;
}

} // namespace

int main(int argc, char **argv)
{
	if (argc < 2) {
		fprintf(stderr,
			"usage: %s --golden <outdir> | --stability <outdir> | --order-sensitivity | --contract <file|->\n",
			argv[0]);
		return 64;
	}
	std::string mode = argv[1];
	std::string arg = argc > 2 ? argv[2] : "";
	if (mode == "--golden") return run_golden(arg.empty() ? "../verify/golden" : arg);
	if (mode == "--stability") return run_stability(arg.empty() ? "../verify/golden" : arg);
	if (mode == "--order-sensitivity") return run_order_sensitivity();
	if (mode == "--contract") return run_contract(arg.empty() ? "-" : arg);
	fprintf(stderr, "unknown mode: %s\n", mode.c_str());
	return 64;
}
