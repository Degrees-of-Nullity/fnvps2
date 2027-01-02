# . tools/ps2env.sh && make -C runtime
# Makes build/runtime/kiln.elf and kiln.sym, its symbols, for tools/smoke.py.
ifndef PS2SDK
$(error PS2SDK is not set: source tools/ps2env.sh first)
endif

PREFIX := mips64r5900el-ps2-elf-
NAME := kiln
OUT := ../build/runtime
SRC := $(notdir $(wildcard ee/*.cpp core/*.cpp story/*.cpp play/*.cpp))
ifneq ($(words $(SRC)),$(words $(sort $(SRC))))
$(error two files have the same name: their objects lie in one folder)
endif
OBJ := $(patsubst %.cpp,$(OUT)/%.o,$(SRC)) $(OUT)/modules.o $(patsubst vu1/%.vsm,$(OUT)/%.vo,$(wildcard vu1/*.vsm))

INCLUDES := -Icore -Istory -Iplay -I. -isystem $(PS2SDK)/ee/include -isystem $(PS2SDK)/common/include
CXXFLAGS := -std=c++20 -O2 -G0 -Wall -Wextra -Werror -fno-exceptions -fno-rtti -fno-threadsafe-statics -D_EE $(INCLUDES) -MMD -MP
LDFLAGS := -T$(PS2SDK)/ee/startup/linkfile -L$(PS2SDK)/ee/lib -Wl,-zmax-page-size=128
LDLIBS := -ldraw -lgraph -ldma -lpad -lmc -lcdvd -lpatches -ldebug

# The sound driver for the I/O processor.
IOP := mipsel-none-elf-
IOPFLAGS := -D_IOP -Os -G0 -Wall -Wextra -Werror -fno-builtin -fno-toplevel-reorder -msoft-float -mno-explicit-relocs -Icore -isystem $(PS2SDK)/iop/include -isystem $(PS2SDK)/common/include

all: $(OUT)/$(NAME).elf

$(OUT)/$(NAME).elf: $(OBJ)
	$(PREFIX)g++ $(LDFLAGS) -o $@ $^ $(LDLIBS)
	$(PREFIX)nm $@ > $(OUT)/$(NAME).sym
	$(PREFIX)strip $@
	$(PREFIX)size $@

$(OUT)/%.o: ee/%.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@

$(OUT)/%.vo: vu1/%.vsm | $(OUT)
	dvp-as $< -o $@

# Aimed fire waits for a person, and the player of code is only there for tests: small before quick.
$(OUT)/aiming.o $(OUT)/aimed.o $(OUT)/framed.o $(OUT)/behind.o $(OUT)/bot.o $(OUT)/lock_on.o: CXXFLAGS += -Os -fno-inline-small-functions
# So do the menus and what is put down, and a limb is worked out once for a hit. menu_draw.cpp stays quick: it draws while one plays, too.
$(patsubst play/%.cpp,$(OUT)/%.o,$(filter-out play/menu_draw.cpp,$(wildcard play/menu*.cpp)) play/limbs.cpp play/lying.cpp): CXXFLAGS += -Os

# Large, cold outside a single falling body; keep total R footprint inside the 50 KiB share (#55/#56.3).
$(OUT)/ragdoll.o: core/ragdoll.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

$(OUT)/people.o: play/people.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

$(OUT)/sever.o: play/sever.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -fno-inline-small-functions -c $< -o $@

$(OUT)/%.o: core/%.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@

$(OUT)/%.o: play/%.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -c $< -o $@

# Large, and never the part that is waited for.
$(OUT)/%.o: story/%.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

# Opening film runs once before the first room; keep its code footprint small (#55).
$(OUT)/film.o: core/film.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

$(OUT)/intro.o: ee/intro.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

# Shown only while reading a place, never inside the gameplay frame loop.
$(OUT)/loads.o: core/loads.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

# Outdoor day/night tint curve, sky scan, and rest fade state machine (#124).
$(OUT)/daylight.o: core/daylight.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

# Pure regional weather rules (#127).
$(OUT)/weather.o: core/weather.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

$(OUT)/page.o: ee/page.cpp Makefile | $(OUT)
	$(PREFIX)g++ $(CXXFLAGS) -Os -c $< -o $@

$(OUT)/voices.irx: iop/imports.c iop/voices.c core/voices.h Makefile | $(OUT)
	$(IOP)gcc $(IOPFLAGS) -T$(PS2SDK)/iop/startup/linkfile -nostdlib -r iop/imports.c iop/voices.c -o $(OUT)/voices.elf
	$(IOP)strip --strip-unneeded -R .pdr -R .comment -R .mdebug.abi32 -R .gnu.attributes $(OUT)/voices.elf
	srxfixup --rb --irx1 --allow-zero-text -o $@ $(OUT)/voices.elf

$(OUT)/raw.irx: iop/raw_imports.c iop/raw.c core/raw.h Makefile | $(OUT)
	$(IOP)gcc $(IOPFLAGS) -T$(PS2SDK)/iop/startup/linkfile -nostdlib -r iop/raw_imports.c iop/raw.c -o $(OUT)/raw.elf
	$(IOP)strip --strip-unneeded -R .pdr -R .comment -R .mdebug.abi32 -R .gnu.attributes $(OUT)/raw.elf
	srxfixup --rb --irx1 --allow-zero-text -o $@ $(OUT)/raw.elf

$(OUT)/modules.o: ee/modules.S $(OUT)/voices.irx $(OUT)/raw.irx | $(OUT)
	$(PREFIX)gcc -Wa,-I$(PS2SDK)/iop/irx -Wa,-I$(OUT) -c $< -o $@

$(OUT):
	mkdir -p $@

clean:
	rm -rf $(OUT)

-include $(wildcard $(OUT)/*.d)
.PHONY: all clean
