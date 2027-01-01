# Packed files
Any file of the disc may be packed; the first four bytes say so. Made by `converter/crates/pack`, read by `runtime/core/packed.h`. Little-endian.

| At | | |
|---|---|---|
| 0 | u32 | `PACK` |
| 4 | u32 | *size*: bytes of the file when it is unpacked, 1 to 64 MiB |
| 8 | u32 | *room*: bytes of memory in which it can be unpacked where it lies, a multiple of 64 |
| 12 | u32 | *packed*: bytes of the packed file, all of it |
| 16 | | one block of LZ4 |

**The block** is what the LZ4 format calls one, as its public description says: *sequences* of a token (upper half: how many letters, lower half: length of
the copy less 4; 15: bytes follow that are added, until one is not 255), the letters, and the distance of the copy in two bytes, at most 65,535. The last
sequence has letters only. The packer also keeps the format's rules for the end: the last 5 bytes are letters, and no copy begins in the last 12.

It can be unpacked while the rest is still on the disc, and a little in every picture: between two sequences nothing has to be remembered but two places.
A sequence is begun when it is there whole, or its letters are: what has been unpacked may already lie over what was read, so nothing can be read twice.

**Where it lies.** The packed file is read to the *end* of *room* bytes and unpacked to their beginning. *room* is *size* and LZ4's margin for this,
a 256th of the block and 32 bytes: so no byte is written before it was read.
