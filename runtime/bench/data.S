# The Kilnlight demo, made by code in converter/: no data from any game.
        .data
        .balign 64
        .global kiln_room
kiln_room:
        .incbin "kiln.room"
        .balign 64
        .global answers
answers:
        .incbin "answers.bin"
        .balign 64
        .global kiln_packed
        .global kiln_packed_end
kiln_packed:
        .incbin "kiln.packed"
kiln_packed_end:
        .balign 64
        .global kiln_models
        .global kiln_models_end
kiln_models:
        .incbin "kiln.models"
kiln_models_end:
        .balign 64
