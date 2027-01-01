------------------------------ MODULE MapLoad ------------------------------
(* On-demand loading and release of the wrist-computer map tab (law 30.2).  *)
(* - While closed outdoors, zero transient RAM and zero spare VRAM are held.*)
(* - Opening waits until no conflicting disc read is active, validates WMAP *)
(*   into <= 24 KiB via region_top, and falls back to VECTOR if data, RAM,  *)
(*   or VRAM is unavailable.                                                *)
(* - Closing waits for any in-flight DMA frame reading SHEET_MAP before     *)
(*   releasing VRAM and region_top.                                         *)
EXTENDS Naturals

CONSTANTS Change

Has(rule) == rule \in Change
Phases == {"CLOSED", "LOADING", "READY", "VECTOR", "CLOSING"}
Outcomes == {"OK", "BAD", "NO_RAM", "NO_VRAM"}

VARIABLES phase, ram_used, vram_used, dma_drawn, disc_busy, outcome
vars == <<phase, ram_used, vram_used, dma_drawn, disc_busy, outcome>>

Init ==
    /\ phase = "CLOSED"
    /\ ram_used = 0
    /\ vram_used = 0
    /\ dma_drawn = FALSE
    /\ disc_busy = FALSE
    /\ outcome = "OK"

StartDisc ==
    /\ ~disc_busy
    /\ phase # "LOADING"
    /\ disc_busy' = TRUE
    /\ UNCHANGED <<phase, ram_used, vram_used, dma_drawn, outcome>>

EndDisc ==
    /\ disc_busy
    /\ disc_busy' = FALSE
    /\ UNCHANGED <<phase, ram_used, vram_used, dma_drawn, outcome>>

BeginLoad ==
    /\ phase = "CLOSED"
    /\ (Has("overlap disc") \/ ~disc_busy)
    /\ \E o \in Outcomes :
        /\ phase' = "LOADING"
        /\ outcome' = o
        /\ ram_used' = IF o = "NO_RAM" THEN 0 ELSE 1
        /\ vram_used' = 0
    /\ UNCHANGED <<dma_drawn, disc_busy>>

LoadEnd ==
    /\ phase = "LOADING"
    /\ IF outcome = "OK" THEN
           /\ phase' = "READY"
           /\ ram_used' = 1
           /\ vram_used' = 1
       ELSE IF outcome = "NO_VRAM" THEN
           /\ phase' = IF Has("no fallback") THEN "LOADING" ELSE "VECTOR"
           /\ ram_used' = 1
           /\ vram_used' = 0
       ELSE
           /\ phase' = IF Has("no fallback") THEN "LOADING" ELSE "VECTOR"
           /\ ram_used' = 0
           /\ vram_used' = 0
    /\ UNCHANGED <<dma_drawn, disc_busy, outcome>>

SendFrame ==
    /\ phase = "READY"
    /\ ~dma_drawn
    /\ dma_drawn' = TRUE
    /\ UNCHANGED <<phase, ram_used, vram_used, disc_busy, outcome>>

DrawDone ==
    /\ dma_drawn
    /\ dma_drawn' = FALSE
    /\ UNCHANGED <<phase, ram_used, vram_used, disc_busy, outcome>>

StartClose ==
    /\ phase \in {"READY", "VECTOR"}
    /\ phase' = "CLOSING"
    /\ UNCHANGED <<ram_used, vram_used, dma_drawn, disc_busy, outcome>>

FinishClose ==
    /\ phase = "CLOSING"
    /\ ~Has("never drains")
    /\ (Has("free while drawn") \/ ~dma_drawn)
    /\ phase' = "CLOSED"
    /\ ram_used' = IF Has("leak on close") THEN ram_used ELSE 0
    /\ vram_used' = 0
    /\ UNCHANGED <<dma_drawn, disc_busy, outcome>>

Next ==
    \/ StartDisc \/ EndDisc
    \/ BeginLoad \/ LoadEnd
    \/ SendFrame \/ DrawDone
    \/ StartClose \/ FinishClose

Safe == Init /\ [][Next]_vars
Spec == Safe /\ WF_vars(LoadEnd) /\ WF_vars(DrawDone) /\ WF_vars(FinishClose)

-----------------------------------------------------------------------------
TypeOK ==
    /\ phase \in Phases
    /\ ram_used \in {0, 1}
    /\ vram_used \in {0, 1}
    /\ dma_drawn \in BOOLEAN
    /\ disc_busy \in BOOLEAN
    /\ outcome \in Outcomes

ClosedIsFree == phase = "CLOSED" => (ram_used = 0 /\ vram_used = 0)
NoFreeWhileDrawn == dma_drawn => vram_used = 1
NoDiscOverlap == phase = "LOADING" => ~disc_busy
VectorHasNoVram == phase = "VECTOR" => vram_used = 0

Ends ==
    /\ [](phase = "LOADING" => <>(phase \in {"READY", "VECTOR"}))
    /\ [](phase = "CLOSING" => <>(phase = "CLOSED"))
=============================================================================
