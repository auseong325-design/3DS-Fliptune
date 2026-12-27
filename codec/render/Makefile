flags = -O2 -g1 -ffunction-sections -fdata-sections -fno-strict-aliasing -fwrapv -Wall -Wextra \
 -Wno-unused-parameter -Wno-sign-compare -I. -Ixmp -Ixmp/libxmp -DLIBXMP_STATIC -DNDEBUG \
 -Wno-implicit-fallthrough -Wno-unused-variable -Wno-unused-but-set-variable -Wno-missing-field-initializers -Wno-empty-body
src = $(shell find . -name '*.c' ! -name test.c ! -name decode.c -o -name '*.cpp')
libs = -lz -lm
flags += $(FLAGS)
ifeq ($(MODE),arm)
prefix = arm-none-eabi-
flags += -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -I/opt/devkitpro/portlibs/3ds/include
src += $(shell find . -name '*.s')
ld = -nostartfiles -specs=nosys.specs -Wl,-e,_start,-Ttext-segment=0x10000 -L/opt/devkitpro/portlibs/3ds/lib
else ifeq ($(MODE),asan)
flags += -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
else ifneq ($(MODE),host)
$(error unknown mode)
endif
obj = $(patsubst ./%, $(OUT)/%.o,$(src))
all: $(OUT)/test
lib: $(OUT)/librender.a
$(OUT)/librender.a: $(obj)
	rm -f "$@"
	$(prefix)ar rcs $@ $^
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
