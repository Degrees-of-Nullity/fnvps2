# Source this before building runtime/. Works in MSYS2, WSL and Linux.
# Set PS2DEV first if the toolchain is somewhere else.
case "$(uname -s)" in
MSYS*|MINGW*)
	for drive in c d e f g h i j k l m n o p q r s t u v w x y z; do  # the first drive that has it
		[ -n "$PS2DEV" ] || [ ! -d "/$drive/ps2dev" ] || PS2DEV="/$drive/ps2dev"
	done
	export PS2DEV="${PS2DEV:-/c/ps2dev}"
	# The Windows toolchain is 32-bit and takes its DLLs from mingw32.
	PATH="/mingw32/bin:/usr/bin:$PATH"
	# Whoever called may have said that paths stay as they are: then the compiler, a Windows program, finds no header of the SDK.
	unset MSYS_NO_PATHCONV MSYS2_ARG_CONV_EXCL
	# Without a temp folder the compiler tries to write to the Windows system folder.
	if [ ! -d "$PS2DEV/ee/bin" ]; then echo "ps2env.sh: no toolchain in $PS2DEV. Unpack ps2dev there, or set PS2DEV to its folder." >&2; return 1 2>/dev/null || exit 1; fi
	mkdir -p "$PS2DEV/tmp"
	TMP="$(cygpath -m "$PS2DEV/tmp")"
	export TMP TEMP="$TMP" TMPDIR="$TMP"
	;;
*)
	export PS2DEV="${PS2DEV:-/usr/local/ps2dev}"
	;;
esac
export PS2SDK="$PS2DEV/ps2sdk" GSKIT="$PS2DEV/gsKit"
export PATH="$PS2DEV/bin:$PS2DEV/ee/bin:$PS2DEV/iop/bin:$PS2DEV/dvp/bin:$PS2SDK/bin:$PATH"
