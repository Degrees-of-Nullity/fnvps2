# Measures a console by itself: docs/experiments.md. `python tools/bench.py data` first, then
#   . tools/ps2env.sh && make -C runtime/bench
# Makes build/bench/bench.elf and bench.sym. bench.elf also starts alone, without the disc tests.
ifndef PS2SDK
$(error PS2SDK is not set: source tools/ps2env.sh first)
endif

PREFIX := mips64r5900el-ps2-elf-
OUT := ../../build/bench
# The engine's own code, unchanged: what is timed is what ships.
CORE := cast chain clip combat glow lz4 model nav packed player pose quads ray room skin view visible
OBJ := $(patsubst %.cpp,$(OUT)/%.o,$(wildcard *.cpp)) $(CORE:%=$(OUT)/core-%.o) $(OUT)/show.o $(OUT)/data.o $(OUT)/world.vo $(OUT)/probe.vo

INCLUDES := -I../core -I../ee -isystem $(PS2SDK)/ee/include -isystem $(PS2SDK)/common/include
# The same flags as runtime/Makefile, or the numbers would be about another program.
CXXFLAGS := -std=c++20 -O2 -G0 -Wall -Wextra -Werror -fno-exceptions -fno-rtti -fno-threadsafe-statics -D_EE $(INCLUDES) -MMD -MP
LDFLAGS := -T$(PS2SDK)/ee/startup/linkfile -L$(PS2SDK)/ee/lib -Wl,-zmax-page-size=128
LDLIBS := -lgraph -ldma -lcdvd -ldebug

all: $(OUT)/bench.elf

$(OUT)/bench.elf: $(OBJ)
	$(PREFIX)g++ $(LDFLAGS) -o $@ $^ $(LDLIBS)
	$(PREFIX)nm $@ > $(OUT)/bench.sym
	$(PREFIX)strip $@
	$(PREFIX)size $@

$(OUT)/%.o: %.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@
$(OUT)/core-%.o: ../core/%.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@
$(OUT)/show.o: ../ee/show.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@
$(OUT)/world.vo: ../vu1/world.vsm | $(OUT)
	dvp-as $< -o $@
$(OUT)/probe.vo: probe.vsm | $(OUT)
	dvp-as $< -o $@
$(OUT)/data.o: data.S $(OUT)/kiln.room $(OUT)/kiln.models $(OUT)/kiln.packed $(OUT)/answers.bin | $(OUT)
	$(PREFIX)gcc -Wa,-I$(OUT) -c $< -o $@
$(OUT)/kiln.room $(OUT)/kiln.models $(OUT)/kiln.packed $(OUT)/answers.bin:
	$(error $@ is missing: python tools/bench.py data)
$(OUT):
	mkdir -p $@

-include $(wildcard $(OUT)/*.d)
.PHONY: all
