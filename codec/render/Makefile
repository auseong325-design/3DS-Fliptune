flags = -O2 -g1 -ffunction-sections -fdata-sections -fno-strict-aliasing -fwrapv -Wall -Wextra \
 -Wno-unused-parameter -Wno-sign-compare -I. -Ixmp -Ixmp/libxmp -DLIBXMP_STATIC -DNDEBUG \
 -Wno-implicit-fallthrough -Wno-unused-variable -Wno-unused-but-set-variable -Wno-missing-field-initializers -Wno-empty-body
src = $(shell find . -path ./usf/core -prune -o \( -name '*.c' ! -name test.c ! -name decode.c -o -name '*.cpp' \) -print)
# The source ZIP has inputs/ beside w/. A development checkout can instead set USF_ARCHIVE.
usf_file = lazyusf2-421f00bcaa1988b8e1825e91780129f24fbd1aa0.tar.gz
USF_ARCHIVE ?= $(firstword $(wildcard ../../../inputs/$(usf_file) ../../../../inputs/$(usf_file)) $(HOME)/ctr/codec/$(usf_file))
usf_out = $(abspath $(OUT)/usflib)
usf_lib = $(usf_out)/liblazyusf.a
usf_flags = $(FLAGS)
$(OUT)/usf/%.c.o: flags += -Ipsf -I$(usf_out)/include
$(OUT)/usf/usf.c.o: $(usf_lib)
libs = -lz -lm
flags += $(FLAGS)
ifeq ($(MODE),arm)
# Cold module parsers share the small ARM11 instruction cache with the mixer.
$(OUT)/xmp/libxmp/loaders/%.o: flags += -Os
prefix = arm-none-eabi-
usf_flags += -mword-relocations
flags += -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -I/opt/devkitpro/portlibs/3ds/include
src += $(shell find . -name '*.s')
ld = -nostartfiles -specs=nosys.specs -Wl,-e,_start,-Ttext-segment=0x10000 -L/opt/devkitpro/portlibs/3ds/lib
else ifeq ($(MODE),asan)
flags += -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
usf_flags += -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
else ifneq ($(MODE),host)
$(error unknown mode)
endif
obj = $(patsubst ./%, $(OUT)/%.o,$(src))
.DEFAULT_GOAL := all
all: $(OUT)/test
lib: $(OUT)/librender.a
$(usf_lib): $(USF_ARCHIVE) $(wildcard usf/core/*) alloc.h Makefile
	@mkdir -p "$(@D)"
	USF_CFLAGS="$(usf_flags)" USF_STANDALONE=0 bash usf/core/build.sh $(if $(filter arm,$(MODE)),arm,host) "$(abspath $(USF_ARCHIVE))" "$(usf_out)"
$(OUT)/librender.a: $(obj) $(usf_lib)
	rm -f "$@"
	$(prefix)ar rcs $@ $(obj)
	printf 'OPEN %s\nADDLIB %s\nSAVE\nEND\n' "$@" "$(usf_lib)" | $(prefix)ar -M
$(OUT)/test: test.c damage.h ../../assets/midi.bank $(OUT)/librender.a
	$(prefix)gcc $(flags) $(ld) -Wl,--gc-sections -o $@ $(filter %.c %.a,$^) $(libs)
$(OUT)/decode: decode.c render.c $(OUT)/librender.a
	$(prefix)gcc $(flags) -std=gnu11 -Wl,--gc-sections -o $@ $(filter-out render.c,$^) $(libs)
$(OUT)/%.c.o: %.c Makefile
	@mkdir -p $(@D)
	$(prefix)gcc $(flags) -std=gnu11 -include alloc.h -MMD -MP -c $< -o $@
$(OUT)/%.cpp.o: %.cpp Makefile
	@mkdir -p $(@D)
	$(prefix)g++ $(flags) -std=gnu++17 -fno-exceptions -fno-rtti -include alloc.h -MMD -MP -c $< -o $@
$(OUT)/%.s.o: %.s Makefile
	@mkdir -p $(@D)
	$(prefix)gcc $(flags) -x assembler-with-cpp -c $< -o $@
-include $(obj:.o=.d)
$(OUT)/gme/%.o: flags += -Ivgm
$(OUT)/sdat/%.o: flags += -Istream
$(OUT)/gsf/%.o: flags += -Ipsf
$(OUT)/sid/c64.c.o: flags += -fno-gcse -fno-crossjumping -fno-reorder-blocks -fno-tree-pre -fno-tree-fre -fno-tree-dominator-opts -fno-code-hoisting -fno-tree-sink
$(OUT)/gsf/arm7.c.o $(OUT)/psf/cpu.c.o: flags += -O3
