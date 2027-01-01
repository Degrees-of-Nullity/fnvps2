# proofs

Two ways of asking whether something can go wrong at all, where tests only try some cases.

- [`tla`](tla) has models in TLA+ of the parts in which several things happen at the same time or wait for each other: the drawing of a picture, reading the land while walking, saving, the aim lock. TLC goes through every order of events.
- [`esbmc`](esbmc) takes single functions of the engine, above all those that check a file, and asks ESBMC whether any content of a file could make them read outside their memory.

A model is not the code. What ties each of them to it, and what they do not show, is in [docs/proofs.md](../docs/proofs.md).

    python proofs/tla/run.py
    python proofs/esbmc/run.py

What to install for that is in [docs/development.md](../docs/development.md).
