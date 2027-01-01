        .macro module name
        .balign 64
        .global \name\()_start
        .global \name\()_end
\name\()_start:
        .incbin "\name\().irx"
\name\()_end:
        .endm
        .data
        module sio2man
        module padman
        module mcman
        module mcserv
        module libsd
        module voices
        module raw
