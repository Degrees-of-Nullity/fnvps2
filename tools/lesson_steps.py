"""Steps for the comparison of the second lesson with NVForever, beyond those of its own walkthrough.

  lesson_steps.py <NVForever's intro.actions.json> <out folder>

Writes made.actions.json and alone.actions.json. Each begins with NVForever's own steps up to the end of the hunting lesson. Then the powder
is made instead of given: what the recipe takes is taken, what it gives is given (its runner has no page to make
things on), each plant is used twice, and more is looked at. `alone` is the same after the teacher's dog has died. Then: `fnvtool script run --schema schemas/fnv --actions <steps> <game>/Data FalloutNV.esm`
makes the trace, and `storytool compare <game> <steps> <trace>` plays the same on our engine."""
import json, sys

TEACHER, KEEPER, DOG = "0x00104E85", "placed:GSTrudy", "0x0010588E"
ROOT, FLOWER, POWDER = "0x0013B2B9", "0x0013B2BA", "0x00136A1D"
FIRST = 142  # steps of NVForever until the wells are won


def quest(name, label, *goals):
    return {"op": "get_quest", "quest": name, "fields": ["running", "completed", "stage", *(f"objective.{g}" for g in goals)], "label": label}


def has(label):
    return [{"op": "get_item_count", "of": "player", "item": i, "label": f"{label}: {i}"} for i in (ROOT, FLOWER, POWDER)]


def wait(seconds):
    return [{"op": "advance_seconds", "seconds": seconds}]


def give(item, count):
    return {"op": "add_item", "to": "player", "item": item, "count": count} if count > 0 else {"op": "remove_item", "from": "player", "item": item, "count": -count}


def lesson(dog_lives):
    steps = [] if dog_lives else [{"op": "kill", "actor": DOG, "killer": None}, *wait(1)]
    greeting = "0x0010B3DA" if dog_lives else "0x0010B3D9"
    steps += [{"op": "say_info", "info": "0x0010A1EE", "speaker": TEACHER},
              {"op": "say_first", "speaker": TEACHER, "infos": ["0x0010B3D9", "0x0010B3DA", "0x0010B3DB"], "label": f"the greeting, {greeting} is due"},
              *wait(1), quest("VCG02", "after the greeting", "60.completed"),
              {"op": "say_info", "info": "0x0015D97E", "speaker": TEACHER}, *wait(1),
              quest("VCG02", "the hunt is over"), quest("VCG03", "the lesson begins", "10.displayed", "20.displayed")]
    steps += [{"op": "get_ref", "of": f"0x{r:08X}", "label": f"what stage 10 puts there: {r:08X}"} for r in (0x15D981, 0x15D982, 0x168C25, 0x168C26, 0x168C27, 0x168C28)]
    for plant, label in (("0x0015D982", "one"), ("0x0015D981", "both")):  # twice each: a plant is picked once
        steps += [{"op": "player_activate", "target": plant}, {"op": "player_activate", "target": plant}, *wait(6), *has(label),
                  quest("VCG03", f"after {label}", "10.completed", "20.displayed")]
    steps += [{"op": "say_info", "info": "0x0015D97D", "speaker": TEACHER}, *wait(1), quest("VCG03", "brought to her", "20.completed", "30.displayed", "30.completed"),
              give(ROOT, -1), give(FLOWER, -1), give(POWDER, 1), *wait(6), *has("made"),
              quest("VCG03", "after making it", "30.completed", "40.displayed"),
              {"op": "say_info", "info": "0x0015F8B6", "speaker": TEACHER}, *wait(1), quest("VCG03", "sent to the saloon", "40.displayed", "40.completed"),
              {"op": "get_ref", "of": KEEPER, "label": "she is there"},
              {"op": "say_first", "speaker": KEEPER, "infos": ["0x00104C5B", "0x00104E7D", "0x001093C5"], "label": "her line that ends it"}, *wait(1),
              quest("VCG02", "at the end", "70.displayed", "70.completed"), quest("VCG03", "at the end", "40.completed")]
    return steps


def main(intro, out):
    whole = json.load(open(intro, encoding="utf-8"))
    for name, dog in ("made", True), ("alone", False):
        with open(f"{out}/{name}.actions.json", "w", encoding="utf-8") as f:
            json.dump({**whole, "title": f"the second lesson, {name}", "actions": whole["actions"][:FIRST] + lesson(dog)}, f, indent=1)


if __name__ == "__main__":
    main(*sys.argv[1:])
