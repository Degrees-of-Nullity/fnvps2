---- MODULE Cache ----
\* Two concurrent converter runs on one cache folder (converter/crates/fnvps2/src/cache.rs, opening.rs, make.rs).
\* Models hold() before Cache::open(), atomic write-to-.new then rename, MAGIC prefix checks,
\* stale .new cleanup on hold(), crashes at any step, and the LockWorks = FALSE network-drive fallback.
EXTENDS Integers, FiniteSets

CONSTANTS
    Runs,           \* e.g. {1, 2}
    LockWorks,      \* TRUE when try_lock() excludes other runs; FALSE on network drives
    InitStranger,   \* TRUE to start with a non-cache file under the entry name
    Change          \* omitted rules (empty set for the real protocol)

VARIABLES
    pc,
    holder,
    entry,
    temps,
    probe,
    strangerNew,
    completedBefore,
    mutatedWhileHeld,
    clobberedTemp,
    readBad

vars == <<pc, holder, entry, temps, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>

PcStates == {"idle", "held", "probed", "ready", "writing_empty", "writing_magic", "writing_full", "done", "refused"}
Entries  == {"none", "valid", "corrupt", "stranger"}
Temps    == {"none", "empty", "magic", "full"}
Probes   == {"none", "present"}

HasMagic(t) == t \in {"magic", "full"}
OpenBeforeHold == "open before hold" \in Change

Init ==
    /\ pc = [r \in Runs |-> "idle"]
    /\ holder = 0
    /\ entry = IF InitStranger THEN "stranger" ELSE "none"
    /\ temps = [r \in Runs |-> "none"]
    /\ probe = [r \in Runs |-> "none"]
    /\ strangerNew = TRUE
    /\ completedBefore = FALSE
    /\ mutatedWhileHeld = FALSE
    /\ clobberedTemp = FALSE
    /\ readBad = FALSE

TypeOK ==
    /\ pc \in [Runs -> PcStates]
    /\ holder \in Runs \cup {0}
    /\ entry \in Entries
    /\ temps \in [Runs -> Temps]
    /\ probe \in [Runs -> Probes]
    /\ strangerNew \in BOOLEAN
    /\ completedBefore \in BOOLEAN
    /\ mutatedWhileHeld \in BOOLEAN
    /\ clobberedTemp \in BOOLEAN
    /\ readBad \in BOOLEAN

\* hold(): acquires folder lock and deletes stale *.new files with MAGIC (unless omitted).
AcquireLock(r) ==
    /\ pc[r] = IF OpenBeforeHold THEN "probed" ELSE "idle"
    /\ IF LockWorks
       THEN IF holder /= 0
            THEN /\ pc' = [pc EXCEPT ![r] = "refused"]
                 /\ UNCHANGED <<holder, entry, temps, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>
            ELSE /\ holder' = r
                 /\ pc' = [pc EXCEPT ![r] = IF OpenBeforeHold THEN "ready" ELSE "held"]
                 /\ IF "no sweep on hold" \in Change
                    THEN /\ UNCHANGED <<temps, probe, strangerNew>>
                    ELSE /\ temps' = [o \in Runs |-> IF HasMagic(temps[o]) THEN "none" ELSE temps[o]]
                         /\ probe' = [o \in Runs |-> IF o = r THEN probe[o] ELSE "none"]
                         /\ strangerNew' = IF "sweep without magic" \in Change THEN FALSE ELSE strangerNew
                 /\ UNCHANGED <<entry, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>
       ELSE /\ pc' = [pc EXCEPT ![r] = IF OpenBeforeHold THEN "ready" ELSE "held"]
            /\ IF "sweep without lock" \in Change
               THEN /\ temps' = [o \in Runs |-> IF o /= r /\ HasMagic(temps[o]) THEN "none" ELSE temps[o]]
                    /\ probe' = [o \in Runs |-> IF o /= r THEN "none" ELSE probe[o]]
               ELSE /\ UNCHANGED <<temps, probe>>
            /\ UNCHANGED <<holder, entry, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>

\* Cache::open() write probe: creates a unique .new file containing MAGIC, then removes it.
ProbeCreate(r) ==
    /\ pc[r] = IF OpenBeforeHold THEN "idle" ELSE "held"
    /\ probe' = [probe EXCEPT ![r] = "present"]
    /\ pc' = [pc EXCEPT ![r] = "probed"]
    /\ mutatedWhileHeld' = (mutatedWhileHeld \/ (holder /= 0 /\ holder /= r))
    /\ UNCHANGED <<holder, entry, temps, strangerNew, completedBefore, clobberedTemp, readBad>>

ProbeRemove(r) ==
    /\ pc[r] = "probed"
    /\ OpenBeforeHold = FALSE
    /\ clobberedTemp' = (clobberedTemp \/ probe[r] = "none")
    /\ probe' = [probe EXCEPT ![r] = "none"]
    /\ pc' = [pc EXCEPT ![r] = "ready"]
    /\ UNCHANGED <<holder, entry, temps, strangerNew, completedBefore, mutatedWhileHeld, readBad>>

ReadEntry(r) ==
    /\ pc[r] = "ready"
    /\ entry \in {"valid", "corrupt"}
    /\ IF entry = "valid"
       THEN /\ pc' = [pc EXCEPT ![r] = "done"]
            /\ UNCHANGED readBad
       ELSE IF "no hash check" \in Change
            THEN /\ readBad' = TRUE
                 /\ pc' = [pc EXCEPT ![r] = "done"]
            ELSE /\ UNCHANGED <<pc, readBad>>
    /\ UNCHANGED <<holder, entry, temps, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp>>

StartWrite(r) ==
    /\ pc[r] = "ready"
    /\ IF "write directly" \in Change
       THEN /\ entry' = IF entry = "stranger" /\ "no ours check" \notin Change THEN "stranger" ELSE "corrupt"
            /\ pc' = [pc EXCEPT ![r] = IF entry = "stranger" /\ "no ours check" \notin Change THEN "done" ELSE "writing_full"]
            /\ UNCHANGED temps
       ELSE IF entry = "stranger" /\ "no ours check" \notin Change
            THEN /\ pc' = [pc EXCEPT ![r] = "done"]
                 /\ UNCHANGED <<entry, temps>>
            ELSE /\ temps' = [temps EXCEPT ![r] = "empty"]
                 /\ pc' = [pc EXCEPT ![r] = "writing_empty"]
                 /\ UNCHANGED entry
    /\ UNCHANGED <<holder, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>

WriteMagic(r) ==
    /\ pc[r] = "writing_empty"
    /\ clobberedTemp' = (clobberedTemp \/ temps[r] /= "empty")
    /\ temps' = [temps EXCEPT ![r] = "magic"]
    /\ pc' = [pc EXCEPT ![r] = "writing_magic"]
    /\ UNCHANGED <<holder, entry, probe, strangerNew, completedBefore, mutatedWhileHeld, readBad>>

WriteBody(r) ==
    /\ pc[r] = "writing_magic"
    /\ clobberedTemp' = (clobberedTemp \/ temps[r] /= "magic")
    /\ temps' = [temps EXCEPT ![r] = "full"]
    /\ pc' = [pc EXCEPT ![r] = "writing_full"]
    /\ UNCHANGED <<holder, entry, probe, strangerNew, completedBefore, mutatedWhileHeld, readBad>>

Rename(r) ==
    /\ pc[r] = "writing_full"
    /\ IF "write directly" \in Change
       THEN /\ entry' = "valid"
            /\ completedBefore' = TRUE
            /\ pc' = [pc EXCEPT ![r] = "done"]
            /\ UNCHANGED <<temps, clobberedTemp>>
       ELSE IF temps[r] /= "full"
            THEN /\ clobberedTemp' = TRUE
                 /\ pc' = [pc EXCEPT ![r] = "done"]
                 /\ UNCHANGED <<entry, temps, completedBefore>>
            ELSE IF entry = "stranger" /\ "no ours check" \notin Change
                 THEN /\ temps' = [temps EXCEPT ![r] = "none"]
                      /\ pc' = [pc EXCEPT ![r] = "done"]
                      /\ UNCHANGED <<entry, completedBefore, clobberedTemp>>
                 ELSE /\ entry' = "valid"
                      /\ temps' = [temps EXCEPT ![r] = "none"]
                      /\ completedBefore' = TRUE
                      /\ pc' = [pc EXCEPT ![r] = "done"]
                      /\ UNCHANGED clobberedTemp
    /\ UNCHANGED <<holder, probe, strangerNew, mutatedWhileHeld, readBad>>

Finish(r) ==
    /\ pc[r] \in {"done", "refused"}
    /\ pc' = [pc EXCEPT ![r] = "idle"]
    /\ holder' = IF holder = r THEN 0 ELSE holder
    /\ UNCHANGED <<entry, temps, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>

Crash(r) ==
    /\ pc[r] \notin {"idle", "refused"}
    /\ pc' = [pc EXCEPT ![r] = "idle"]
    /\ holder' = IF holder = r THEN 0 ELSE holder
    \* On-disk entry, temps[r], and probe[r] remain as last written.
    /\ UNCHANGED <<entry, temps, probe, strangerNew, completedBefore, mutatedWhileHeld, clobberedTemp, readBad>>

Next ==
    \E r \in Runs :
        \/ AcquireLock(r)
        \/ ProbeCreate(r)
        \/ ProbeRemove(r)
        \/ ReadEntry(r)
        \/ StartWrite(r)
        \/ WriteMagic(r)
        \/ WriteBody(r)
        \/ Rename(r)
        \/ Finish(r)
        \/ Crash(r)

Spec == Init /\ [][Next]_vars

ExclusiveWork ==
    LockWorks => Cardinality({r \in Runs : pc[r] \in {"ready", "writing_empty", "writing_magic", "writing_full", "done"}}) <= 1

NoMutationWhileHeld == ~mutatedWhileHeld
NeverCorruptEntry   == entry /= "corrupt" /\ ~readBad
StrangerUntouched   == strangerNew /\ (InitStranger => entry = "stranger")
CompletedNeverLost  == completedBefore => entry = "valid"
NoInFlightClobber   == ~clobberedTemp

CleanOnResume ==
    \A r \in Runs :
        (LockWorks /\ holder = r /\ pc[r] = "ready") =>
            (\A o \in Runs \ {r} : ~HasMagic(temps[o]) /\ probe[o] = "none")

====
