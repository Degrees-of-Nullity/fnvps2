# Ragdoll Constraint Bounds (Reference Notes)

Numbers measured read-only from `meshes\characters\_male\skeleton.nif` (`191,216 B`, NIF `20.2.0.7`, inside `Fallout - Meshes.bsa`), cross-checked with `third_party/NVForever/docs/spec-notes/ragdoll.md` §2–§3. Numbers and joint names only.

## 1. Joint limits in the human skeleton

The limits of each joint stand in the skeleton of the player's own copy and are not repeated here. How to read them: NVForever's `docs/spec-notes/ragdoll.md`, sections 2 and 3.

## 2. Derived cumulative bounds used by B4 (`#216.2`)

- **Pelvis-to-thigh hip cone (each side):** `45.0°` (`0.785 rad`) from bind pose; sagittal flexion capped at `<= 45.0°` per leg when measured against the pelvis axis (`plane_max = +30.0°`, `cone_max = 45.0°`).
- **Cumulative spine (`NonAccum -> Spine2`):** `3 × 18.0° = 54.0°` cone (`3 × ±10.0° = ±30.0°` plane/twist).
- **Cumulative neck + head (`Spine2 -> Head`):** `6.8° + 21.6° = 28.4°` cone (`[-18.3°, +21.4°]` plane).
- **Chest-thigh angle at rest (`#216.2`):** interior angle between `CHEST-HIPS` and `HIPS-KNEE` stays `>= 81.0°` (`180° - (45° hip cone + 54° spine cone)` = `81°`; strict bound against pelvis alone is `135°`!).
- **One-sided minimum-distance sticks (5 sticks `<= 6` max):**
  - `CHEST -> L_KNEE`, `CHEST -> R_KNEE`: chord at `81.0°` cumulative (`~0.65 × (|CHEST-HIPS| + |HIPS-KNEE|)`), so the torso never folds into the knees.
  - `HEAD -> L_FOOT`, `HEAD -> R_FOOT`: `>= 0.66 × standing |HEAD-FOOT|`, so the head never lands between the feet and `#216 (b)` (`>= 65%` standing height) holds structurally.
  - `HEAD -> HIPS`: `>= 0.80 × standing |HEAD-HIPS|` (cumulative spine+neck+head cone), so the back never compresses like an accordion.

## 3. Source check

- Archive: `bare/Data/Fallout - Meshes.bsa`, record `meshes\characters\_male\skeleton.nif` (block indices `26, 35, 44, 57, 66, 75, 88, 97, 106, 119, 132, 202, 214, 302, 314, 326`).
- Layout reference: `third_party/NVForever/docs/spec-notes/ragdoll.md` §3 (`bhkRagdollConstraint`, `bhkLimitedHingeConstraint`, `bhkMalleableConstraint`).
- Note: `Bip01 L UpperArm` (`block 190`) malleable inner offset differed in the quick scan; symmetric `R UpperArm` (`block 302`) is as `NVForever` has it.
