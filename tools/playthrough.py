#!/usr/bin/env python3
"""Plays the errands of a disc in PCSX2 (runtime/play/bot.h) and compares what the story came to with the same on the PC.

  playthrough.py <image.iso> [end.state or the PC's digest, or -] [seconds, 300] [pictures: a snapshot at every change] [behind: seen from behind the player]
    [ahead: every picture is made while the last one is drawn, and it is watched that nothing changes that it is drawn from]
                 [--turbo: as fast as PCSX2 can]

`playcheck <folder> end.state` writes the file: with it the differences are named. The digest is the last number that it prints. Checks also the
picture rate by the console's own clock, room by room, what is said, and outdoors that nobody falls, that no piece of the land comes late or fails, and that no step is
taken back. PCSX2's speed says nothing about a console's.
"""
import re, struct, sys, time

FLAGS = [a for a in sys.argv[1:] if a.startswith("--")]
sys.argv = [a for a in sys.argv if not a.startswith("--")]
import smoke


def pages():
    """What the engine calls its menus' pages, in its order."""
    text = re.sub("//.*", "", (smoke.ROOT / "runtime/play/menu.h").read_text(encoding="utf8"))
    return ["walking"] + re.search(r"enum class Page[^{]*{\s*NONE,(.*?),\s*PAGES", text, re.S).group(1).lower().replace(",", " ").split()


PAGES = pages()
# Of the new land (runtime/ee/shapeland.h), which not every disc has.
SHAPES = ("on reads sectors units failed shown waits store_kib used_kib thrown things batches textures vram_kib build_us upload_us unpack_us rank_us enter_us made end_us wait_us hold hide "
          "held_x held_y why0 why1 why2 why3 fades going clock_most at_once turn_us off off_most").split()
LAND = "outdoors now other state exchanges reads failed left kept read_us most_read_us unpack_us check_us build_us exchange_us fallen beyond most_beyond ready ready_us most_ready_us".split()


def differences(state):
    """What the story came to here and there: quests, goals, and what is placed. Yields a line for each that differs."""
    at = 4
    for part, address in enumerate(smoke.ctlmod.peek(smoke.base + 4 * smoke.NAMES.index("quests_at"), 3)):
        count, each = struct.unpack_from("<2I", state, at); at += 8
        of = struct.unpack_from(f"<{count}I", state, at); at += 4 * count
        there = state[at:at + count * each]; at += count * each
        first, words = address & ~3, (count * each + 7) // 4
        here = b"".join(struct.pack(f"<{n}I", *smoke.ctlmod.peek(first + 4 * i, n)) for i in range(0, words, 1000) for n in [min(1000, words - i)])[address & 3:]
        for i in range(count):
            a, b = (x[i * each:(i + 1) * each] for x in (here, there))
            if part == 0: a, b = ((x[0], struct.unpack_from("<H", x, 2)[0]) for x in (a, b)); what = "flags and stage of quest"
            elif part == 1: a, b = a[0], b[0]; what = "a goal of quest"
            else: a, b = ((hex(f & 0x3f), p) for f, p in (struct.unpack_from("<2H", x) for x in (a, b))); what = "flags and place (of people it does not count) of"
            if a != b: yield f"{what} {of[i]:08x}: here {a}, on the PC {b}"


def main(image, digest="-", seconds="300", *more):
    pictures, behind, ahead = "pictures" in more, "behind" in more, "ahead" in more
    state = open(digest, "rb").read() if digest.endswith(".state") else None
    if state: digest = f"{struct.unpack_from('<I', state)[0]:08x}"
    failed, last, timeline = [], None, time.time
    land_at, flow = smoke.symbol_address(image, "pieces"), smoke.symbol_address(image, "flow")
    shapes_at = smoke.symbol_address(image, "shapeland")
    music = {} # (room, piece, or -1) to seconds
    rooms = {} # of each: fields, pictures, late ones, the most fields for one, the least memory free
    smoke.ctl("start", smoke.as_dvd(image), *FLAGS)
    try:
        smoke.wait_start()
        time.sleep(1.5)
        if pictures: print(smoke.ctl("snap").strip())
        smoke.write(bot=2 if behind else 1, ahead_always=int(ahead), watch=int(ahead))
        t = timeline(); first = smoke.read("fields"); worst = {}; before = None; loads = [smoke.read("load_us")]
        while timeline() - t < float(seconds):
            time.sleep(0.15)
            r = {n: smoke.value(n, w) for n, w in zip(smoke.NAMES, smoke.ctlmod.peek(smoke.base, len(smoke.NAMES)))}
            for n in ("move_us", "build_us", "show_us", "draw_us", "worst_us", "triangles", "batches", "actors", "quads", "ways", "longest"): worst[n] = max(worst.get(n, 0), r[n])
            if r["load_us"] != loads[-1]: loads.append(r["load_us"])
            k = rooms.setdefault(r["room"], dict(fields=0, pictures=0, late=0, longest=0, free=1 << 30, triangles=0, work=0))
            if before and before[0] == r["room"] and r["late"] >= before[2]: # `late` begins again with each room
                k["fields"] += r["fields"] - before[3]
                k["pictures"] += r["frames"] - before[1]
                k["late"] += r["late"] - before[2]
            k["longest"], k["free"] = max(k["longest"], r["longest"]), min(k["free"], r["free_kib"])
            k["triangles"], k["work"] = max(k["triangles"], r["triangles"]), max(k["work"], r["worst_us"])
            k["words"], k["cut"] = max(k.get("words", 0), r["chain_words"]), max(k.get("cut", 0), r["cut_words"])
            before = r["room"], r["frames"], r["late"], r["fields"]
            tune, loud = smoke.ctlmod.peek(flow + 27 * 4, 2)
            tune = r["room"], tune if loud else -1
            music[tune] = music.get(tune, 0) + 0.15
            now = r["errand"], r["shows"], r["place_id"]
            if now != last:
                last = now
                print(f"{timeline() - t:6.1f} s: errand {now[0]}, {PAGES[now[1]]}, place {now[2]:08x}, at {r['x']:.0f} {r['y']:.0f} {r['z']:.0f}, "
                      f"{r['here']} people, {r['missing']} missing, {r['free_kib']} KiB free, late {r['late']}", flush=True)
                if pictures: print("        " + smoke.ctl("snap").strip(), flush=True)
            if r["stopped"] or r["errand"] == r["errands"]: break
        time.sleep(1)
        loading = [us / 1e6 for us in loads[1:]]
        end = {n: smoke.read(n) for n in ("errand", "errands", "digest", "lost", "faults", "late", "clip_lost", "pal")}
        # By the console's own clock: the PC may be busy with something else, and then PCSX2 is slower than a console.
        hz = 50.0 if end["pal"] else 59.94
        pace = (smoke.read("fields") - first) / hz / (timeline() - t)
        print(f"{end['errand']} of {end['errands']} errands, digest {end['digest']:08x}, PCSX2 ran at {pace:.0%} of a console's pace; {len(loading)} loads of {', '.join(f'{s:.1f}' for s in loading)} s, at most {worst}; {end}")
        early, torn, all_of = (smoke.read(n) for n in ("ahead_count", "torn", "frames"))
        print(f"  {early} of {all_of} pictures were made while the last one was drawn" + (f", {torn} changed before they were drawn" if ahead else ""))
        if torn or ahead and early < all_of * 0.9: failed.append("pictures were not made as they should be")
        print(f"  to show and hide what can be taken: {smoke.read('loose_us')} us at most")
        for n, k in rooms.items():
            rate = hz * k["pictures"] / max(k["fields"], 1)
            print(f"  room {n}: {k['pictures']} pictures, {rate:.2f} a second, {k['late']} late, the longest took {k['longest']} fields, {k['free']} KiB free, "
                  f"at most {k['triangles']} triangles, {k['work']} us of work, {k['words'] // 256} KiB of chain, {k['cut'] // 256} of them cut triangles")
            # One picture may lie between the two counts.
            if hz * (k["pictures"] + 1) / max(k["fields"], 1) < 0.4975 * hz: failed.append(f"room {n} was too slow")
        p = dict(zip(LAND, smoke.ctlmod.peek(land_at, len(LAND))))
        p["most_beyond"], = struct.unpack("<f", struct.pack("<I", p["most_beyond"])); p.pop("beyond")
        print(f"  a piece could be drawn {p['ready_us'] / max(p['ready'], 1) / 1e6:.2f} s after it was asked for, at most {p['most_ready_us'] / 1e6:.2f}")
        lines, _, *heard = smoke.ctlmod.peek(flow + 4, 11)
        print(f"  land {p}\n  {lines} lines spoken, {heard[6]} held, {heard[7]} lost, {heard[8]} failed")
        starved, bad, count, longest = smoke.ctlmod.peek(flow + 29 * 4, 4)
        print(f"  music by room, piece: {', '.join(f'{r} {t}: {s:.0f} s' for (r, t), s in sorted(music.items()) if t >= 0)}; {count} pieces read, the longest took {longest / 1e6:.2f} s, {starved} times it was too late, {bad} failed")
        if p["failed"] or p["kept"] or p["fallen"]: failed.append("a piece of the land was missing")
        print(f"  {smoke.read('heavy')} pictures took more than 30 ms of work")
        if shapes_at:
            s = dict(zip(SHAPES, smoke.ctlmod.peek(shapes_at, len(SHAPES))))
            print("  new land " + ", ".join(f"{k} {v}" for k, v in s.items() if v))
            if s["failed"]: failed.append("something of the new land was missing")
            if s["off_most"] > 1: failed.append(f"somebody stood up to {s['off_most']} places outside of the new land")
        if any(heard[6:9]): failed.append("speech did not come through")
        if bad: failed.append("music could not be read")
        if not end["errands"]: failed.append("the disc has no errands, so nothing was played")
        if end["errand"] != end["errands"]: failed.append("an errand could not be done")
        if digest != "-" and int(digest, 16) != end["digest"]:
            failed.append(f"the PC came to {digest}")
            for line in list(differences(state))[:40] if state else []: print("  " + line)
        if end["lost"] or end["faults"] or end["clip_lost"]: failed.append("full lists or faults")
        if worst["longest"] > 6: failed.append(f"one step of the play took {worst['longest']} fields")
        print(smoke.ctl("snap").strip())
    finally: smoke.ctl("stop")
    print("FAILED: " + "; ".join(failed) if failed else "ok")
    sys.exit(bool(failed))


if __name__ == "__main__":
    main(*sys.argv[1:])
