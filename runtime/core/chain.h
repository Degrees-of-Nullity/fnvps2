// Turns a scene into the DMA chain that VIF1 reads. Touches no hardware, so the PC tests build the
// same chains, count their words and draw them. What must hold is in docs/invariants.md.
#pragma once
#include "cast.h"
#include "daylight.h"
#include "packet.h"
#include "quads.h"
#include "terrain.h"
#include "view.h"
#include "visible.h"

struct FrameStats {
    uint32_t batches, triangles;
    uint32_t clipped, clip_lost; // triangles cut at the near plane, and left out for want of space
    uint32_t actors;             // that were not left out
    uint32_t quads, quads_lost;  // of the menus: drawn, and left out for want of space or far outside
    uint32_t build_us; // EE: culling and building the DMA chain
    uint32_t draw_us;  // from starting the DMA until the GS finished
    uint32_t words, cut_words; // of the chain: written, and of these for cut triangles
};

// A part of a model in the room; `tint` is the light on it, up to MOST_TINT.
struct Placed {
    uint32_t part; // in the order of its file; one that is not there is left out
    Frame frame;   // no axis longer than one, and all at right angles
    float tint[3];
};
constexpr float MOST_TINT = 1.75f;
// An actor in the room. `pose` has a joint for each of its bones: whatever the caller wants, as long as the places are
// those of the file's animations or between them.
constexpr uint32_t SEVER_BATCHES_MAX = 4;
constexpr uint32_t SEVER_CORNERS_MAX = 160;
constexpr uint32_t SEVER_MOVING_WORDS = (2u * SEVER_BATCHES_MAX + SEVER_CORNERS_MAX) * 4u; // 672 words = 2,688 B/turn (5,376 B double-buffered)

struct Actor {
    uint32_t who; // its number in the cast of the stage; each at most once in a scene
    const Joint *pose;
    float feet[3], yaw;
    Lit lit; // its tint as above
    float open, shut; // the mouth and the eyes, 0 to 1
    const uint8_t *parts; // for each of its bones a number; null: all are lit alike
    uint8_t part;     // what has this one is as bright as it can be, the rest is dark
    uint8_t gone_mask; // bits 0..=5: TORSO, HEAD, L_ARM, R_ARM, L_LEG, R_LEG gone (law 21.33)
    uint8_t pick_rgb[3]; // 0 = white pick; non-zero = chosen-part VU1 tint * 128, clamped <= 224 (law 23.20)
};
// One detached severed part drawn outside Scene::actors (avoids chain.cpp drawn-bit dedup, law 21.34).
struct ActorSever {
    uint32_t who;       // cast slot index
    uint8_t part;       // 1..=6 matching ActorBatch::zero part id
    uint8_t pad[3];
    const Joint *pose;
    float feet[3], yaw;
    Lit lit;
};
// Faces the camera. Colour 128 and alpha 128 leave the texture as it is.
struct Sprite {
    float at[3], size, turn; // half its width, radians
    uint32_t texture;
    uint8_t color[4];
    bool add; // adds light instead of covering
};
struct Shadow {
    float at[3];
    float radius;
    float normal[3];
    uint8_t alpha;
    uint8_t pad[3];
};
static_assert(sizeof(Shadow) == 32);
constexpr uint32_t MAX_PLACED = FIGHTERS * LIMBS, MAX_SPRITES = PUFFS + PELLETS + 1, MAX_THINGS = 64;
struct Scene {
    Camera camera;
    uint32_t placed_count, thing_count, actor_count, sprite_count, shadow_count;
    bool bare; // nothing of the room is in it: behind everything lies the dark of the pages
    bool has_held, held_came; // the second: it is a part of the models that came with the room
    bool has_sever;           // draw `sever` via its dedicated DMA path (law 21.34)
    Placed placed[MAX_PLACED];
    Placed things[MAX_THINGS]; // parts of the models that came with the room
    Actor actors[MAX_ACTORS];
    ActorSever sever;
    Placed held; // in the camera's space, in front of everything
    Sprite sprites[MAX_SPRITES];
    Shadow shadows[MAX_ACTORS];
    Quads quads;
    const Seen *seen; // only these batches of the room; null: all
    bool day_active;  // false: byte-for-byte identical path (law 34.1)
    float day_land[3];
    float day_sky[3];
    uint8_t day_bg[3];
    uint8_t day_band[4];
    bool haze_active; // outdoor haze, false off/indoors/page that hides the world (law 35.1)
    uint8_t haze_color[3]; // the low sky of the hour (law 35.5)
    bool has_hands; // who holds `held`: arms in the player's own slot of the cast, who is then not among `actors`
    Actor hands;    // in the camera's space too; its feet and yaw are not used
    Bone hands_at;  // but where it stands
    uint32_t head_count; // headgear parts drawn from Stage::head (0..=2)
    Placed head[2];
    bool has_other; // beside `held`, and in its light: what the left hand has on, for gloves
    Placed other;
};

// VU1's data memory, in quadwords: constants, then two buffers, each a batch and what is made of it.
constexpr uint32_t VU_BASE = 8, VU_OFFSET = 508;

struct Packet {
    const void *data; // on 16 bytes
    uint32_t qwords;
};
// A batch in a room's or a models file.
inline Packet batch_packet(const void *file, const RoomBatch &b) { return {static_cast<const uint8_t *>(file) + b.packet, packet_qwords(b.count)}; }
// The batches of a part and the changes of texture between them, as a piece of chain that a frame's
// chain calls. The first texture is not in it: the part before may have set it already.
struct Run {
    const uint32_t *chain; // null: the part has no batches
    uint32_t last;         // the texture it leaves, counted in the models
    uint32_t triangles;
};
// A models file whose packets are ready, and what is made of it once.
struct ModelSet {
    const ModelHeader *file = nullptr; // null: there is none
    const Run *runs = nullptr;         // one for every part; null: none were made
    uint32_t texture = 0;              // the first of its textures
};
// Words of a chain for all that no file bounds, of a picture with the new land: one purse, because no picture needs the most of each. What it does not
// pay is left out and counted (FrameStats::clip_lost).
constexpr uint32_t OPEN_WORDS = 38000;
// What stays the same from frame to frame.
struct Stage {
    const RoomHeader *room; // its packets are ready
    uint32_t first_add; // batches from here on add light
    const uint64_t *tex0; // the room's textures first
    uint32_t depth_address;
    ModelSet models, things = {}, head = {}; // the engine's own, those that came with the room, and player headgear
    const Cast *cast = nullptr;
    uint32_t cast_count = 0;
    float (*points)[4] = nullptr; // room for ACTOR_POINTS of the actor that is being drawn, on 16 bytes
    uint32_t *sever_moving = nullptr; // double-buffered moving packets for Scene::sever (SEVER_MOVING_WORDS words)
    const uint64_t *pictures = nullptr; // the textures of the menus
    uint32_t picture_count = 0;
    float origin[3] = {};     // where the room's corners and batches are counted from; everything else is in the world
    bool outdoors = false;    // reserves day/night DMA slack only for outdoor land pieces (chains_fit)
    bool cast_unlit = false;  // reserves unlit pass constants/texture switch when any body in the cast has ACTOR_BATCH_UNLIT
    DaySky sky = {};          // outdoor sky dome textures scanned once per piece
    LandTable *land = nullptr; // the new land (terrain.h), when there is one: the room is only its frame, the sky
    const uint64_t *land_tex0 = nullptr; // LAND_TEXTURES of its place, and the white one
    bool with_land = false;   // reserves room for it
    uint32_t open = OPEN_WORDS; // words in a picture for the land, what is cut, and what the haze changes, when there is the new land
};

// Makes the packets of the batches from `from` up to `to` ready to be sent. A file must have passed its check, and be given here once
// before anything is drawn from it; no harm if twice.
void packets_ready(RoomHeader *room, uint32_t from, uint32_t to);
void packets_ready(ModelHeader *models);

// Runs: words to set aside, and how they are made. They hold places in graphics memory: make them again when `tex0` changes.
uint32_t runs_words(const ModelHeader *models);
void runs_build(uint32_t *at, Run *list, const ModelHeader *models, const uint64_t *tex0);

uint32_t chain_first_add(const RoomHeader *room);
// What the length of a chain depends on: batches, and changes of texture with the first of each of the room's three runs.
struct RoomLoad { uint32_t batches, changes, layers = 0; }; // layers: batches that lie on something (room_layer), of a room indoors
RoomLoad room_load(const RoomHeader *room);
// Worst-case chain words reserved for Scene::sever (law 21.34).
uint32_t sever_chain_words();
// Most words that any scene can take in a chain, with this room or with any that has no more than `most`.
uint32_t chain_words(const Stage &s, const RoomLoad &most);
inline uint32_t chain_words(const Stage &s) { return chain_words(s, room_load(s.room)); }
// Writes the chain at `at`, which lies on 16 bytes, and returns its end.
uint32_t *chain_build(uint32_t *at, const Stage &s, const Scene &scene, uint32_t frame_address, FrameStats &stats);

// The chain that loads VU1's program.
uint32_t program_words(uint32_t pairs);
void program_build(uint32_t *at, const uint32_t *code, uint32_t pairs);
