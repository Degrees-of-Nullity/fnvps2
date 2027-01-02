"""Checks the frame protocol of runtime/ with TLC and prints a table. docs/proofs.md explains it.

    python proofs/tla/run.py              everything that docs/proofs.md claims, except the deeper runs
    python proofs/tla/run.py --deep       longer queues and more pieces
    python proofs/tla/run.py --show W-1   the steps of one counterexample
    python proofs/tla/run.py --only W     only the rows whose name begins so

At most two threads look for states: a run that should hold gets both, counterexamples run two at a time with one
each, so that the first one found is a shortest one. Logs and the changed .cfg files go to build/tla.
"""
import argparse
import concurrent.futures
import hashlib
import pathlib
import re
import shutil
import subprocess
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "build" / "tla"
# "v1.8.0" was a moving target until it came out on 31 December 2026. Should its file be replaced again, the sum below says so.
TLC_VERSION = "1.8.0"
TLC_SHA256 = "31fe0a81bb10c68f42b1a3fbfb9b3134122e866bfe6191869291b4d41a55191c"
TLC_URL = f"https://github.com/tlaplus/tlaplus/releases/download/v{TLC_VERSION}/tla2tools.jar"
JAR = ROOT / "build" / "tools" / f"tla-{TLC_VERSION}" / "tla2tools.jar"

MODULES = {"store": "Store.tla", "locked": "LockedIn.tla", "aim": "Aim.tla", "LockOn": "LockOn.tla", "lockon_live": "LockOn.tla", "film": "Film.tla", "bodies": "Bodies.tla", "drop": "Drop.tla", "mapload": "MapLoad.tla", "dayfade": "DayFade.tla", "quick": "Quick.tla", "rest": "Rest.tla", "weapon_parts": "WeaponParts.tla", "challenges": "Challenges.tla"}  # by configuration; the others are of Frame.tla
LATER = {"INVARIANTS": "TypeOK LaterNoOverlap Coherent StartedOnce RightInput RightOutput InOrder RightRegisters FlipInBlank LaterWhole Window"}


# That something goes on for ever is not checked with VIEW; so without the names that only invariants look at.
LIVE = {"SPECIFICATION": "Spec", "PROPERTIES": "GoesOn", "Values": "FALSE", "INVARIANTS": "TypeOK", "GsSize": "1", "VIEW": None}


def left_out(name):
    return {"Change": f'{{"{name}"}}', "VIEW": None}


def store_without(rule, extra=None):
    base = dict(extra or {})
    if rule not in ("old wishes are forgotten", "ahead gives way to current", "an unfinished table lets go", "aim lets go on turn or stop"):
        base.update({"SPECIFICATION": "Safe", "PROPERTIES": None})
    return {**base, "Change": f'{{"{rule}"}}'}


PACE = {"Blocks": "{1, 2}", "Count": "5", "Span": "1", "Pictures": "1", "Pace": "TRUE", "SPECIFICATION": "SpecPace", "PROPERTIES": "S4"}


SAVES = {"Saves": "TRUE", "Hits": "1"}
WAITS = {"SPECIFICATION": "Spec", "SYMMETRY": None, "Hits": "0", "PROPERTIES": "N7"}
STARES = {**WAITS, "SPECIFICATION": "Stares", "PROPERTIES": "N8"}


def aim_without(rule):
    ends = {"INVARIANTS": "TypeOK", "PROPERTIES": "Ends"} if rule in ("drawing has an end", "a shot waits for so long only", "a shut line is waited for so long only", "what flies is waited for so long only", "a hit is shown for so long only") else {"SPECIFICATION": "Safe", "PROPERTIES": None}
    return {"Change": f'{{"{rule}"}}', **ends}


def drop_without(rule):
    return {"Change": f'{{"{rule}"}}'}


def rest_without(*rules):
    return {"Change": "{" + ", ".join(f'"{r}"' for r in rules) + "}"}


# name, configuration, what is different, what TLC should say (None: everything holds), in words
RUNS = [
    ("A-1", "wait", {}, None, "the renderer as it is"),
    ("A-2", "wait", {"FirstBack": "0"}, "NoOverlap", "as it was before this model: the first picture is drawn into the one on the screen"),
    ("A-3", "wait", {"FirstBack": "0", **LATER}, None, "as it was, from the second picture on"),
    ("A-4", "wait", LIVE, None, "A-1 goes on for ever"),
    ("B-1", "pieces", {"GsSize": "1"}, None, "the chain in pieces"),
    ("B-2", "pieces", {**LIVE, "Pieces": "2", "Loads": "FALSE"}, None, "B-1 goes on for ever"),
    ("C-1", "beside", {}, None, "frame n+1 is built while n is drawn"),
    ("C-2", "beside", LIVE, None, "C-1 goes on for ever"),

    ("W-1", "wait", left_out("no cache flush"), "Coherent", "FlushCache forgotten"),
    ("W-2", "wait", left_out("no finish wait"), "NoOverlap", "only dma_channel_wait, no draw_wait_finish"),
    ("W-3", "wait", left_out("old signal kept"), "FlipInBlank", "PollSema forgotten"),
    ("W-4", "wait", left_out("same picture again"), "NoOverlap", "back ^= 1 forgotten"),
    ("W-5", "wait", left_out("no flush"), "InOrder", "no FLUSH before GS registers"),
    ("W-6", "wait", left_out("no flushe"), "NoOverlap", "no FLUSHE before constants"),
    ("W-7", "wait", left_out("offset of an input only"), "NoOverlap", "OFFSET counts the input, not the output"),
    ("W-8", "wait", left_out("unpack without tops"), "NoOverlap", "UNPACK without the TOPS bit"),
    ("W-9", "wait", left_out("kick before the last store"), "NoOverlap", "XGKICK moved up in world.vsm"),
    ("W-10", "wait", {**LIVE, **left_out("finish waited for twice")}, "GoesOn", "draw_wait_finish called twice"),
    ("W-11", "wait", left_out("no dma wait"), "NoOverlap", "only draw_wait_finish, no dma_channel_wait"),

    ("P-1", "pieces", left_out("no cache flush"), "Coherent", "no cache flush before a piece is started"),
    ("P-2", "pieces", left_out("start without looking"), "StartedOnce", "started although the channel runs"),
    ("P-3", "pieces", left_out("pieces without an end"), "NoOverlap", "a piece without its own end tag"),
    ("P-4", "pieces", {**LIVE, "Pieces": "2", "Loads": "FALSE", **left_out("rest not sent")}, "GoesOn", "pieces that waited are not sent after the build"),
    ("P-5", "pieces", left_out("finish in every piece"), "RightRegisters", "FINISH in every piece"),
    ("P-6", "pieces", left_out("no finish wait"), "NoOverlap", "no wait for FINISH before the flip"),
    ("P-7", "pieces", left_out("no dma wait"), "NoOverlap", "no wait for the DMA after the last piece"),
    ("P-8", "pieces", left_out("old signal kept"), "FlipInBlank", "an old field signal is not cleared"),

    ("S-1", "beside", left_out("no cache flush"), "Coherent", "no cache flush before the start"),
    ("S-2", "beside", left_out("no dma wait"), "NoOverlap", "no wait for the DMA before the next start"),
    ("S-3", "beside", left_out("no finish wait"), "NoOverlap", "no wait for FINISH before the flip"),
    ("S-4", "beside", {**LIVE, **left_out("no drawing flag")}, "GoesOn", "waits for FINISH although nothing is being drawn"),
    ("S-5", "beside", left_out("load without waiting"), "NoOverlap", "a room is loaded while the last frame is drawn"),
    ("S-6", "beside", left_out("last picture not shown"), "NoOverlap", "the last picture before a load is not shown"),
    ("S-7", "beside", left_out("old signal kept"), "FlipInBlank", "an old field signal is not cleared"),

    ("M-1", "store", {}, None, "the store of docs/map.md: three blocks, two pictures, three places and shapes"),
    ("M-2", "store", store_without("a block waits for its pictures"), "S1", "thrown away and free at once"),
    ("M-3", "store", store_without("only what is whole is drawn"), "S2", "drawn while it is unpacked"),
    ("M-4", "store", store_without("the list waits for its shapes"), "S3", "the new list is drawn as soon as one is there"),
    ("M-5", "store", store_without("the last level stays"), "S3", "the last level of a shape on the list is thrown away"),
    ("M-6", "store", store_without("a failed read gives its block back"), "S5", "a read that failed keeps its block"),
    ("M-7", "store", {**store_without("old wishes are forgotten"), "INVARIANTS": "TypeOK", "PROPERTIES": "S4"}, "S4", "fine levels that nobody wants any more are never thrown away"),
    ("M-8", "store", {"Blocks": "{1, 2}", "INVARIANTS": "TypeOK", "PROPERTIES": "S4"}, "S4", "no block to spare beside what is drawn"),
    ("M-9", "store", PACE, None, "five places, two blocks, one picture, directional two-step Ahead, finishing hold, and aim-ahead hold"),
    ("M-10", "store", store_without("ahead waits for current", PACE), "AheadAfterCurrent", "Ahead read starts while the current place still has wishes"),
    ("M-11", "store", {**store_without("ahead gives way to current", PACE), "INVARIANTS": "TypeOK", "PROPERTIES": "S4"}, "S4", "Ahead fine levels stay pinned and starve the current place"),
    ("M-12", "store", store_without("ahead never evicts list", PACE), "S3", "Ahead evicts a shape of the drawn list"),
    ("M-13", "store", {**store_without("an unfinished table lets go", PACE), "INVARIANTS": "TypeOK", "PROPERTIES": "S4"}, "S4", "an unfinishable table leaves finishing stuck when walking on"),
    ("M-14", "store", {**store_without("aim lets go on turn or stop", PACE), "INVARIANTS": "TypeOK", "PROPERTIES": "S4"}, "S4", "aim holds a neighbour forever after turning round or stopping"),

    ("L-1", "locked", {"Doors": "{d1, d2, d3}", "Scripts": "{}"}, None, "nobody is locked in for good: our doors, no scripts"),
    ("L-2", "locked", {}, None, "the same with scripts that only open"),
    ("L-3", "locked", {"MayLock": "TRUE", "Fair": "TRUE", "Scripts": "{s1, s2}"}, None, "scripts lock only what no pin opens, and the key lies there"),
    ("L-4", "locked", {"BothWays": "FALSE", "Scripts": "{}"}, "NeverLockedIn", "what the file's format alone allows: a door without a way back"),
    ("L-5", "locked", {"MayLock": "TRUE"}, "NeverLockedIn", "a script locks a door and leaves no key"),
    ("L-6", "locked", {"MayLock": "TRUE", "MayHard": "FALSE"}, "NeverLockedIn", "the same with locks that pins open: the last pin breaks"),

    ("MP-1", "mapload", {}, None, "on-demand map tab load, vector fallback, and DMA-safe close"),
    ("MP-2", "mapload", {"Change": '{"free while drawn"}', "SPECIFICATION": "Safe", "PROPERTIES": None}, "NoFreeWhileDrawn", "frees VRAM before in-flight DMA finishes"),
    ("MP-3", "mapload", {"Change": '{"no fallback"}', "INVARIANTS": "TypeOK"}, "Ends", "corrupt or missing WMAP stalls in LOADING"),
    ("MP-4", "mapload", {"Change": '{"leak on close"}', "SPECIFICATION": "Safe", "PROPERTIES": None}, "ClosedIsFree", "closing map leaves transient RAM held"),
    ("MP-5", "mapload", {"Change": '{"overlap disc"}', "SPECIFICATION": "Safe", "PROPERTIES": None}, "NoDiscOverlap", "starts WMAP read while another disc read is active"),
    ("MP-6", "mapload", {"Change": '{"never drains"}', "INVARIANTS": "TypeOK"}, "Ends", "closing map never finishes draining"),

    ("V-1", "aim", {}, None, "aimed fire: two enemies, two weapons, a queue of two bursts"),
    ("V-2", "aim", aim_without("looks again before it opens"), "Somebody", "it opens with whom L2 was pressed for"),
    ("V-3", "aim", aim_without("drawing has an end"), "Ends", "waits for a weapon that does not come into the hand"),
    ("V-4", "aim", aim_without("a shot waits for so long only"), "Ends", "waits for a shot that cannot leave"),
    ("V-5", "aim", aim_without("who is gone is left out"), "ForSomething", "shoots at somebody who is dead or hidden"),
    ("V-6", "aim", aim_without("points are asked again"), "Enough", "pays with points that ran out while the queue plays"),
    ("V-7", "aim", aim_without("rounds are counted by what one takes"), "Enough", "a weapon that takes two rounds for a shot is empty too soon"),
    ("V-8", "aim", aim_without("nothing queued, nothing plays"), "ForSomething", "half speed and less damage for nothing"),
    ("V-9", "aim", aim_without("another weapon ends it"), "Own", "another weapon while it draws or plays"),
    ("V-10", "aim", aim_without("a box ends it"), "Alone", "a box opens over it"),
    ("V-11", "aim", aim_without("all is given back"), "GivenBack", "the player dies at half speed"),
    ("V-13", "aim", aim_without("a shut line is waited for so long only"), "Ends", "waits for a line that does not open again"),
    ("V-14", "aim", aim_without("what does not leave is told"), "ForSomething", "\"go\" is pressed and nothing happens, without a word"),
    ("V-15", "aim", aim_without("what flies is waited for so long only"), "Ends", "waits for a mine that nobody sets off"),
    ("V-16", "aim", aim_without("a hit is shown for so long only"), "Ends", "shows a hit for ever"),
    ("V-17", "aim", aim_without("nothing leaves while a hit is shown"), "ForSomething", "the next shot leaves while the last one is still shown"),
    ("L-7", "LockOn", {}, None, "hold-L1 target lock (law 24.6): two slots, three forms"),
    ("L-8", "lockon_live", {}, None, "unseen target eventually loses the lock (no symmetry, #62.4)"),
    ("L-9", "LockOn", {"Change": '{"slot only"}'}, "ValidTarget", "body slot recycled without checking form ID"),
    ("L-10", "LockOn", {"Change": '{"auto relock"}'}, "LockStaysOrAsked", "auto-locks another enemy when target drops"),
    ("L-11", "LockOn", {"Change": '{"no vats drop"}'}, "OffWhenBlocked", "lock kept on entering VATS"),
    ("L-12", "LockOn", {"Change": '{"no page drop"}'}, "OffWhenBlocked", "lock kept on opening a page"),
    ("L-13", "LockOn", {"Change": '{"no load drop"}'}, "ValidTarget", "lock kept across a load"),
    ("L-14", "LockOn", {"Change": '{"lock friend"}'}, "ValidTarget", "lock accepts a friend or peaceful NPC"),
    ("L-15", "LockOn", {"Change": '{"keep after release"}'}, "HeldOnly", "lock kept after L1 is released"),
    ("L-16", "LockOn", {"Change": '{"keep after sight lost"}'}, "SightCurrent", "lock kept after target is unseen for 1 s"),
    ("L-17", "LockOn", {"Change": '{"rearm in place"}'}, "HardDropRespected", "flick reacquires after VATS/page without new L1 press"),
    ("L-18", "LockOn", {"Change": '{"flick grabs free aim"}'}, "FreeAimStaysFree", "flick grabs an enemy while free aiming (#62.1)"),
    ("L-19", "LockOn", {"Change": '{"reload drops"}'}, "ReloadKeepsLock", "reloading drops an active lock (#62.2)"),
    ("L-20", "LockOn", {"Change": '{"vats loses target"}'}, "VatsTakesLocked", "VATS opens without the locked target (#62.3)"),
    ("L-21", "lockon_live", {"Change": '{"keep after sight lost"}', "INVARIANTS": "TypeOK"}, "UnseenLetsGo", "unseen target keeps lock forever (#62.4)"),

    ("N-1", "bodies", {}, None, "who has a body: three of them, two bodies, two places"),
    ("N-2", "bodies", SAVES, None, "the same with saving and loading"),
    ("N-3", "bodies", WAITS, None, "whoever stays near gets one at last"),
    ("N-4", "bodies", {"Change": '{"nobody gets a second one"}'}, "N1", "a free body is given to somebody who has one"),
    ("N-5", "bodies", {"Change": '{"the dead come as the dead"}'}, "N2", "who comes near again is as the file has them"),
    ("N-6", "bodies", {"Change": '{"the story hears of every wound"}', "PROPERTIES": "N4"}, "N4", "a wound is kept with the body alone"),
    ("N-7", "bodies", {"Change": '{"who is seen stays"}'}, "N3", "only how near somebody is counts"),
    ("N-8", "bodies", {"Change": '{"who fights comes first"}'}, "N5", "the same, for the fight"),
    ("N-9", "bodies", {"Change": '{"a body given back is free"}'}, "N6", "who has gone away keeps theirs"),
    ("N-10", "bodies", {**WAITS, "Change": '{"a body is lent"}'}, "N7", "who has a body keeps it, however far away"),
    ("N-11", "bodies", {**SAVES, "Change": '{"a load empties the bodies"}', "PROPERTIES": "N4"}, "N4", "after a load they look as before it"),
    ("N-12", "bodies", {**SAVES, "Change": '{"a moment has its people"}'}, "N3", "after a load the nearest, not those who were there"),
    ("N-13", "bodies", STARES, None, "who fights gets one at last, although nobody looks away"),
    ("N-14", "bodies", {**STARES, "Change": '{"who is far gives way"}'}, "N8", "as 039119a had it: whoever is seen keeps theirs, however far away"),
    ("N-15", "bodies", {"Change": '{"who comes in front gets one"}'}, "N9", "who comes near is seen without a body, and then appears"),

    ("FM-1", "film", {}, None, "opening film ring buffer drain, two-press skip, and LeaveEarly (2 slots)"),
    ("FM-2", "film", {"Slots": "3"}, None, "opening film ring buffer with 3 slots"),
    ("FM-3", "film", {"Change": '{"leaves without draining"}', "CHECK_DEADLOCK": "FALSE"}, "NoStandstill", "LeaveEarly stays in playing without draining (V-FILM #1)"),
    ("FM-4", "film", {"Change": '{"free while reading"}'}, "NoWriteToFreed", "region returned while DMA read is in flight"),
    ("FM-5", "film", {"Change": '{"free while queued"}'}, "NoWriteToFreed", "region returned while read is queued"),
    ("FM-6", "film", {"Change": '{"skip on first press"}'}, "TwoPressSkip", "skip ends film on first button press (law 24.13)"),
    ("FM-7", "film", {"Change": '{"fail keeps playing"}'}, "NoStandstill", "fatal disc read error stays in playing"),
    ("FM-8", "film", {"Change": '{"decode never ends"}', "CHECK_DEADLOCK": "FALSE"}, "NoStandstill", "decoder holds slot forever"),
    ("FM-9", "film", {"Change": '{"draining ignores queued"}', "CHECK_DEADLOCK": "FALSE"}, "NoStandstill and QueueAlwaysDrained", "draining ignores queued reads"),

    ("T-1", "drop", {}, None, "what the player has put down: two places, three things, a clock of two"),
    ("T-2", "drop", drop_without("what is put down leaves the bag"), "Total", "a thing is in the bag and on the ground"),
    ("T-3", "drop", drop_without("what is taken leaves its place"), "Total", "it can be taken up again and again"),
    ("T-4", "drop", drop_without("only who is away counts"), "InTime", "it vanishes before one's eyes"),
    ("T-5", "drop", drop_without("coming back starts it anew"), "InTime", "many short ways make one long one"),
    ("T-6", "drop", drop_without("what is elsewhere goes first"), "ForWant", "what lies here goes though something lies elsewhere"),
    ("T-7", "drop", drop_without("the places are in the save"), "Total", "put down after saving, and died: it is there twice"),

    ("DF-1", "dayfade", {}, None, "rest/wait fade: never dark when off, swaps before clearing, always ends (law 34.3)"),
    ("DF-2", "dayfade", {"Change": '{"off keeps dark"}'}, "NeverDarkWhenOff", "turning off or loading leaves screen dark"),
    ("DF-3", "dayfade", {"Change": '{"tick stalls"}', "CHECK_DEADLOCK": "FALSE"}, "FadeEnds", "fade timer stalls before returning to idle"),
    ("DF-4", "dayfade", {"Change": '{"miss swap"}'}, "SwapBeforeClear", "brightens before switching shown hour at peak"),
    ("Q-1", "quick", {}, None, "what left and right bring (law 24.16): four weapons, three places"),
    ("Q-2", "quick", {"Bug": '"twice"', "K": "3", "N": "2"}, "Once", "the place that a weapon had before is not emptied"),
    ("Q-3", "quick", {"Bug": '"empties"', "K": "3", "N": "2"}, "Mine", "what is sold loses its place"),
    ("Q-4", "quick", {"Bug": '"gone"', "K": "3", "N": "2"}, "Only", "what is no longer there is brought"),
    ("Q-5", "quick", {"Bug": '"forgets"', "K": "3", "N": "2"}, "Back", "from another weapon one does not come back to where one was"),
    ("R-1", "rest", {}, None, "sleeping and waiting: days of three hours, rests of up to four"),
    ("R-2", "rest", rest_without("the world stands still"), "Still", "the world goes on behind the page"),
    ("R-3", "rest", rest_without("hours one by one"), "EveryHour", "all hours at once: plans between them are left out"),
    ("R-4", "rest", {**rest_without("hours one by one", "every midnight counts"), "INVARIANTS": "TypeOK Midnight"}, "Midnight", "and two midnights are one"),
    ("R-5", "rest", rest_without("effects go on"), "Effect", "what was taken lasts through the night"),
    ("R-6", "rest", rest_without("timers stand still"), "Timer", "seconds of play pass that nobody has played"),
    ("R-7", "rest", rest_without("plans after the clock"), "Plan", "the plan of the hour before"),
    ("R-8", "rest", rest_without("it counts hours"), "AsLong", "it waits for a time of day, and a script sets the clock back"),
    ("R-9", "rest", rest_without("asked at every hour"), "NoEnemy", "asleep though an enemy has come"),
    ("R-10", "rest", rest_without("an hour is whole"), "Effect", "stopped or saved in the middle of an hour"),

    ("H-1", "wait", {"Timely": "FALSE"}, "FlipInBlank", "without: from the interrupt to the flip takes less than the blank"),
    ("H-2", "wait", {"Drained": "FALSE"}, "NoOverlap", "as it was, without: the GIF's FIFO is empty before the first frame of a room"),
    ("H-3", "wait", {"Drained": "FALSE", "Change": '{"flusha at begin"}'}, None, "the same with FLUSHA in begin(), as it is"),
    ("H-4", "wait", {"Latched": "TRUE"}, "NoOverlap", "if a new picture appeared at the next field, not at once"),
    ("H-5", "pieces", {"Latched": "TRUE", "VIEW": None}, "NoOverlap", "the same"),
    ("H-6", "beside", {"Latched": "TRUE", "VIEW": None}, "NoOverlap", "the same"),

    ("WP-1", "weapon_parts", {}, None, "weapon parts conservation with mending (law 62.7): two weapons, two part kinds, bag cap 3"),
    ("WP-2", "weapon_parts", {"Change": '{"attach consumes part"}'}, "Conservation", "attaching a part leaves it in the bag"),
    ("WP-3", "weapon_parts", {"Change": '{"take checks bag room"}'}, "BagFits", "taking a weapon or part into a full bag exceeds capacity"),
    ("WP-4", "weapon_parts", {"Change": '{"drop keeps mods"}'}, "Conservation", "dropping a modded weapon strips its attached parts"),
    ("WP-5", "weapon_parts", {"Change": '{"sell keeps mods"}'}, "Conservation", "selling a modded weapon strips its attached parts"),
    ("WP-6", "weapon_parts", {"Change": '{"save keeps weapon mods"}'}, "Conservation", "saving drops weapon mod masks and loading loses parts"),
    ("WP-7", "weapon_parts", {"Change": '{"attach checks slot free"}'}, "Conservation", "attaching into an occupied slot consumes a second part"),
    ("WP-8", "weapon_parts", {"Change": '{"equip swaps hand"}'}, "OneInHand", "equipping a second weapon leaves the first in hand"),
    ("WP-9", "weapon_parts", {"Change": '{"mend keeps target mods"}'}, "Conservation", "mending overwrites the target's parts with the donor's"),
    ("WP-10", "weapon_parts", {"Change": '{"mend drops donor from hand"}'}, "HandInBag", "mending leaves the consumed donor weapon in hand"),

    ("CH-1", "challenges", {}, None, "deferred challenge rewards (law 63.7): non-recurring and recurring across death, save, load"),
    ("CH-2", "challenges", {"Change": '{"save keeps pending"}'}, "ExactReward", "saving drops unrun pending rewards and loading loses them"),
    ("CH-3", "challenges", {"Change": '{"reward clears pending"}'}, "ExactReward", "running a reward leaves it queued and gives it twice"),
    ("CH-4", "challenges", {"Change": '{"non-recurring stops"}'}, "NonRecurringOnce", "non-recurring challenge completes more than once"),
    ("CH-5", "challenges", {"Change": '{"load restores given"}'}, "ExactReward", "loading keeps rewards given after the save"),
    ("CH-6", "challenges", {"Change": '{"dead runs no reward"}'}, "AliveForReward", "reward script executes while the player is dead"),
    ("CH-7", "challenges", {"Change": '{"finish queues reward"}'}, "ExactReward", "completing a challenge forgets to queue its reward"),
    ("CH-8", "challenges", {"Change": '{"progress keeps completion notice"}'}, "CompletionTold", "progress notice overwrites a pending completion notice"),
    ("CH-9", "challenges", {"Change": '{"stat27 cascade completes chain"}'}, "Stat27Exact", "stat-27 cascade stops after the first completion"),
]

DEEP = [
    ("D-1", "wait", {"VIEW": None}, None, "A-1 without VIEW"),
    ("D-2", "wait", {"SPECIFICATION": "Spec", "PROPERTIES": "OneAfterAnother EachIsShown", "VIEW": None, "Loads": "FALSE", "GsSize": "1"}, None, "each frame built is shown, frame by frame"),
    ("D-3", "wait", {"FifoSize": "2"}, None, "two elements in the VIF's FIFO"),
    ("D-4", "wait", {"FifoSize": "3", "GsSize": "3"}, None, "three elements there, three packets in the GS"),
    ("D-5", "beside", {"FifoSize": "2"}, None, "two elements in the VIF's FIFO"),
    ("D-6", "pieces", {}, None, "two packets in the GS"),
    ("D-7", "pieces", {"Pieces": "4", "GsSize": "1", "Loads": "FALSE"}, None, "four pieces, no loads"),
    ("D-9", "store", {"Blocks": "{1, 2, 3, 4}", "Count": "4"}, None, "four blocks, four places and shapes"),
    ("V-12", "aim", {"Most": "3", "Points": "3", "Rounds": "4"}, None, "V-1 with a queue of three, three points and four rounds"),
    ("D-8", "wait", {"Change": '{"flushe for flush"}'}, None, "FLUSHE in place of FLUSH: not refuted"),
]


def tool():
    if not JAR.exists():
        JAR.parent.mkdir(parents=True, exist_ok=True)
        part = JAR.with_suffix(".part")
        with urllib.request.urlopen(TLC_URL, timeout=60) as r, part.open("wb") as f:
            shutil.copyfileobj(r, f)
        part.replace(JAR)
    if hashlib.sha256(JAR.read_bytes()).hexdigest() != TLC_SHA256:
        sys.exit(f"{JAR} is not the file of release {TLC_VERSION}")


def configure(name, base, changes):
    """The .cfg of a variant with some lines replaced; None takes a line away."""
    lines = (HERE / f"{base}.cfg").read_text().splitlines()
    for key, value in changes.items():
        at = [i for i, line in enumerate(lines) if re.match(rf"( *{key} = |{key} )", line)]
        assert len(at) == 1, key
        old = lines[at[0]]
        lines[at[0]] = "" if value is None else f"    {key} = {value}" if old.startswith(" ") else f"{key} {value}"
    path = OUT / f"{name}.cfg"
    path.write_text("\n".join(lines) + "\n")
    return path


def stop(process):
    """With everything it started: `java` may only be a small program that starts the real one."""
    if sys.platform == "win32":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True, check=False)
    process.kill()
    process.wait()


def check(run, workers, limit):
    name, base, changes, expected, words = run
    config = configure(name, base, changes)
    states = OUT / f"states-{name}"
    states.mkdir(exist_ok=True)
    # TLC unpacks its standard modules into the temporary folder: two at a time must not share it.
    command = ["java", f"-Djava.io.tmpdir={states}", "-XX:+UseSerialGC", "-XX:ActiveProcessorCount=2", "-Xmx3g", "-cp", str(JAR), "tlc2.TLC", "-nowarning", "-noGenerateSpecTE",
               *(("-lncheck", "final") if expected is None else ()),
               "-workers", str(workers), "-metadir", str(states), "-config", str(config), MODULES.get(base, "Frame.tla")]
    begun = time.time()
    log = OUT / f"{name}.log"
    with log.open("w") as f:
        process = subprocess.Popen(command, cwd=HERE, stdout=f, stderr=subprocess.STDOUT)
        try:
            process.wait(limit)
            late = False
        except BaseException as e:
            stop(process)
            if not isinstance(e, subprocess.TimeoutExpired):
                raise
            late = True
    shutil.rmtree(states, ignore_errors=True)
    text = log.read_text(errors="replace")
    found = re.search(r"Invariant (\w+) is violated|Action property (\w+) is violated|Temporal propert(?:y|ies) (.+?) w(?:as|ere) violated", text)
    if late:
        said = "TIME IS UP"
    elif found:
        said = found[1] or found[2] or found[3]
    elif "Model checking completed. No error has been found." in text:
        said = None
    else:
        said = "TLC FAILED"
    count = re.findall(r"([\d,]+) distinct states found", text)
    steps = len(re.findall(r"^State \d+:", text, re.M))
    return run, said, count[-1] if count else "?", steps, time.time() - begun


def show(name):
    log = OUT / f"{name}.log"
    if not log.exists():
        sys.exit(f"{log} does not exist: run without --show first")
    text = log.read_text(errors="replace")
    old = {}
    for block in re.split(r"^State ", text, flags=re.M)[1:]:
        head = re.match(r"(\d+): (?:<(\w+) .*?>|(.*))", block)
        now = dict(re.findall(r"^/\\ (\w+) = (.*?)(?=^/\\ |\n\n|\Z)", block, re.M | re.S))
        changed = {k: " ".join(v.split()) for k, v in now.items() if old.get(k) != v}
        print(f"{head[1]:>3} {head[2] or head[3]}")
        if old:
            for k, v in changed.items():
                print(f"        {k} = {v}")
        old = now
    print("".join(re.findall(r"Error: (?!The behavior|The following)(.*)|^(Back to state \d+)", text, re.M)[-1]))


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--deep", action="store_true")
    options.add_argument("--only", default="")
    options.add_argument("--show")
    options.add_argument("--limit", type=int, default=600, help="seconds for one run")
    o = options.parse_args()
    if o.show:
        return show(o.show)
    tool()
    OUT.mkdir(parents=True, exist_ok=True)
    runs = [r for r in (DEEP if o.deep else RUNS) if r[0].startswith(o.only)]
    begun, bad = time.time(), 0
    print(f"{'':5}{'variant':8}{'states':>10} {'steps':>5} {'s':>4}  {'TLC says':16}{'expected':10}")

    def tell(result):
        (name, base, _, expected, words), said, states, steps, seconds = result
        right = said == expected
        print(f"{name:5}{base:8}{states:>10} {steps or '':>5} {seconds:4.0f}  {said or 'holds':16}{'yes' if right else 'NO: ' + (expected or 'holds'):10} {words}", flush=True)
        return not right

    for run in runs:
        if run[3] is None:
            bad += tell(check(run, 2, o.limit))
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for result in pool.map(lambda r: check(r, 1, o.limit), [r for r in runs if r[3] is not None]):
            bad += tell(result)
    print(f"{len(runs)} runs, {bad} not as expected, {time.time() - begun:.0f} s")
    return bad != 0


if __name__ == "__main__":
    sys.exit(main())
