"""Where a program of others is: what the variable names, or else the first drive that has the folder (Windows)."""
import os, pathlib, string


def found(variable, under):
    if named := os.environ.get(variable): return pathlib.Path(named)
    places = [pathlib.Path(f"{d}:/") / under for d in string.ascii_uppercase] if os.name == "nt" else []
    return next((p for p in places if p.exists()), pathlib.Path("C:/") / under)
