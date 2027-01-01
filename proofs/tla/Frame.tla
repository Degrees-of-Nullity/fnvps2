------------------------------- MODULE Frame -------------------------------
(* How a frame gets from the EE (main processor) to the screen in runtime/.  *)
(* One module for the three ways of running the EE:                          *)
(*   "wait"    build, start, wait, show            renderer_draw as it is    *)
(*   "pieces"  start each piece while the next is built     docs/cost-model  *)
(*   "beside"  build frame n+1 while frame n is drawn       docs/cost-model  *)
(* docs/proofs.md says what each action stands for in the code, which facts  *)
(* about the machine are assumed, and what the results do and do not mean.   *)
(*                                                                           *)
(* A chain is any sequence  begin (constants | register | batch)* finish.    *)
(* The next element is chosen when the DMA reads it. No action of the EE     *)
(* depends on the choice, so this gives the same runs as choosing it when    *)
(* the chain is built, and chains need no greatest length.                   *)
EXTENDS Naturals, Sequences

CONSTANTS
    Variant,    \* "wait", "pieces", "beside"
    Pieces,     \* pieces of a chain; 1 unless Variant = "pieces"
    FifoSize,   \* chain elements between the DMA and the VIF
    GsSize,     \* packets in the GS that are not drawn yet
    FirstBack,  \* the picture drawn first; picture 0 is on the screen then. In the code: 0
    Loads,      \* TRUE: the player may go to another room between frames
    Change,     \* the deliberate mistakes, a set of names; {} for the protocol itself
    Timely,     \* TRUE: from the field interrupt to the flip takes less than the blank
    Drained,    \* TRUE: what a finished upload leaves in the GIF's FIFO is gone before the next chain
    Values,     \* TRUE: data have names (frame, version, which batch). Only invariants look at them, so
                \* FALSE gives the same runs with fewer states
    Latched     \* TRUE: a new picture appears at the next field and not at once

ASSUME Variant \in {"wait", "pieces", "beside"} /\ Pieces \in 1..8 /\ FifoSize \in 1..4 /\ GsSize \in 1..4

Has(name) == name \in Change
None == 9
M == IF ~Values THEN 1 ELSE IF Variant = "beside" THEN 5 ELSE 4    \* frames are counted modulo M; invariant Window makes that exact
Bit == {0, 1}
Unset == 2                  \* for elements that carry no version
Idle == [k |-> "none", f |-> None, c |-> None, cv |-> Unset, tv |-> Unset, n |-> Unset]

VARIABLES
    \* EE
    pc, k, f, back, sent, drawing, loading,
    chain,      \* chain[c][p]: the frame whose piece p lies in chain c
    dirty,      \* what the EE wrote and only its cache holds
    \* DMA channel 1, and the versions of what it has read so far
    dma, gen, fifo,
    \* VIF1, VU1 and VU1's memory: two buffers, each an input and an output
    vif, tops, vu, vin, vout, vconst,
    \* GIF and GS
    path1, path3, gs, target, register, finish, picture,
    \* the screen
    shown, chosen, scan, since, signal

ee == <<pc, k, f, back, sent, drawing, loading, chain, dirty>>
front == <<dma, gen, fifo>>
vus == <<vif, tops, vu, vin, vout, vconst>>
back_end == <<path1, path3, gs, target, register, finish, picture>>
screen == <<shown, chosen, scan, since, signal>>
vars == <<ee, front, vus, back_end, screen>>

DmaOff == [on |-> FALSE, c |-> None, f |-> None, p |-> 0, at |-> "off", hold |-> FALSE, twice |-> FALSE]

Init ==
    /\ pc = "top" /\ k = 1 /\ f = 0 /\ back = FirstBack /\ sent = 0 /\ drawing = FALSE /\ loading = FALSE
    /\ chain = [c \in Bit |-> [p \in 1..Pieces |-> None]] /\ dirty = {}
    /\ dma = DmaOff /\ gen = [cv |-> 0, tv |-> 0, n |-> 0, ready |-> {}] /\ fifo = <<>>
    /\ vif = [st |-> "idle", op |-> Idle] /\ tops = 0 /\ vu = [st |-> "idle", b |-> 0, op |-> Idle]
    /\ vin = [b \in Bit |-> None] /\ vout = [b \in Bit |-> None] /\ vconst = 0
    /\ path1 = [st |-> "none", b |-> 0, op |-> Idle] /\ path3 = "none" /\ gs = <<>>
    /\ target = None /\ register = 0 /\ finish = FALSE
    /\ picture = [p \in Bit |-> [f |-> None, done |-> FALSE]]
    /\ shown = 0 /\ chosen = 0 /\ scan = "picture" /\ since = 0 /\ signal = 0

----------------------------------------------------------------------------
(* The EE. Each action ends the work that pc names and starts the next.      *)

Goto(next) == pc' = next

\* main.cpp, the loop: go through a door, or draw the next picture.
Top ==
    /\ pc = "top"
    /\ \/ /\ Goto("build") /\ UNCHANGED loading
       \/ /\ Loads
          /\ IF Variant = "beside" /\ drawing /\ ~Has("load without waiting")
             THEN Goto("wait dma") /\ loading' = TRUE            \* renderer_idle
             ELSE Goto("load") /\ UNCHANGED loading
    /\ k' = 1 /\ sent' = 0
    /\ UNCHANGED <<f, back, drawing, chain, dirty, front, vus, back_end, screen>>

\* region_reset, disc_read_room: the old room, its packets and both chains are overwritten.
\* upload_textures: over the GIF's own channel; waits for the DMA only.
LoadEnds ==
    /\ pc = "load"
    /\ Goto("upload") /\ path3' = "upload"
    /\ chain' = [c \in Bit |-> [p \in 1..Pieces |-> None]]
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, dirty, front, vus, path1, gs, target, register, finish, picture, screen>>

\* build_packets, chains[] = region_take, shown_at = fields. The packets are still in the cache.
UploadEnds ==
    /\ pc = "upload" /\ path3 = "upload"
    /\ Goto("build") /\ path3' = "rest" /\ dirty' = {<<"room">>} /\ since' = 0
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, front, vus, path1, gs, target, register, finish, picture,
                   shown, chosen, scan, signal>>

\* chain_build, or a piece of it.
BuildEnds ==
    /\ pc = "build"
    /\ chain' = [chain EXCEPT ![back][k] = f]
    /\ dirty' = dirty \cup {<<"chain", back, k>>}
    /\ Goto(IF Has("no cache flush") THEN "flushed" ELSE "flush")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, front, vus, back_end, screen>>

\* FlushCache(0) writes everything back.
Flush ==
    /\ pc = "flush" /\ dirty' = {} /\ Goto("flushed")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, front, vus, back_end, screen>>

\* dma_channel_send_chain. If the channel is still running, `twice` records the mistake.
Start(p) ==
    dma' = [on |-> TRUE, c |-> back, f |-> f, p |-> p, at |-> IF p = 1 THEN "begin" ELSE "body", hold |-> FALSE,
            twice |-> dma.on]

Quiet == ~Drained \/ path3 = "none"

\* What follows the flush depends on the variant.
Flushed ==
    /\ pc = "flushed"
    /\ CASE Variant = "wait" ->
              /\ Quiet /\ Start(1) /\ sent' = 1 /\ Goto("wait dma") /\ UNCHANGED k
         [] Variant = "beside" ->
              /\ Goto(IF ~drawing /\ ~Has("no drawing flag") THEN "start" ELSE "wait dma")
              /\ UNCHANGED <<dma, sent, k>>
         [] Variant = "pieces" ->
              \* Start the oldest piece that waits, if the channel is free.
              /\ IF ~dma.on \/ Has("start without looking")
                 THEN Quiet /\ Start(sent + 1) /\ sent' = sent + 1
                 ELSE UNCHANGED <<dma, sent>>
              /\ IF k < Pieces THEN k' = k + 1 /\ Goto("build")
                 ELSE UNCHANGED k /\ Goto(IF Has("rest not sent") THEN "wait dma" ELSE "rest")
    /\ UNCHANGED <<f, back, drawing, loading, chain, dirty, gen, fifo, vus, back_end, screen>>

\* "pieces": what is left after the last call.
Rest ==
    /\ pc = "rest"
    /\ IF sent = Pieces THEN Goto("wait dma") /\ UNCHANGED <<dma, sent>>
       ELSE ~dma.on /\ Start(sent + 1) /\ sent' = sent + 1 /\ UNCHANGED pc
    /\ UNCHANGED <<k, f, back, drawing, loading, chain, dirty, gen, fifo, vus, back_end, screen>>

\* dma_channel_wait
WaitDma ==
    /\ pc = "wait dma" /\ (~dma.on \/ Has("no dma wait"))
    /\ Goto(IF Has("no finish wait") THEN "drain" ELSE "wait finish")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, dirty, front, vus, back_end, screen>>

\* draw_wait_finish: waits for the flag and clears it.
WaitFinish ==
    /\ pc = "wait finish" /\ finish /\ finish' = FALSE
    /\ Goto(IF Has("finish waited for twice") THEN "wait finish again" ELSE "drain")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, dirty, front, vus, path1, path3, gs, target, register, picture, screen>>

WaitFinishAgain ==
    /\ pc = "wait finish again" /\ finish /\ finish' = FALSE /\ Goto("drain")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, dirty, front, vus, path1, path3, gs, target, register, picture, screen>>

\* PollSema: a field that began before now does not count.
Drain ==
    /\ pc = "drain" /\ signal' = (IF Has("old signal kept") THEN signal ELSE 0)
    /\ Goto(IF Has("no field wait") THEN "flip" ELSE "wait field")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, dirty, front, vus, back_end, shown, chosen, scan, since>>

\* do WaitSema while (fields - shown_at < 2)
WaitField ==
    /\ pc = "wait field" /\ signal = 1 /\ signal' = 0
    /\ Goto(IF since < 2 THEN "wait field" ELSE "flip")
    /\ UNCHANGED <<k, f, back, sent, drawing, loading, chain, dirty, front, vus, back_end, shown, chosen, scan, since>>

NextFrame == /\ f' = (f + 1) % M
             /\ back' = IF Has("same picture again") THEN back ELSE 1 - back

\* graph_set_framebuffer_filtered, shown_at = fields
Flip ==
    /\ pc = "flip"
    /\ LET p == IF Variant = "beside" THEN 1 - back ELSE back
           skip == loading /\ Has("last picture not shown")
       IN /\ chosen' = (IF skip THEN chosen ELSE p)
          /\ shown' = (IF skip \/ Latched THEN shown ELSE p)
    /\ since' = 0
    /\ IF Variant = "beside"
       THEN /\ IF loading THEN Goto("load") /\ drawing' = FALSE ELSE Goto("start") /\ UNCHANGED drawing
            /\ loading' = FALSE /\ UNCHANGED <<f, back>>
       ELSE Goto("top") /\ NextFrame /\ UNCHANGED <<drawing, loading>>
    /\ UNCHANGED <<k, sent, chain, dirty, front, vus, back_end, scan, signal>>

\* "beside": the chain just built goes out, and nobody waits for it now.
StartBeside ==
    /\ pc = "start" /\ Quiet /\ Start(1)
    /\ drawing' = TRUE /\ NextFrame /\ Goto("top")
    /\ UNCHANGED <<k, sent, loading, chain, dirty, gen, fifo, vus, back_end, screen>>

EE == \/ Top \/ LoadEnds \/ UploadEnds \/ BuildEnds \/ Flush \/ Flushed \/ Rest \/ WaitDma \/ WaitFinish
      \/ WaitFinishAgain \/ Drain \/ WaitField \/ Flip \/ StartBeside

----------------------------------------------------------------------------
(* The DMA channel reads the chain and what it refers to.                    *)

\* An element carries the versions it brings or needs: constants, register, and which of two batches it is.
Op(kind, g) == [k |-> kind, f |-> dma.f, c |-> dma.c,
                cv |-> IF kind \in {"constants", "batch"} THEN g.cv ELSE Unset,
                tv |-> IF kind \in {"register", "batch"} THEN g.tv ELSE Unset,
                n |-> IF kind = "batch" THEN g.n ELSE Unset]
Other(bit) == IF Values THEN 1 - bit ELSE bit
Room == dma.on /\ ~dma.hold /\ Len(fifo) < FifoSize
Last == dma.p = Pieces
Put(kind, g) == fifo' = Append(fifo, Op(kind, g)) /\ gen' = g

DmaBegin ==
    /\ Room /\ dma.at = "begin"
    /\ Put("begin", [gen EXCEPT !.ready = {}]) /\ dma' = [dma EXCEPT !.at = "body"]
    /\ UNCHANGED <<ee, vus, back_end, screen>>

DmaConstants ==
    /\ Room /\ dma.at = "body"
    /\ Put("constants", [gen EXCEPT !.cv = Other(@), !.ready = @ \cup {"constants"}]) /\ UNCHANGED dma
    /\ UNCHANGED <<ee, vus, back_end, screen>>

DmaRegister ==
    /\ Room /\ dma.at = "body"
    /\ Put("register", [gen EXCEPT !.tv = Other(@), !.ready = @ \cup {"register"}]) /\ UNCHANGED dma
    /\ UNCHANGED <<ee, vus, back_end, screen>>

\* A batch is larger than the FIFO: the DMA goes on reading it while the VIF unpacks (hold).
DmaBatch ==
    /\ Room /\ dma.at = "body" /\ gen.ready = {"constants", "register"}
    /\ Put("batch", [gen EXCEPT !.n = Other(@)]) /\ dma' = [dma EXCEPT !.hold = TRUE]
    /\ UNCHANGED <<ee, vus, back_end, screen>>

DmaBatchRead ==
    /\ dma.hold /\ vif.st = "unpack" /\ fifo = <<>> /\ dma' = [dma EXCEPT !.hold = FALSE]
    /\ UNCHANGED <<ee, gen, fifo, vus, back_end, screen>>

\* finish() in the last piece; the others just end.
DmaFinish ==
    /\ dma.at = "body" /\ ~dma.hold
    /\ IF Last \/ Has("finish in every piece")
       THEN Room /\ Put("finish", gen)
       ELSE dma.on /\ UNCHANGED <<gen, fifo>>
    /\ dma' = [dma EXCEPT !.at = "end"]
    /\ UNCHANGED <<ee, vus, back_end, screen>>

\* The `end` tag. Without it the DMA runs on into the next piece.
DmaEnd ==
    /\ dma.on /\ dma.at = "end"
    /\ dma' = IF ~Last /\ Has("pieces without an end") THEN [dma EXCEPT !.p = @ + 1, !.at = "body"]
              ELSE [DmaOff EXCEPT !.twice = dma.twice]
    /\ UNCHANGED <<ee, gen, fifo, vus, back_end, screen>>

Dma == DmaBegin \/ DmaConstants \/ DmaRegister \/ DmaBatch \/ DmaBatchRead \/ DmaFinish \/ DmaEnd

----------------------------------------------------------------------------
(* VIF1 takes the elements one after another.                                *)

ToGs(op) == op.k \in {"begin", "register", "finish"}
VuIdle == vu.st = "idle"

VifTake ==
    /\ vif.st = "idle" /\ fifo # <<>>
    /\ vif' = [st |-> IF Head(fifo).k = "batch" THEN "unpack" ELSE "wait", op |-> Head(fifo)]
    /\ fifo' = Tail(fifo)
    /\ UNCHANGED <<ee, dma, gen, tops, vu, vin, vout, vconst, back_end, screen>>

\* Writer::registers: FLUSH, then DIRECT when the GIF is free. PATH1 goes first.
FlushDone ==
    \/ Has("no flush")
    \/ VuIdle /\ (Has("flushe for flush") \/ path1.st = "none") /\ (Has("flusha at begin") /\ vif.op.k = "begin" => path3 = "none")
VifDirect ==
    /\ vif.st = "wait" /\ ToGs(vif.op) /\ FlushDone /\ path1.st = "none" /\ path3 # "sending"
    /\ vif' = [vif EXCEPT !.st = "direct"]
    /\ UNCHANGED <<ee, front, tops, vu, vin, vout, vconst, back_end, screen>>
VifDirectEnds ==
    /\ vif.st = "direct" /\ Len(gs) < GsSize
    /\ gs' = Append(gs, vif.op) /\ vif' = [st |-> "idle", op |-> Idle]
    /\ UNCHANGED <<ee, front, tops, vu, vin, vout, vconst, path1, path3, target, register, finish, picture, screen>>

\* constants(): FLUSHE, then UNPACK to quadwords 0-7.
VifConstants ==
    /\ vif.st = "wait" /\ vif.op.k = "constants" /\ (VuIdle \/ Has("no flushe"))
    /\ vif' = [vif EXCEPT !.st = "constants"]
    /\ UNCHANGED <<ee, front, tops, vu, vin, vout, vconst, back_end, screen>>
VifConstantsEnd ==
    /\ vif.st = "constants" /\ vconst' = vif.op.cv /\ vif' = [st |-> "idle", op |-> Idle]
    /\ UNCHANGED <<ee, front, tops, vu, vin, vout, back_end, screen>>

\* vertices(): UNPACK from TOPS on, then MSCAL, which waits for VU1 and changes the buffer.
Into == IF Has("unpack without tops") THEN 0 ELSE tops
VifUnpacked ==
    /\ vif.st = "unpack" /\ ~(dma.hold /\ fifo = <<>>)
    /\ vin' = [vin EXCEPT ![Into] = vif.op.n] /\ vif' = [vif EXCEPT !.st = "mscal"]
    /\ UNCHANGED <<ee, front, tops, vu, vout, vconst, back_end, screen>>
VifMscal ==
    /\ vif.st = "mscal" /\ VuIdle
    /\ vu' = [st |-> "run", b |-> tops, op |-> vif.op] /\ tops' = 1 - tops /\ vif' = [st |-> "idle", op |-> Idle]
    /\ UNCHANGED <<ee, front, vin, vout, vconst, back_end, screen>>

Vif == VifTake \/ VifDirect \/ VifDirectEnds \/ VifConstants \/ VifConstantsEnd \/ VifUnpacked \/ VifMscal

----------------------------------------------------------------------------
(* VU1: world.vsm reads one buffer, writes its output, kicks, ends.          *)

Kick == path1' = [st |-> "queued", b |-> vu.b, op |-> vu.op]
VuDone == vu' = [st |-> "idle", b |-> 0, op |-> Idle]

VuComputed ==
    /\ vu.st = "run" /\ ~Has("kick before the last store")
    /\ vout' = [vout EXCEPT ![vu.b] = vin[vu.b]] /\ vin' = [vin EXCEPT ![vu.b] = None]
    /\ vu' = [vu EXCEPT !.st = "kick"]
    /\ UNCHANGED <<ee, front, vif, tops, vconst, back_end, screen>>
\* XGKICK waits until the one before has been sent.
VuKick ==
    /\ vu.st = "kick" /\ path1.st = "none" /\ Kick /\ VuDone
    /\ UNCHANGED <<ee, front, vif, tops, vin, vout, vconst, path3, gs, target, register, finish, picture, screen>>
\* The mistake: XGKICK moved up while the schedule was changed.
VuKickEarly ==
    /\ vu.st = "run" /\ Has("kick before the last store") /\ path1.st = "none" /\ Kick
    /\ vout' = [vout EXCEPT ![vu.b] = vin[vu.b]] /\ vu' = [vu EXCEPT !.st = "late"]
    /\ UNCHANGED <<ee, front, vif, tops, vin, vconst, path3, gs, target, register, finish, picture, screen>>
VuLateEnds ==
    /\ vu.st = "late" /\ VuDone /\ vin' = [vin EXCEPT ![vu.b] = None]
    /\ UNCHANGED <<ee, front, vif, tops, vout, vconst, back_end, screen>>

Vu == VuComputed \/ VuKick \/ VuKickEarly \/ VuLateEnds

----------------------------------------------------------------------------
(* The GIF sends one packet at a time to the GS, which draws in that order.  *)

Path1Starts ==
    /\ path1.st = "queued" /\ vif.st # "direct" /\ path3 # "sending" /\ path1' = [path1 EXCEPT !.st = "active"]
    /\ UNCHANGED <<ee, front, vus, path3, gs, target, register, finish, picture, screen>>
Path1Ends ==
    /\ path1.st = "active" /\ Len(gs) < GsSize
    /\ gs' = Append(gs, [path1.op EXCEPT !.cv = Unset, !.n = Unset]) /\ vout' = [vout EXCEPT ![path1.b] = None]
    /\ path1' = [st |-> "none", b |-> 0, op |-> Idle]
    /\ UNCHANGED <<ee, front, vif, tops, vu, vin, vconst, path3, target, register, finish, picture, screen>>

\* The end of an upload: at most 16 quadwords that the DMA has already delivered.
Path3Starts ==
    /\ path3 = "rest" /\ path1.st = "none" /\ vif.st # "direct" /\ path3' = "sending"
    /\ UNCHANGED <<ee, front, vus, path1, gs, target, register, finish, picture, screen>>
Path3Ends ==
    /\ path3 = "sending" /\ path3' = "none"
    /\ UNCHANGED <<ee, front, vus, path1, gs, target, register, finish, picture, screen>>

\* The GS has drawn the oldest packet. FINISH is raised when everything before it is drawn.
GsDraws ==
    /\ gs # <<>> /\ gs' = Tail(gs)
    /\ LET op == Head(gs) IN
         /\ target' = (IF op.k = "begin" THEN op.c ELSE target)
         /\ register' = (IF op.k = "register" THEN op.tv ELSE register)
         /\ picture' = (CASE op.k = "begin" -> [picture EXCEPT ![op.c] = [f |-> op.f, done |-> FALSE]]
                          [] op.k = "finish" /\ target # None -> [picture EXCEPT ![target].done = TRUE]
                          [] OTHER -> picture)
         /\ finish' = (finish \/ op.k = "finish")
    /\ UNCHANGED <<ee, front, vus, path1, path3, screen>>

Gif == Path1Starts \/ Path1Ends
Upload == Path3Starts \/ Path3Ends

----------------------------------------------------------------------------
(* The screen: a field ends, the interrupt comes, the next field begins.     *)

\* on_field: fields + 1, iSignalSema (at most 1).
FieldEnds ==
    /\ scan = "picture" /\ scan' = "blank" /\ since' = (IF since < 2 THEN since + 1 ELSE 2) /\ signal' = 1
    /\ shown' = (IF Latched THEN chosen ELSE shown)
    /\ UNCHANGED <<ee, front, vus, back_end, chosen>>
FieldBegins ==
    /\ scan = "blank" /\ ~(Timely /\ (pc = "flip" \/ (pc = "wait field" /\ signal = 1)))
    /\ scan' = "picture"
    /\ UNCHANGED <<ee, front, vus, back_end, shown, chosen, since, signal>>

----------------------------------------------------------------------------
Next == EE \/ Dma \/ Vif \/ Vu \/ Gif \/ Upload \/ GsDraws \/ FieldEnds \/ FieldBegins

\* Each unit goes on when it can. Strong fairness for DmaFinish says that a chain is finite.
Fairness == /\ WF_vars(EE) /\ WF_vars(Dma) /\ SF_vars(DmaFinish) /\ WF_vars(Vif) /\ WF_vars(Vu)
            /\ WF_vars(Gif) /\ WF_vars(Upload) /\ WF_vars(GsDraws) /\ WF_vars(FieldEnds) /\ WF_vars(FieldBegins)

Safe == Init /\ [][Next]_vars
Spec == Safe /\ Fairness

----------------------------------------------------------------------------
(* What each unit reads and writes now, or may still read.                   *)

Buffer(b, half) == <<"vu", IF Has("offset of an input only") THEN b + half ELSE 2 * b + half>>
Input(b) == Buffer(b, 0)
Output(b) == Buffer(b, 1)
ChainOf(c) == {<<"chain", c, p>> : p \in 1..Pieces}
InGs == {gs[i] : i \in 1..Len(gs)} \cup (IF path1.st = "active" THEN {path1.op} ELSE {})
        \cup (IF vif.st = "direct" THEN {vif.op} ELSE {})

Writes ==
    [ee |-> CASE pc = "build" -> {<<"chain", back, k>>}
              [] pc = "load" -> {<<"room">>} \cup ChainOf(0) \cup ChainOf(1)
              [] OTHER -> {},
     dma |-> {},
     vif |-> CASE vif.st = "unpack" -> {Input(Into)} [] vif.st = "constants" -> {<<"constants">>} [] OTHER -> {},
     vu |-> IF vu.st \in {"run", "late"} THEN {Output(vu.b)} ELSE {},
     path1 |-> {},
     path3 |-> IF path3 # "none" THEN {<<"textures">>} ELSE {},
     gs |-> {<<"picture", op.c>> : op \in {o \in InGs : o.k # "register"}},
     screen |-> {}]

Reads ==
    [ee |-> {},
     dma |-> IF ~dma.on THEN {}
             ELSE LET last == IF Has("pieces without an end") THEN Pieces ELSE dma.p
                  IN {<<"room">>} \cup {<<"chain", dma.c, p>> : p \in dma.p..last},
     vif |-> {},
     vu |-> IF vu.st \in {"run", "late"} THEN {Input(vu.b), <<"constants">>} ELSE {},
     path1 |-> IF path1.st # "none" THEN {Output(path1.b)} ELSE {},
     path3 |-> {},
     gs |-> IF \E op \in InGs : op.k = "batch" THEN {<<"textures">>} ELSE {},
     screen |-> {<<"picture", shown>>}]

Units == {"ee", "dma", "vif", "vu", "path1", "path3", "gs", "screen"}

\* 1. Nothing is written while another unit may still read or write it.
NoOverlap == LET w == Writes  r == Reads
             IN \A u \in Units : w[u] # {} => \A v \in Units \ {u} : \A x \in w[u] : x \notin r[v] /\ x \notin w[v]

\* 2. The DMA reads what was meant: written back, and of the frame it was started for.
Coherent == dma.on => /\ {<<"room">>, <<"chain", dma.c, dma.p>>} \cap dirty = {}
                      /\ chain[dma.c][dma.p] = dma.f

\* 3. A channel that runs is not started again.
StartedOnce == ~dma.twice

\* 4. VU1 works on the batch and the constants that stand before its MSCAL in the chain.
RightInput == vu.st \in {"run", "late"} => vconst = vu.op.cv /\ vin[vu.b] = vu.op.n
RightOutput == path1.st # "none" => vout[path1.b] = path1.op.n

\* 5. The GS draws in the order of the chain, with the registers set there.
InOrder == vif.st = "direct" => VuIdle /\ path1.st = "none"
RightRegisters == gs # <<>> /\ Head(gs).k # "begin" =>
    /\ target = Head(gs).c /\ picture[target] = [f |-> Head(gs).f, done |-> FALSE]
    /\ Head(gs).k = "batch" => register = Head(gs).tv

\* 6. No torn picture: changed only in the blank, and only to one that is whole.
FlipInBlank == pc = "flip" => scan = "blank"
Whole == picture[shown].f # None => picture[shown].done

\* The same from the second picture on, that is, once both have been drawn into.
Second == \A p \in Bit : picture[p].f # None
LaterNoOverlap == Second => NoOverlap
LaterWhole == Second => Whole

\* 7. Frame numbers modulo M are never confused: nothing is M - 1 or more frames old.
Labels ==
          {chain[c][p] : c \in Bit, p \in 1..Pieces} \cup {picture[p].f : p \in Bit} \cup {dma.f, vif.op.f, vu.op.f, path1.op.f}
          \cup {gs[i].f : i \in 1..Len(gs)} \cup {fifo[i].f : i \in 1..Len(fifo)}
Window == (f + 1) % M \notin Labels

(* States that differ only in the names of things run alike: frame numbers can be shifted, the two       *)
(* pictures (with their chains) exchanged, the two buffers exchanged, the version bits flipped. View     *)
(* names them from where the EE, the VIF and the DMA stand, so TLC visits one state of each such class.  *)
(* Only for Change = {} and for safety. Row D-1 of run.py goes without it.                               *)
Age(x) == IF x = None THEN None ELSE (f + M - x) % M
Pic(c) == IF c = None THEN None ELSE IF c = back THEN 0 ELSE 1
Rel(bit, now) == IF bit \notin Bit THEN bit ELSE IF bit = now THEN 0 ELSE 1
Element(op) == <<op.k, Age(op.f), Pic(op.c), Rel(op.cv, gen.cv), Rel(op.tv, gen.tv), Rel(op.n, gen.n)>>
Elements(q) == [i \in 1..Len(q) |-> Element(q[i])]
Unit(u) == <<u.st, IF u.op = Idle THEN 0 ELSE Rel(u.b, tops), Element(u.op)>>
View == <<pc, k, sent, drawing, loading, [p \in 1..Pieces |-> <<Age(chain[back][p]), Age(chain[1 - back][p])>>],
          {IF x = <<"room">> THEN x ELSE <<"chain", Pic(x[2]), x[3]>> : x \in dirty},
          Age(dma.f), Pic(dma.c), dma.on, dma.p, dma.at, dma.hold, dma.twice, gen.ready, Elements(fifo), vif.st, Element(vif.op),
          Unit(vu), Unit(path1), <<Rel(vin[tops], gen.n), Rel(vin[1 - tops], gen.n), Rel(vout[tops], gen.n), Rel(vout[1 - tops], gen.n)>>,
          Rel(vconst, gen.cv), path3, Elements(gs), Pic(target), Rel(register, gen.tv), finish,
          <<Age(picture[back].f), picture[back].done, Age(picture[1 - back].f), picture[1 - back].done>>,
          Pic(shown), Pic(chosen), scan, since, signal>>

TypeOK == /\ sent \in 0..Pieces /\ k \in 1..Pieces /\ f \in 0..(M - 1) /\ back \in Bit /\ Len(fifo) <= FifoSize
          /\ Len(gs) <= GsSize /\ since \in 0..2 /\ signal \in Bit

----------------------------------------------------------------------------
(* Pictures come in order and none is left out; each one built is shown.     *)
FrameShown == picture[shown].f
OneAfterAnother ==
    [][FrameShown' # FrameShown => FrameShown' = (IF FrameShown = None THEN 0 ELSE (FrameShown + 1) % M)]_vars

GoesOn == []<>(pc = "flip")
EachIsShown == \A g \in 0..(M - 1) : (pc = "flush" /\ k = Pieces /\ f = g) ~> (picture[shown] = [f |-> g, done |-> TRUE])
=============================================================================
