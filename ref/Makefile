# ref/ — reference harness for the legacy render kernel (Issue #4).
#
# The legacy kernel sources in ref/legacy/ are byte-identical snapshots of the
# baseline (44af0d364647fd9ff64f0817b65021e12fb42e1e) and are compile-only:
# do NOT edit them (they are chmod read-only in the working tree).
#
# Targets:
#   make            build the harness binary (reptall_harness)
#   make golden     regenerate verify/golden/ (raw dumps + manifest.json)
#   make stability  32bpp re-render variance check (must be identical)
#   make order-sensitivity  depth_order_asc vs depth_order_desc outputs must
#                   DIFFER (detection power for a wrong depth sort order)
#   make contract   regenerate verify/legacy_params.json
#   make lib        build libreptall_ref.a (C ABI for the criterion bench)
#   make check-golden regenerate golden into .tmp and compare with the
#                   committed copy (CI determinism check), then run the
#                   order-sensitivity check
#   make clean

CXX ?= g++
# Deterministic floating point: no FMA contraction, no fast-math reassociation.
# -Wno-changes-meaning: the AEGP_SuiteHandler stub keeps Adobe's accessor idiom
# (method named like its suite typedef); gcc 14 rejects that idiom by default.
CXXFLAGS ?= -O2 -std=c++17 -ffp-contract=off -fno-fast-math -Wall -Wextra -Wno-changes-meaning
INCLUDES := -Ilegacy -I../external/adobe-sdk-stubs -I.
VPATH := ../external/adobe-sdk-stubs legacy

LEGACY_SRCS := legacy/ReptAll_Strings.cpp
STUB_SRCS := ../external/adobe-sdk-stubs/stub_impl.cpp
# harness_main.o and render_api.o each #include the verbatim legacy kernel
# (legacy/ReptAll.cpp); it is never compiled as a standalone object.
HARNESS_OBJS := .build/harness_main.o .build/stub_impl.o .build/ReptAll_Strings.o
LIB_OBJS := .build/render_api.o .build/stub_impl.o .build/ReptAll_Strings.o

all: reptall_harness

.build:
	mkdir -p .build

.build/%.o: %.cpp | .build
	$(CXX) $(CXXFLAGS) $(INCLUDES) -c $< -o $@

reptall_harness: $(HARNESS_OBJS)
	$(CXX) $(CXXFLAGS) -o $@ $(HARNESS_OBJS)

libreptall_ref.a: $(LIB_OBJS)
	ar rcs $@ $(LIB_OBJS)

lib: libreptall_ref.a

golden: reptall_harness
	./reptall_harness --golden ../verify/golden

stability: reptall_harness
	./reptall_harness --stability ../verify/golden

order-sensitivity: reptall_harness
	./reptall_harness --order-sensitivity

contract: reptall_harness
	./reptall_harness --contract ../verify/legacy_params.json

check-golden: reptall_harness
	rm -rf .build/golden-check
	mkdir -p .build/golden-check
	./reptall_harness --golden .build/golden-check
	diff -r ../verify/golden .build/golden-check
	@echo "check-golden: committed golden reproduces byte-identically"
	./reptall_harness --order-sensitivity

clean:
	rm -rf .build reptall_harness libreptall_ref.a

.PHONY: all golden stability order-sensitivity contract lib check-golden clean
