// A player made of code, for tests: it does a list of errands with the sticks and the buttons alone, so that all that lies
// between them and the story is used as a person would use it. The same on the PC and on the console.
#pragma once
#include "play.h"

namespace play {

struct Errand { // ERRANDS.DAT is a list of them, little-endian
    enum What : uint32_t {
        GO,     // near the placed thing `id`, through as many rooms as it takes
        USE,    // there, and CROSS pressed on it
        ANSWER, // the topic `id` is chosen when it is offered, or the recipe `id` made once; before that, the bot answers as it likes
        STAGE,  // the quest `id` has come to the stage `number`
        WAIT,   // `number` tenths of a second
        GOAL,   // the goal `number` of the quest `id` is shown
        PUT,    // the player is put beside the placed thing `id`: for tests that begin in the middle
        HIT,    // the placed thing or person `id` is attacked until it was hit, or is dead
        KILL,   // until it is dead
        SAVE,   // in the pause, as soon as it can be; done when it is on the card. `number` 1: a card that is new is formatted
        LOAD,   // in the title or in the pause; done when the game is there
        TAKE,   // the container `id` is opened and everything taken out of it
        BUY,    // on the page of trading: `number` of the thing `id`, or as many as there are
        SELL,
        PICK,   // the lock of the placed thing `id` is picked
        SNEAK,  // `number` 1: the player crouches from now on and goes softly; 0: stands again
        BEAR,   // so many blows of the person `id` are taken, `number` below 0: behind the guard; or it is dead
        THROW,  // something that bursts is thrown at the placed thing or person `id` until a blast has reached it, or it is dead
        LEARN,  // the perk `id` is chosen in the journal, for a new level
        HURRY,  // `number` 1: from now on CROSS and START are pressed once too often wherever a page comes or goes; 0: no more
        SKILL,  // from now on the skill `number` (0 to 12, as the page of skills lists them) is marked first there; the list goes on, but does not end without it
        AIM,    // `number` 1: from now on it fights with aimed fire (L2) wherever that can be, and by hand meanwhile; 0: no more
        WEAR    // the thing `id` is put on in the page of belongings; with `number` 1 it is taken off. Done when the book is closed and it is as asked
    } what;
    uint32_t id; // as in the story file
    int32_t number;
};
static_assert(sizeof(Errand) == 12);

struct Bot {
    const Errand *list;
    int count, at;        // at == count: all done
    bool failed;          // the errand `at` could not be done
    bool patient;         // hears every line to its end
    bool hurries;         // HURRY, and how often it has
    uint32_t hasty;
    bool aims;            // AIM, and how many shots were queued when it last asked for one more; -1: it has not
    int queued;
    uint16_t wishes, granted; // SKILL: a bit for each, and those with which a page of skills was left
    story::Form form;     // of the errand
    float since;          // seconds in this errand, without those in which nobody can act
    float beat;           // seconds until the next button
    float nearest, stuck; // how near it has come to where it goes, and the seconds since, or without a step while the way is still long
    float aside; // for how long it still walks past what stops it in a fight, and to which side
    bool turn;
    float was[2];         // where it stood in the last step
    float stood[3];       // where the player stood
    story::Form heads;    // for what
    Traveller travels;
    bool waits;           // for a way that is being looked for
    story::Form passes;   // who stands in the way, and on which side it goes past them
    bool left;
    bool fires;           // the trigger was pressed in the last step
    bool asked;           // SAVE and LOAD: it was chosen, and the card is at work
    uint8_t chosen[256];  // how often each answer was given
    uint8_t before[256];  // the same when it saved: who loads that has not given the later ones
    uint32_t rounds;      // of buttons on a page
    uint32_t borne;       // Battle::borne when BEAR began
    int trades;           // it has just agreed to one, and had so many of the thing before; -1: no
    // Who has died is back at the last calm moment, and does again what came after it.
    uint32_t keeps, deaths; // as they were in the last step
    int calm;               // the errand of that moment
    uint8_t then[256];      // and `chosen`
};

void bot_start(Bot &, const Errand *, int count);
// What it does with the controller in the next play_step. Changes nothing in the game but what is worked out for searching ways.
Input bot_step(Bot &, Game &, float seconds);

} // namespace play
