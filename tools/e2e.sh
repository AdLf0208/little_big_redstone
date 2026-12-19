#!/usr/bin/env bash
# In-game check for the Little Big Redstone microchip slice.
#
# The rig (The End, floor at y=63): a microchip at (0,64,0) configured with
# `/lbr circuit 0 64 0 and north south east` — input A on the north face, input B
# on the south face, output on the east face, a redstone lamp at (1,64,0).
# Redstone blocks are the 15-strength sources; a line of redstone wire from a
# block 12 blocks south is the 5-strength source.
#
#   1. the jar's truth table, in game: dark/dark -> dark, A only -> dark,
#      B only -> dark, A+B -> lit (the three wrong combinations are the
#      controls for the one right one);
#   2. removing A with B still powered darkens it again (not a latch);
#   3. analog: A=15 with B=5 still lights it (an AND that demanded 15 on both
#      would stay dark), and the microchip's saved per-face power reads 15;
#   4. the face properties: the powered input faces and the emitting output
#      face are true, the others false;
#   5. the circuit and its state survive a full quit + relaunch of the same
#      world, with no reconfigure;
#   6. `/lbr ... status` reports the AND gate, the two input ports and the
#      output port; `/lbr ... clear` empties it and the lamp stays dark with
#      both inputs on;
#   7. every wrong command is refused with a message and changes nothing
#      (duplicate face, unknown face, no microchip there, unknown action);
#   8. the debugger (0.2.17): on the live AND scene, `/lbr ... debug` reads every
#      component's live ports (north 15, south 15, the AND gate 15,15 -> 15, east
#      15); removing the north input reads north 0 and east 0 while south stays
#      15; a stone cell answers that there is no microchip there; the readout
#      writes nothing;
#   9. counterfactual: stone in the microchip's cell, both inputs powered ->
#      lamp dark;
#  10. the six gates (0.2.2): NOT, OR, XOR, NAND and NOR on the jar's own truth
#      tables. The lamp shows ON/OFF; a **redstone wire** where the lamp stands
#      and a **pass-through output port** (`/lbr ... output east 0 weak`) show
#      the exact strength, so OR and XOR prove their analog "greatest input"
#      rule and NOT/NAND/NOR prove they emit 1, not 15;
#  11. XOR's four-input scene: an odd number of inputs on is ON, an even number
#      OFF (1, 2, 3 and 4 inputs);
#  12. `/lbr ... status` names each gate and its input count;
#  13. the RS NOR latch (0.2.3): set stores its analog value, the output is held
#      after the input is removed (the memory), reset clears it and it holds off,
#      both inputs on is off, and the latch's type survives a save;
#  14. the T flip-flop (0.2.4): each rising edge toggles the output, an OFF output
#      stores the input's analog strength, the value is held while the input is
#      gone, and the saved edge memory survives a reload;
#  15. the pulse throttler (0.2.5): a rising edge starts a window of the configured
#      ticks, then the output is off while the input stays on (no retrigger), a
#      new edge restarts it, a configured strength is constant, and duration 0
#      passes the input through;
#  16. the sequencer (0.2.6): a brief input pulse counts up to the delay in weak
#      mode (dark through the count, ON once the counter reaches it, then held),
#      strong mode counts down without the input, counter mode keeps its count
#      across pulses, auto reset returns the counter to 0, the reset port clears
#      it, and the completed output carries the input's analog strength;
#  17. the battery (0.2.7): no input port; its output port (pass-through) reads
#      exactly the configured strength (9, then 3), and a cleared circuit reads 0;
#  18. the reader (0.2.8): no input port; it reads a chest beside the chip on its
#      configured face. Comparator mode reads the chest's comparator signal
#      (empty 0, one diamond exactly 1, emptied 0) and item mode counts the
#      items against its threshold;
#  19. the tag (0.2.9): an emitter (one input, no output) sends its strength on
#      its label and a sensor (no input, one output) reads the strongest ON
#      emitter with the same label once its threshold is met. One chip holds
#      both: a 9-strength input reads exactly 9 on the sensor's output wire, the
#      input gone reads 0, and a threshold of 2 with one emitting chip stays 0;
#  20. the calculator (0.2.10): 2..10 inputs and one output. Addition sums the
#      wired input strengths clamped to 15 (3+5 reads 8; 9+9 reads 15, not 18);
#      subtraction takes the first input minus the rest, clamped at 0 (9-3
#      reads 6; 5-10 reads 0);
#  21. the comparator (0.2.11): 1..10 B inputs (plus A when the strength is 0)
#      and one output. Every B (all mode) or one (any) is compared against A
#      with <=, == or >=, and an ON output emits A, never the matching B: both
#      B at 5 read 5 with A=5; one B missing is dark under all; a 9 fails
#      equality; any mode turns ON with one B; at-least matches 9 and still
#      reads A=5; a passed-in A reads its own 9; 16 is refused;
#  22. the selector (0.2.12): 2..10 outputs and exactly one is ON. Setter mode
#      has one input per output and the LAST ON input wins with its own analog
#      value (north 9 + south 3 read east 0 / west 3; swapped, west 9); counter
#      mode's held input steps the ON output every tick, so it is asserted
#      against the frozen saved selection after the input is removed (the
#      selected port carries the stored signal, the other is dark), both held
#      inputs cancel, and index mode emits the port's 1-based index;
#  23. the randomizer (0.2.13): one input and 1..10 outputs, exactly one ON when
#      its chance roll passes. Chance 0 with the input held never draws (both
#      output wires dark); chance 100 draws exactly one port per tick, the saved
#      draw covers both ports over the samples, and the wires carry the input on
#      exactly one of them;
#  24. the logic array (0.2.14; every colour 0.2.16): the saved board travels
#      between microchips. An AND board is saved from chip A with a sneak-use of
#      a white array and installed on the empty chip B with a plain use; status
#      on B names the same AND gate and B's east wire lights on both inputs
#      exactly as A's. Controls: an unsaved array installs nothing (B stays
#      empty), and a board changed on B is replaced by the saved one on the next
#      install (it is a snapshot, not a link). All sixteen array ids bind and an
#      unknown colour is refused;
#  25. the sixteen microchip colours (0.2.15): the jar's block family is one
#      microchip per dye colour. A white chip is given, placed and runs the same
#      AND circuit as the red one (its east wire reads 15), an unknown colour id
#      is refused, and every one of the sixteen colours binds its block id and
#      the six face states;
#  26. the content half: all 64 microchip states bind, the item is
#      `/give`-able, the block drops itself to a diamond pickaxe, the jar's own
#      shaped recipes craft from the circuit board and the `c:` tags
#      (`tools/craft_check.py`, all sixteen colours), and a stick in the circuit
#      board's place crafts nothing.
#  27. the logic component items and the redstone bit (0.2.18): the jar's
#      `logic_components` tag (nineteen items) plus the redstone bit. Every id is
#      given and arrives, an unknown component id (`red_gate`) is refused, using a
#      component on the microchip changes nothing (no board GUI), and the jar's
#      shaped recipes for the bit and for every component craft in the table
#      (`tools/craft_check.py`).
#  28. the drop carries the circuit (0.2.19): a chip configured with the AND
#      scene is broken with a diamond pickaxe, and the dropped microchip placed
#      elsewhere comes back as the same board (`status` names the AND gate) and
#      computes (its east wire lights on both inputs). A chip with no circuit
#      still drops itself.
#
# SELFTEST=drops keeps the rig but asserts the chip placed from the drop is
# EMPTY while it holds the AND gate, so the run must fail: the counterfactual
# proving the drop assertions can fail.
#
# SELFTEST=1 keeps the rig but asserts a logic component item is ABSENT right
# after it was given, so the run must fail: the counterfactual proving the
# component item family's assertions can fail (this is the hosted inverted leg).
# SELFTEST=debugger keeps the rig but asserts the debugger's north port read 0
# while it reads 15, so the run must fail: the counterfactual proving the
# debugger's readout assertions can fail.
# SELFTEST=chips keeps the rig but asserts the white microchip's east wire is
# DARK while it carries 15, so the run must fail: the counterfactual proving the
# microchip colour family's assertions can fail.
# SELFTEST=array keeps the rig but asserts the second microchip is still empty
# after the logic array pasted its board onto it, so the run must fail: the
# counterfactual proving the array's paste assertions can fail.
# SELFTEST=randomizer keeps the rig but asserts one randomizer output is ON
# while its input is off, so the run must fail: the counterfactual proving the
# randomizer's assertions can fail.
# SELFTEST=selector keeps the rig but asserts the selector's losing output is ON
# while only one output can be, so the run must fail: the counterfactual proving
# the selector's assertions can fail.
# SELFTEST=comparator keeps the rig but asserts the comparator's output wire is
# ON while no B matches A, so the run must fail: the counterfactual proving the
# comparator's assertions can fail.
# SELFTEST=calculator keeps the rig but asserts the calculator's output wire is
# DARK while its inputs sum to 8, so the run must fail: the counterfactual
# proving the calculator's assertions can fail.
# SELFTEST=tag keeps the rig but asserts the tag's output wire is ON while no
# input arrives, so the run must fail: the counterfactual proving the tag's
# assertions can fail.
# SELFTEST=reader keeps the rig but asserts the reader's output wire is dark
# while the chest beside it holds a diamond, so the run must fail: the
# counterfactual proving the reader's assertions can fail.
# SELFTEST=battery keeps the rig but asserts the battery's output wire is dark
# while the battery emits, so the run must fail: the counterfactual proving the
# battery's emission assertions can fail.
# SELFTEST=sequencer keeps the rig but asserts the sequencer's output is already
# ON early in its count, so the run must fail: the counterfactual proving the
# sequencer's count assertions can fail.
# SELFTEST=throttle keeps the rig but asserts the pulse throttler's output is
# still ON after its window, so the run must fail: the counterfactual proving the
# throttler's window assertions can fail.
# SELFTEST=tff keeps the rig but asserts the T flip-flop's toggled-off output is
# ON after the second pulse, so the run must fail: the counterfactual proving the
# flip-flop's toggle and memory assertions can fail.
# SELFTEST=latch keeps the rig but asserts the held latch output is DARK after its
# set input is removed, so the run must fail: the counterfactual proving the
# latch's memory assertion can fail.
# SELFTEST=lamp keeps the rig but asserts the unpowered lamp is LIT, so the run
# must fail: the counterfactual proving the lamp checks can fail.
# SELFTEST=gates keeps the rig but asserts NOT's ON output is dark, so the run
# must fail: the counterfactual proving the gate assertions can fail.
#
# Since 0.2.0 the port is one flat SDK `.hmod`: the code is compiled into the game
# by the launcher and `assets/`/`data/` are loaded from the same package, so the
# game under test is one the **launcher** built with this package:
#
#   GAME=<instance>/horizon-client tools/e2e.sh
#
# (0.1.0 ran a game built from source with `--dev-mod content/`; that path and the
# embedded-content bundle it needed are gone, see notes.md.)
#
# CONTROL_GAME=<an unmodded launcher game> runs the negative control first: the
# microchip id must be unknown there, so the run proves the ids come from this
# package and not from the harness.
#
# SELFTEST=lamp keeps the rig but asserts the unpowered lamp is LIT, so the run
# must fail: the counterfactual proving the lamp checks can fail.
set -Eeuo pipefail

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
# The control binary is shared at the campaign pin (same protocol). `GAME` has no
# default on purpose: a native `.hmod` is compiled into the game by the launcher,
# so there is no per-port build to fall back to.
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-11cd443/horizon-ctl}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-/tmp/opencode/little_big_redstone-e2e.sock}
SELFTEST=${SELFTEST:-0}
WORLD=LittleBigRedstoneE2E
CONTROL_WORLD=LittleBigRedstoneControl

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -n "$GAME" ] || {
    echo "GAME is required: a game the launcher built with little_big_redstone.hmod" >&2
    echo "  (horizon-launcher native-build . --instance <i> --trust-native-code)" >&2
    exit 1
}
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d /tmp/opencode/little_big_redstone-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
# The hosted workflow accepts an inverted leg only when the failure message
# carries its marker: `(selftest, must fail)` for the generic SELFTEST=1
# inversion, `(selftest: must fail)` for a family one. INVERTED is set only
# around an assertion that is expected to fail.
INVERTED=0
fail() {
    if [ "$INVERTED" = 1 ]; then
        if [ "${SELFTEST:-0}" = 1 ]; then
            echo "FAIL: $* (selftest, must fail)" >&2
        else
            echo "FAIL: $* (selftest: must fail)" >&2
        fi
    else
        echo "FAIL: $*" >&2
    fi
    exit 1
}
# Run one assertion as a SELFTEST inversion: it must fail, and the marker says so.
inverted() {
    local status
    INVERTED=1
    "$@"
    status=$?
    INVERTED=0
    return $status
}

# A server-side write in the End (the rig's dimension).
setblock() { ctl command "execute in minecraft:the_end run setblock $1" >/dev/null; }
# A native mod command is typed as player chat (`ctl command` bypasses
# `perform_command` at this pin).
say() { ctl chat "/$1" >/dev/null; }
messages() { ctl messages 40 | jq -r '.chat[]' 2>/dev/null || true; }

block_state() { ctl block "$1" "$2" "$3" | jq -r '.state // empty'; }
# A state string is `name[prop=value,...]`; the property list alone, comma
# wrapped, so one `prop=value` can be matched at any position.
block_props() { local state; state=$(block_state "$1" "$2" "$3"); state=${state#*[}; printf ',%s,' "${state%]}"; }
block_name() { ctl block "$1" "$2" "$3" | jq -r '.name // .block // empty'; }

# A face property and a lamp are written by the level-tick evaluation, one tick
# after the input settles, and the client's block copy arrives with the server's
# update: give each assertion a few windows before calling it wrong (measured
# 2026-11-12: the analog phase's lamp read raced its own tick).
expect_lamp() { # x y z lit
    local state i
    for i in 1 2 3 4; do
        state=$(block_state "$1" "$2" "$3")
        case "$state" in
            *"lit=$4"*) echo "lamp $1,$2,$3: $state"; return 0 ;;
        esac
        ctl wait 4
    done
    fail "expected the lamp at $1,$2,$3 lit=$4, got '$state'"
}
# One `key=value` per argument: the pin may print a block state's properties in
# any order, so a combined substring would be brittle.
expect_chip() {
    local state pair i missing
    for i in 1 2 3 4; do
        state=$(block_props 0 64 0)
        missing=""
        for pair in "$@"; do
            case "$state" in
                *",$pair,"*) ;;
                *) missing=$pair ;;
            esac
        done
        if [ -z "$missing" ]; then
            echo "microchip: $state"
            return 0
        fi
        ctl wait 4
    done
    fail "expected the microchip state to contain $missing, got '$(block_state 0 64 0)'"
}
expect_message() { # substring
    local all
    all=$(messages)
    case "$all" in
        *"$1"*) echo "reply: $1" ;;
        *) fail "no chat reply containing '$1'; last lines: $(printf '%s' "$all" | tail -3 | tr '\n' '|')" ;;
    esac
}

# The microchip's saved per-face power (`MicrochipBlockEntity`'s compound, the
# port's `power` cache), printed as the int array.
chip_power() {
    ctl command "execute in minecraft:the_end run data get block 0 64 0 microchip.power" \
        | jq -r '.chat // [] | join(" ")'
}

# The strength the microchip emits on its east face (the output port), read from
# the saved compound: `data get ... microchip.power[5]` replies with the number.
chip_face_power() {
    ctl command "execute in minecraft:the_end run data get block 0 64 0 microchip.power[5]" \
        | jq -r '.chat // [] | join(" ")'
}
expect_face_power() { # strength
    local got i
    for i in 1 2 3; do
        got=$(chip_face_power)
        case " $got " in
            *" $1 "*) echo "microchip east face power: $got"; return 0 ;;
        esac
        ctl wait 4
    done
    fail "expected the microchip's east face to emit $1, got '$got'"
}

# The redstone wire standing where the lamp was: with the output port passing its
# input through (strength 0) the wire carries the gate's own value. Two output
# faces exist for the selector: east (x=1) and west (x=-1).
expect_wire_at() { # x strength
    local state i
    for i in 1 2 3 4 5 6 7 8; do
        state=$(block_props "$1" 64 0)
        case "$state" in
            *",power=$2,"*) echo "output wire $1,64,0: $state"; return 0 ;;
        esac
        ctl wait 4
    done
    fail "expected the output wire at $1,64,0 to carry power=$2, got '$(block_state "$1" 64 0)'"
}
expect_wire() { # strength
    expect_wire_at 1 "$1"
}
expect_west_wire() { # strength
    expect_wire_at -1 "$1"
}
# One wire's power property, without failing: a random target cannot be retried
# for a fixed value.
wire_power() { # x
    block_props "$1" 64 0 | grep -oE 'power=[0-9]+' | cut -d= -f2
}

# A decaying line along z: a redstone block `distance` blocks from the chip's
# face with wires between, so the wire at the face carries 15 - (distance - 2)
# (12 -> 5, 14 -> 3). Every placement is read back.
analog_line() { # distance sign (+1 south, -1 north)
    local d=$1 sign=$2 i state attempt
    for i in $(seq 1 $((d - 1))); do
        setblock "0 64 $((sign * i)) minecraft:redstone_wire"
        ctl wait 1
        # The block's server copy normally arrives within the tick; retry the
        # read under load before calling the placement wrong, and say what was
        # actually read (a silently refused placement reads air).
        for attempt in 1 2 3 4; do
            state=$(block_state 0 64 $((sign * i)))
            case "$state" in
                *redstone_wire*) break ;;
                *) ctl wait 2 ;;
            esac
        done
        case "$state" in
            *redstone_wire*) ;;
            *) fail "the analog wire at 0,64,$((sign * i)) did not place (read '$state')" ;;
        esac
    done
    setblock "0 64 $((sign * d)) minecraft:redstone_block"
}
analog_clear() {
    local i
    for i in $(seq 1 14); do
        setblock "0 64 $i minecraft:air"
        setblock "0 64 -$i minecraft:air"
    done
}

# A reply the port just sent: matched only in the newest few chat lines, so an
# older message that happens to contain the same words cannot satisfy it.
expect_recent() { # substring
    local all i
    for i in 1 2 3 4; do
        all=$(ctl messages 6 | jq -r '.chat[]' 2>/dev/null || true)
        case "$all" in
            *"$1"*) echo "reply: $1"; return 0 ;;
        esac
        ctl wait 4
    done
    fail "no recent reply containing '$1'; newest lines: $(printf '%s' "$all" | tail -3 | tr '\n' '|')"
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ -f "$SCRATCH/logs/latest.log" ]; then
        mkdir -p "$PORT/target" 2>/dev/null || true
        cp "$SCRATCH/logs/latest.log" "$PORT/target/last-game.log" 2>/dev/null || true
    fi
    rm -rf "$SCRATCH" 2>/dev/null || true
    # Last line of every run: `check-e2e-logs.py` reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT
# A bare `ctl` (or any command) failing under `set -e` used to end the run with no
# message at all. Name the command and show the game log's tail, so the next
# hosted failure is diagnosable from its transcript alone.
trap 'code=$?; trap - ERR; echo "FAIL: line $LINENO: $BASH_COMMAND (exit $code)" >&2; if [ -n "${SCRATCH:-}" ] && [ -f "$SCRATCH/logs/latest.log" ]; then echo "--- game log tail ---" >&2; tail -n 60 "$SCRATCH/logs/latest.log" >&2; fi; exit $code' ERR

launch() { # launch [WORLD] [GAME]
    local world=${1:-$WORLD}
    local game=${2:-$GAME}
    rm -f "$SOCK"
    cd "$SCRATCH"
    # No --dev-mod: a native `.hmod` is compiled into the launcher's game and its
    # assets/data travel in the same package.
    "$CTL" --socket "$SOCK" launch --game "$game" --world "$world" --seed 20261112 \
        --creative --offscreen --wait --resources "$RES" >/dev/null
    ctl wait-ready 120
}

# Back at the rig after a launch or a relaunch, without touching the blocks.
# The wait matters: `execute in ... run fill` before the End chunk is loaded
# answers ok and changes nothing, and a redstone wire placed on the missing
# floor is removed a tick later (measured 2026-11-12).
go_home() {
    ctl command "execute in minecraft:the_end run tp @s 2.5 64 3.5" >/dev/null
    ctl wait 20
}

# A fresh world's rig: a stone floor and clear air, built after the player is in
# the End and the chunk is loaded. The player stands south-east of the
# microchip (never inside it, and out of the wire line's way).
build_rig() {
    go_home
    # The End's dragon and endermen are not part of this rig: the dragon
    # destroys blocks it flies through (measured 2026-12-17: the output wire at
    # 1,64,0 read back as air at random points of three runs) and endermen move
    # blocks. Freeze the dragon and switch mob griefing off so the fixture is
    # deterministic; both are harness hygiene, not product assertions.
    ctl command "gamerule mob_griefing false" >/dev/null
    ctl command "execute in minecraft:the_end run data merge entity @e[type=minecraft:ender_dragon,limit=1] {NoAI:1b}" >/dev/null || true
    # The floor and the air cover the analog lines as well: the gate phases build
    # a 13-block line north of the chip, so z=-14 is inside the rig.
    ctl command "execute in minecraft:the_end run fill -14 63 -14 16 63 16 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run fill -14 64 -14 16 70 16 minecraft:air" >/dev/null
    ctl wait 10
    floor=$(block_name 0 63 1)
    [ "$floor" = "minecraft:stone" ] || fail "the rig floor did not fill at 0,63,1 (read '$floor')"
    go_home
}

# The negative control (CONTROL_GAME): an unmodded launcher game, where the
# microchip id must be unknown — the run then proves the ids come from this
# package and not from the harness.
control_leg() {
    echo "== control: an unmodded launcher game knows no microchip =="
    launch "$CONTROL_WORLD" "$CONTROL_GAME"
    build_rig
    setblock "0 64 0 little_big_redstone:red_microchip" 2>/dev/null || true
    ctl wait 6
    local name
    name=$(block_name 0 64 0)
    [ "$name" = "minecraft:air" ] || fail "the control game holds $name, so the microchip id was known"
    ctl give little_big_redstone:red_microchip 1 >/dev/null 2>&1 || true
    ctl wait 4
    ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "little_big_redstone:red_microchip")] | length == 0' >/dev/null \
        || fail "the control game has a microchip item, so the package is installed there"
    echo "  without the package: no microchip item, the cell stayed $name"
    ctl quit >/dev/null 2>&1 || true
    # Let the control game leave the socket before the modded leg launches.
    sleep 4
}

echo "== launch (The End, a launcher-built game carrying little_big_redstone.hmod) =="
# The control is opt-in (CONTROL=1 with CONTROL_GAME): the launcher's `GAME=$CONTROL_GAME` leg
# is the campaign's control, and launching both here left the first game's socket to the second.
if [ "${CONTROL:-0}" = 1 ]; then
    [ -n "$CONTROL_GAME" ] || fail "CONTROL=1 needs CONTROL_GAME (hosted workflow env (gh-slice.sh) <mod>)"
    control_leg
fi
launch
build_rig

echo "== the microchip block binds and the command builds the guide's AND scene =="
setblock "0 64 0 little_big_redstone:red_microchip"
setblock "1 64 0 minecraft:redstone_lamp"
ctl wait 6
[ "$(block_name 0 64 0)" = "little_big_redstone:red_microchip" ] || fail "the microchip did not place"
say "lbr circuit 0 64 0 and north south east"
ctl wait 6
expect_message "AND gate at 0 64 0: inputs north and south, output east"
expect_chip east=false north=false south=false

echo "== truth table 0,0 -> 0 (unpowered is dark) =="
if [ "$SELFTEST" = lamp ]; then
    inverted expect_lamp 1 64 0 true   # selftest: the unpowered lamp is asserted lit (must FAIL)
else
    expect_lamp 1 64 0 false
fi

echo "== truth table 0,1 -> 0 (B only is dark) =="
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_lamp 1 64 0 false
expect_chip north=false south=true east=false

echo "== truth table 1,0 -> 0 (A only is dark) =="
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_lamp 1 64 0 false
expect_chip north=true south=false east=false

echo "== truth table 1,1 -> 1 (both inputs light the lamp) =="
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_lamp 1 64 0 true
expect_chip east=true north=true south=true

echo "== removing A with B still on darkens it (not a latch) =="
setblock "0 64 -1 minecraft:air"
ctl wait 6
expect_lamp 1 64 0 false
expect_chip east=false north=false south=true

echo "== analog: A=15 with B=5 still lights it, and the saved power is 15 =="
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:redstone_block"
# A line of 11 wires from a block at z=12 decays to power 5 at the microchip's
# south face. Each placement is read back: a wire that did not stick would
# otherwise only show up as a wrong number at the end.
for z in $(seq 1 11); do
    setblock "0 64 $z minecraft:redstone_wire"
    ctl wait 1
    got=$(block_state 0 64 "$z")
    case "$got" in
        *redstone_wire*) ;;
        *) fail "the wire at 0,64,$z did not place (read '$got')" ;;
    esac
done
setblock "0 64 12 minecraft:redstone_block"
# The client's block copy arrives with the server's update; give it two windows
# before calling the read wrong.
wire=$(block_state 0 64 1)
case "$wire" in
    *"power=5"*) ;;
    *)
        ctl wait 20
        wire=$(block_state 0 64 1)
        ;;
esac
case "$wire" in
    *"power=5"*) echo "south wire: $wire" ;;
    *)
        echo "the wire line as read:" >&2
        for z in $(seq 1 12); do echo "  0,64,$z: $(block_state 0 64 "$z")" >&2; done
        fail "expected the wire at 0,64,1 to carry power=5, got '$wire'"
        ;;
esac
expect_lamp 1 64 0 true
power=$(chip_power)
case "$power" in
    *"15"*) echo "microchip power: $power" ;;
    *) fail "expected the microchip to emit 15 on its east face, got '$power'" ;;
esac

echo "== the circuit and its state survive a relaunch =="
ctl quit >/dev/null 2>&1 || true
sleep 2
launch
# A relaunch can leave the End's win screen up and the player at the overworld
# spawn; close it and come back to the rig.
ctl close >/dev/null 2>&1 || true
ctl wait 4
go_home
ctl wait 10
expect_lamp 1 64 0 true
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "slot 2: AND gate with 2 inputs"

echo "== status reports the ports and writes nothing; clear empties the microchip =="
# The finding: the status path evaluated *with* writes. Compare the chip's saved
# data around the readout; `/data get` replies in the player's chat.
chip_data() { ctl chat "/data get block 0 64 0" >/dev/null; ctl wait 3 >/dev/null; ctl messages 4 | jq -r '.chat[0]'; }
data_before=$(chip_data)
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "I/O input on north"
expect_message "I/O output on east"
data_after=$(chip_data)
[ "$data_before" = "$data_after" ] \
    || fail "status changed the microchip: $data_before -> $data_after"
echo "  status left the chip's saved data unchanged"
say "lbr circuit 0 64 0 clear"
ctl wait 6
expect_message "cleared the microchip at 0 64 0"
ctl wait 6
expect_lamp 1 64 0 false
expect_chip east=false north=false south=false
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "has no circuit"

echo "== every wrong command is refused and changes nothing =="
say "lbr circuit 0 64 0 and north north east"
ctl wait 4
expect_message "north is named twice"
say "lbr circuit 0 64 0 and north south sideways"
ctl wait 4
expect_message "sideways is not a face"
# `flip` is a word in the gate position and not a gate, so the port itself refuses it
# (0.2.2 made the gate a word; 0.2.0 had fixed literals and the dispatcher refused it).
say "lbr circuit 0 64 0 flip north south east"
ctl wait 4
expect_message "flip is not an action"
echo "  an unknown gate word is refused by the port, and the circuit is still empty"
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "has no circuit"
say "lbr circuit 0 64 5 status"
ctl wait 4
expect_message "no microchip at 0 64 5"
say "lbr circuit 0 64 0 and north south east"
ctl wait 6
expect_message "AND gate at 0 64 0"
ctl wait 6
expect_lamp 1 64 0 true

echo "== debugger: every component's live inputs and output, and it writes nothing =="
# The debugger (`LogicDebugger`) has no ports and no behaviour of its own; its
# board view is the `/lbr ... debug` readout. Both inputs are forced to 15 with
# redstone blocks (the analog wire line of the earlier phase still reaches the
# south face at 5 otherwise).
setblock "0 64 -1 minecraft:redstone_block"
setblock "0 64 1 minecraft:redstone_block"
ctl wait 10
chip_saved() { ctl command "execute in minecraft:the_end run data get block 0 64 0" | jq -r '.chat // [] | join(" ")'; }
saved_before=$(chip_saved)
say "lbr circuit 0 64 0 debug"
ctl wait 6
expect_recent "slot 0: I/O input on north: face in 15, out 15"
expect_recent "slot 1: I/O input on south: face in 15, out 15"
expect_recent "slot 2: AND gate: in 15, 15, out 15"
expect_recent "slot 3: I/O output on east: in 15, out 15"
saved_after=$(chip_saved)
[ "$saved_before" = "$saved_after" ] \
    || fail "debug changed the microchip: $saved_before -> $saved_after"
echo "  debug left the chip's saved data unchanged"
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/debugger-readout.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
if [ "$SELFTEST" = debugger ]; then
    # North reads 15, so asserting it 0 must fail (the debugger's counterfactual).
    inverted expect_recent "slot 0: I/O input on north: face in 0, out 0"
fi
# The north input removed: north 0, the AND output and the east face 0, and the
# south port keeps reading its 15.
setblock "0 64 -1 minecraft:air"
ctl wait 10
say "lbr circuit 0 64 0 debug"
ctl wait 6
expect_recent "slot 0: I/O input on north: face in 0, out 0"
expect_recent "slot 1: I/O input on south: face in 15, out 15"
expect_recent "slot 2: AND gate: in 0, 15, out 0"
expect_recent "slot 3: I/O output on east: in 0, out 0"
# A cell with no microchip answers so.
setblock "0 64 5 minecraft:stone"
ctl wait 4
say "lbr circuit 0 64 5 debug"
ctl wait 4
expect_recent "no microchip at 0 64 5"
setblock "0 64 5 minecraft:air"
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 8

echo "== counterfactual: stone in the microchip's cell, both inputs on =="
# The analog line is removed first: at this pin a redstone wire strongly powers
# a conductor beside it (`RedstoneWireBlock.getDirectSignal` ignores the
# direction), so a stone block next to a wire would be lit through the wire and
# the control would prove nothing about the microchip.
for z in $(seq 1 12); do setblock "0 64 $z minecraft:air"; done
setblock "0 64 1 minecraft:redstone_block"
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 8
expect_lamp 1 64 0 true
echo "with the microchip in place and both inputs powered: the lamp is lit"
setblock "0 64 0 minecraft:stone"
ctl wait 6
expect_lamp 1 64 0 false
echo "stone at 0,64,0 with both inputs powered: the lamp stays dark"
setblock "0 64 0 little_big_redstone:red_microchip"
ctl wait 4
say "lbr circuit 0 64 0 and north south east"
ctl wait 6
expect_lamp 1 64 0 true
echo "restored: the microchip lights it again"

echo "== the six gates: NOT, OR, XOR, NAND, NOR on the jar's truth tables =="
# The lamp is replaced by a redstone wire and the output port is set to pass its
# input through (strength 0), so every assertion below reads the gate's own value,
# not the output port's fixed 15.
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:air"
setblock "1 64 0 minecraft:redstone_wire"
ctl wait 8

echo "== NOT: 0 -> 1, 15 -> 0, and exactly 1 (boolean, never 15) =="
say "lbr circuit 0 64 0 not north east"
ctl wait 6
expect_message "NOT gate at 0 64 0: input north, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_message "the output port on east passes its input through (weak)"
if [ "${SELFTEST:-0}" = gates ]; then
    inverted expect_wire 0   # the gate counterfactual: NOT's ON output is asserted dark (must FAIL)
else
    expect_wire 1
fi
expect_face_power 1
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 0
setblock "0 64 -1 minecraft:air"
ctl wait 6

echo "== OR: 0,0 dark, 0,1 / 1,0 / 1,1 on, and the greatest input =="
say "lbr circuit 0 64 0 or north south east"
ctl wait 6
expect_message "OR gate at 0 64 0: inputs north and south, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 1 minecraft:air"
ctl wait 6
expect_wire 15
setblock "0 64 -1 minecraft:air"
ctl wait 4
# analog: north = 3, south = 5 -> OR yields 5 (an OR that only said ON would
# have to pass its input, so this is the guide's "greatest input" rule)
analog_line 12 1
analog_line 14 -1
ctl wait 8
expect_wire 5
expect_face_power 5

echo "== XOR: 0,0 / 1,1 dark, 0,1 / 1,0 on =="
analog_clear
ctl wait 8
say "lbr circuit 0 64 0 xor north south east"
ctl wait 6
expect_message "XOR gate at 0 64 0"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0

echo "== XOR's four-input scene: an odd number on is on, an even number off =="
say "lbr circuit 0 64 0 xor north south west up east"
ctl wait 6
expect_recent "XOR gate at 0 64 0: inputs north, south, west and up, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0                 # north + south on: two, even
setblock "-1 64 0 minecraft:redstone_block"
setblock "0 65 0 minecraft:redstone_block"
ctl wait 8
expect_wire 0                 # four inputs on: even
setblock "0 65 0 minecraft:air"   # up off -> three on: odd
ctl wait 8
expect_wire 15
setblock "-1 64 0 minecraft:air"  # west off -> two on: even
ctl wait 8
expect_wire 0
setblock "0 64 1 minecraft:air"   # south off -> one on: odd
ctl wait 8
expect_wire 15
analog_clear
ctl wait 6

echo "== NAND and NOR are boolean: they emit 1, not 15 =="
say "lbr circuit 0 64 0 nand north south east"
ctl wait 6
expect_recent "NAND gate at 0 64 0"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 1                 # 0,0 -> NAND on, and exactly 1
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 1                 # 15,0 -> NAND on, still exactly 1 (not 15)
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0                 # 15,15 -> NAND off
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:air"
ctl wait 6
say "lbr circuit 0 64 0 nor north south east"
ctl wait 6
expect_recent "NOR gate at 0 64 0"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 1                 # 0,0 -> NOR on, exactly 1
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0                 # any input on -> NOR off
setblock "0 64 1 minecraft:air"
ctl wait 6

echo "== RS NOR latch: set holds, reset holds, the set value is analog, both on is off =="
say "lbr circuit 0 64 0 latch north south east"
ctl wait 6
expect_recent "RS NOR latch at 0 64 0: set north, reset south, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
# Set A (north): on, and the wire carries the set value.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
# Remove A: the latch holds. A combinational component fails here.
setblock "0 64 -1 minecraft:air"
ctl wait 6
if [ "$SELFTEST" = latch ]; then
    inverted expect_wire 0   # the latch counterfactual: a held output is asserted dark (must FAIL)
else
    expect_wire 15
fi
# Reset B (south): off, and it holds off after B goes away.
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0
setblock "0 64 1 minecraft:air"
ctl wait 6
expect_wire 0
# Analog set: a wire line at 7 sets the latch to 7.
analog_line 10 -1
ctl wait 8
expect_wire 7
# Both inputs on: off, whatever was held (the reset wins).
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0
# Reset removed while the 7-strength set is still on: the set re-assigns it.
setblock "0 64 1 minecraft:air"
ctl wait 6
expect_wire 7
# The set removed: the latch holds the analog value.
analog_clear
ctl wait 8
expect_wire 7
# A reset clears it, and it holds off.
setblock "0 64 1 minecraft:redstone_block"
ctl wait 6
expect_wire 0
setblock "0 64 1 minecraft:air"
ctl wait 6
expect_wire 0

echo "== T flip-flop: a rising edge toggles, the analog input is stored, the state holds =="
say "lbr circuit 0 64 0 tff north east"
ctl wait 6
expect_recent "T flip-flop at 0 64 0: input north, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
# First rising edge: a redstone block arrives on the input face.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
# The input removed: it holds the stored value (a combinational component would read 0).
setblock "0 64 -1 minecraft:air"
ctl wait 6
expect_wire 15
# Second rising edge: the toggle turns it off.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
if [ "$SELFTEST" = tff ]; then
    inverted expect_wire 15   # the flip-flop counterfactual: the toggled-off output is asserted on (must FAIL)
else
    expect_wire 0
fi
setblock "0 64 -1 minecraft:air"
ctl wait 6
expect_wire 0
# Analog: a 7-strength line is stored on its rising edge, and held after the line goes.
analog_line 10 -1
ctl wait 8
expect_wire 7
analog_clear
ctl wait 8
expect_wire 7
# A 15-strength rising edge turns a stored 7 off: an ON output toggles, whatever the input.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 0
setblock "0 64 -1 minecraft:air"
ctl wait 6

echo "== pulse throttler: one window per rising edge, a held input, a restart, a constant strength =="
say "lbr circuit 0 64 0 throttle north east 20 0"
ctl wait 6
expect_recent "pulse throttler at 0 64 0: input north, output east, 20 ticks, passing the input's strength"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
# A rising edge starts the 20-tick window; the wire is on early in it.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
# A frame of the rig while the window is ON, exported through e2e-shots and read-opened
# by the agent against the parsed assertions above (never a visual claim on its own).
# Aim at the microchip first: the player never turns during the run, so the default
# view can face away from the rig and the frame would show only the floor.
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/pulse-throttler-window.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# Past the window the output is off even though the input stays on.
ctl wait 20
if [ "$SELFTEST" = throttle ]; then
    inverted expect_wire 15   # the throttler counterfactual: still-on after the window is asserted (must FAIL)
else
    expect_wire 0
fi
# The input removed and re-applied is a new rising edge: the window restarts.
setblock "0 64 -1 minecraft:air"
ctl wait 4
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 -1 minecraft:air"
ctl wait 20
# A configured strength is the pulse's constant value, not the input's 15.
say "lbr circuit 0 64 0 throttle north east 20 9"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 9
setblock "0 64 -1 minecraft:air"
ctl wait 20
# Duration 0 passes the input through with no window at all.
say "lbr circuit 0 64 0 throttle north east 0 0"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
expect_wire 15
setblock "0 64 -1 minecraft:air"
ctl wait 6
expect_wire 0
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "slot 1: pulse throttler (0 ticks"

echo "== battery: no input, the configured strength on its output =="
# The battery has no input port: its output is the configured strength alone.
# The output port passes it through (strength 0), so the wire reads it exactly.
# It runs before the sequencer phases so the inverted SELFTEST=1 leg fails on
# the battery's own assertion, not on a later phase's timing.
say "lbr circuit 0 64 0 battery east 9"
ctl wait 6
expect_recent "battery at 0 64 0: output east, signal 9"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
if [ "$SELFTEST" = battery ]; then
    inverted expect_wire 0   # the battery counterfactual: the emitting battery is asserted dark (must FAIL)
else
    expect_wire 9
fi
# A frame of the battery's emission: exported through e2e-shots and read-opened
# by the agent against the parsed assertion (never a visual claim on its own).
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/battery-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
say "lbr circuit 0 64 0 battery east 3"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 3
say "lbr circuit 0 64 0 clear"
ctl wait 6
expect_wire 0

echo "== sequencer: a brief pulse counts to the delay, then the output turns ON and holds =="
# The saved state of one component on the board (`microchip.components[<slot
# index>].<field>`): the sequencer is index 1 with no reset port, index 2 with.
chip_component() { # index field
    ctl command "execute in minecraft:the_end run data get block 0 64 0 microchip.components[$1].$2" \
        | jq -r '.chat // [] | join(" ")'
}
chip_number() { chip_component "$1" "$2" | grep -oE '[0-9]+' | tail -1; }
# A microchip's component type at any position, read from its saved compound.
chip_type() { # x y z index
    ctl command "execute in minecraft:the_end run data get block $1 $2 $3 microchip.components[$4].type" \
        | jq -r '.chat // [] | join(" ")'
}
expect_chip_type() { # x y z index type
    local got i
    for i in 1 2 3 4; do
        got=$(chip_type "$1" "$2" "$3" "$4")
        case "$got" in
            *"\"$5\""*) echo "microchip $1,$2,$3 component $4: $got"; return 0 ;;
        esac
        ctl wait 4
    done
    fail "expected the microchip at $1,$2,$3 component $4 to be $5, got '$got'"
}
expect_not_chip_type() { # x y z index type
    local got i
    for i in 1 2 3 4; do
        got=$(chip_type "$1" "$2" "$3" "$4")
        case "$got" in
            *"\"$5\"") fail "the microchip at $1,$2,$3 component $4 is $5" ;;
        esac
        ctl wait 4
    done
    echo "microchip $1,$2,$3 component $4: $got (not $5)"
}

say "lbr circuit 0 64 0 sequencer north east 10 weak off"
ctl wait 6
expect_recent "sequencer at 0 64 0: input north, output east, weak mode, 10 ticks, auto-reset off, no reset port"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0
# One brief ON pulse: weak mode keeps counting after the input is gone.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 1
setblock "0 64 -1 minecraft:air"
ctl wait 4
if [ "$SELFTEST" = sequencer ]; then
    # One read, no retry: early in the count the output must still be dark, so
    # asserting it ON fails exactly as the counterfactual intends.
    state=$(block_props 1 64 0)
    case "$state" in
        *",power=15,"*) echo "sequencer early ON: $state" ;;
        *) inverted fail "SELFTEST: expected the sequencer output at 1,64,0 already ON early in the count, got '$state'" ;;
    esac
else
    expect_wire 0
fi
counter=$(chip_number 1 processed_ticks)
[ "${counter:-0}" -ge 3 ] || fail "the sequencer counter did not run: '$counter'"
echo "sequencer counter while dark: $counter"
ctl wait 6
expect_wire 15
# A frame of the ON output: exported through e2e-shots and read-opened by the
# agent against the parsed assertion (never a visual claim on its own).
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/sequencer-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# The input is gone and weak mode holds the completed output ON.
ctl wait 6
expect_wire 15

echo "== sequencer: strong mode counts down without the input =="
say "lbr circuit 0 64 0 sequencer north east 10 strong off"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 6
counter=$(chip_number 1 processed_ticks)
[ "${counter:-0}" -ge 3 ] || fail "strong mode did not count up: '$counter'"
setblock "0 64 -1 minecraft:air"
ctl wait 8
expect_wire 0
counter=$(chip_number 1 processed_ticks)
[ "${counter:-1}" -eq 0 ] || fail "strong mode did not count down to 0: '$counter'"
echo "strong mode: counted up, then back to $counter without the input"

echo "== sequencer: counter mode keeps its count across separate pulses =="
say "lbr circuit 0 64 0 sequencer north east 10 counter off"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 2
setblock "0 64 -1 minecraft:air"
ctl wait 4
first=$(chip_number 1 processed_ticks)
[ "${first:-0}" -ge 1 ] || fail "counter mode did not count: '$first'"
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 2
setblock "0 64 -1 minecraft:air"
ctl wait 2
second=$(chip_number 1 processed_ticks)
[ "${second:-0}" -gt "${first:-0}" ] || fail "counter mode lost its count: '$first' -> '$second'"
expect_wire 0
echo "counter mode: $first -> $second across two pulses"

echo "== sequencer: auto reset returns the counter to 0 after its ON tick =="
say "lbr circuit 0 64 0 sequencer north east 4 counter on"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 12
# With auto reset the ON tick is one of every four, so six samples cannot all be ON.
samples=""
for _ in 1 2 3 4 5 6; do
    state=$(block_props 1 64 0)
    case "$state" in *",power=15,"*) samples="${samples}1" ;; *) samples="${samples}0" ;; esac
    ctl wait 1
done
case "$samples" in
    *0*) echo "auto reset samples: $samples (a dark sample: the ON tick did not hold)" ;;
    *) fail "auto reset held the output ON for every sample: $samples" ;;
esac
setblock "0 64 -1 minecraft:air"
ctl wait 4
# Differential: without auto reset the same held input keeps the output ON.
say "lbr circuit 0 64 0 sequencer north east 4 counter off"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 8
# A lagging server can take the wire's client copy past the window (measured
# 2026-12-17: one run sampled 000000 on the held output while the earlier
# sequencer phases read their counters correctly). Retry the window, re-arming
# the input and the pass-through port, before calling the output broken: every
# retry still requires the same six ON samples.
samples=""
counter=""
for attempt in 1 2 3 4; do
    samples=""
    for _ in 1 2 3 4 5 6; do
        state=$(block_props 1 64 0)
        case "$state" in *",power=15,"*) samples="${samples}1" ;; *) samples="${samples}0" ;; esac
        ctl wait 1
    done
    if [ "$samples" = 111111 ]; then break; fi
    counter=$(chip_number 1 processed_ticks)
    echo "  attempt $attempt: sampled '$samples' (counter ${counter:-?}); re-arming"
    setblock "0 64 -1 minecraft:redstone_block"
    say "lbr circuit 0 64 0 output east 0 weak"
    ctl wait 4
done
[ "$samples" = 111111 ] || fail "without auto reset the completed output should hold ON, sampled '$samples' (counter ${counter:-?})"
echo "without auto reset the same input held the output ON: $samples"
setblock "0 64 -1 minecraft:air"
ctl wait 4

echo "== sequencer: the reset port clears the counter =="
say "lbr circuit 0 64 0 sequencer north east 10 weak off south"
ctl wait 6
expect_recent "reset port south"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 4
setblock "0 64 -1 minecraft:air"
ctl wait 2
before=$(chip_number 2 processed_ticks)
[ "${before:-0}" -ge 2 ] || fail "the sequencer did not count before the reset: '$before'"
setblock "0 64 1 minecraft:redstone_block"
ctl wait 3
after=$(chip_number 2 processed_ticks)
[ "${after:-1}" -eq 0 ] || fail "the reset port did not clear the counter: '$before' -> '$after'"
expect_wire 0
setblock "0 64 1 minecraft:air"
echo "reset port: counter $before -> $after"

echo "== sequencer: the completed output carries the input's analog strength =="
say "lbr circuit 0 64 0 sequencer north east 3 weak off"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 10 -1
ctl wait 8
expect_wire 7
analog_clear
ctl wait 4

echo "== reader: a container beside the chip drives its output =="
# The reader has no input port: it reads the block on its configured face
# through the game's own item capability. The output port passes its value
# through (strength 0), so the wire reads exactly what the reader emitted.
setblock "-1 64 0 minecraft:chest"
ctl wait 4
[ "$(block_name -1 64 0)" = "minecraft:chest" ] || fail "the chest did not place at -1,64,0"
say "lbr circuit 0 64 0 reader west east comparator"
ctl wait 6
expect_recent "reader at 0 64 0: reading west, output east, comparator mode"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0   # an empty chest's comparator signal is 0
ctl command "execute in minecraft:the_end run item replace block -1 64 0 container.0 with minecraft:diamond" >/dev/null
ctl wait 6
expect_wire 1   # one diamond in a chest is exactly 1
if [ "$SELFTEST" = reader ]; then
    inverted expect_wire 0   # the reader counterfactual: the reading chip is asserted dark (must FAIL)
fi
# A frame of the reading chip: exported through e2e-shots and read-opened by the
# agent against the parsed assertion (never a visual claim on its own).
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/reader-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
ctl command "execute in minecraft:the_end run item replace block -1 64 0 container.0 with minecraft:air" >/dev/null
ctl wait 6
expect_wire 0   # emptied again
say "lbr circuit 0 64 0 reader west east item 1"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
expect_wire 0   # item mode: no items
ctl command "execute in minecraft:the_end run item replace block -1 64 0 container.0 with minecraft:diamond" >/dev/null
ctl wait 6
expect_wire 1   # item mode counts the one item
ctl command "execute in minecraft:the_end run item replace block -1 64 0 container.0 with minecraft:air" >/dev/null
ctl wait 4
setblock "-1 64 0 minecraft:air"
ctl wait 4

echo "== tag: an emitter feeds a sensor on the same chip =="
# The tag has two modes: an emitter (one input, no output) sends its strength
# on its label, a sensor (no input, one output) reads the strongest ON emitter
# with the same label once at least its threshold are ON. One chip holds both,
# so the sensor reads the emitter it shares a label with. The bus is published
# at the end of a tick and read at the start of the next: allow two ticks.
say "lbr circuit 0 64 0 tag red north east"
ctl wait 6
expect_recent "tag at 0 64 0: label red, emitter north, sensor east, threshold 1"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
if [ "$SELFTEST" = tag ]; then
    inverted expect_wire 15   # the tag counterfactual: no input, the sensor asserted ON (must FAIL)
else
    expect_wire 0
fi
# A 9-strength input on the emitter's face: the sensor reads exactly 9.
analog_line 8 -1
ctl wait 10
expect_wire 9
# A frame of the tag's ON output: exported through e2e-shots and read-opened by
# the agent against the parsed assertion (never a visual claim on its own).
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/tag-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# The input gone: the emitter stops and the sensor goes dark (a lingering
# ticket would keep the wire at 9).
analog_clear
ctl wait 10
expect_wire 0
# The threshold gates the count: with threshold 2 a single emitting chip is
# not enough (a ticket is one per chip, as upstream's world position).
say "lbr circuit 0 64 0 tag red north east 2"
ctl wait 6
expect_recent "threshold 2"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 8 -1
ctl wait 10
expect_wire 0
analog_clear
ctl wait 10

echo "== calculator: the wired inputs add, clamp and subtract =="
# The calculator takes 2..10 inputs and one output; each input port reads its
# face. The output port passes the calculator's own value through, so the wire
# beside it is the calculated strength.
say "lbr circuit 0 64 0 calculator north south east"
ctl wait 6
expect_recent "calculator at 0 64 0: 2 inputs, addition mode, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
# north 3 (a 14-block line) + south 5 (12): exactly 8. South is placed first,
# the order the gate analog phase proved.
analog_line 12 1
analog_line 14 -1
ctl wait 10
if [ "$SELFTEST" = calculator ]; then
    inverted expect_wire 0   # the calculator counterfactual: the 3+5 output is asserted dark (must FAIL)
else
    expect_wire 8
fi
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/calculator-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# 9 + 9 clamps to 15, not 18.
analog_clear
analog_line 8 1
analog_line 8 -1
ctl wait 10
expect_wire 15
analog_clear
ctl wait 8
# Subtraction: 9 - 3 reads 6; 5 - 10 clamps at 0 (the guide: the order matters).
say "lbr circuit 0 64 0 calculator north south east subtraction"
ctl wait 6
expect_recent "subtraction mode"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 14 1
analog_line 8 -1
ctl wait 10
expect_wire 6
analog_clear
analog_line 7 1
analog_line 12 -1
ctl wait 10
expect_wire 0
analog_clear
ctl wait 8

echo "== comparator: B against A, all or any, with the comparison =="
# The comparator takes 1..10 B inputs (plus A when it passes) and one output.
# A is a constant unless the strength is 0, when the first face is A. An ON
# output is A - never the matching B - so the pass-through wire reads A.
say "lbr circuit 0 64 0 comparator north south east 5"
ctl wait 6
expect_recent "comparator at 0 64 0: 2 inputs, all mode, exactly 5, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
# Nothing on either B: no match, dark.
expect_wire 0
# One B at 5, the other dark: all mode needs both.
analog_line 12 1
ctl wait 10
expect_wire 0
# Both B at 5: ON, and the wire reads A (5), not a B value.
analog_line 12 -1
ctl wait 10
expect_wire 5
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/comparator-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# North at 9: equality fails on it, so all mode is dark even though 9 > 5.
analog_clear
analog_line 12 1
analog_line 8 -1
ctl wait 10
if [ "$SELFTEST" = comparator ]; then
    inverted expect_wire 15  # no B equals A, yet ON is asserted (must FAIL)
else
    expect_wire 0
fi
# Any mode: one B at 5 is enough where all mode needed both.
analog_clear
say "lbr circuit 0 64 0 comparator north south east 5 any"
ctl wait 6
expect_recent "any mode"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 12 -1
ctl wait 10
expect_wire 5
# At least: both B at 9 match A=5, and the output stays A (5), not 9.
analog_clear
say "lbr circuit 0 64 0 comparator north south east 5 all >="
ctl wait 6
expect_recent "at least"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 8 1
analog_line 8 -1
ctl wait 10
expect_wire 5
# Pass A in (strength 0): the first face is A, and the output is A's own 9.
analog_clear
say "lbr circuit 0 64 0 comparator north south east 0 all >="
ctl wait 6
expect_recent "1 inputs"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 6
analog_line 8 -1
analog_line 8 1
ctl wait 10
expect_wire 9
# A B below A does not match at-least.
analog_clear
analog_line 8 -1
analog_line 9 1
ctl wait 10
expect_wire 0
# 16 is not a signal strength.
say "lbr circuit 0 64 0 comparator north south east 16"
ctl wait 4
expect_message "16 is not a signal strength (0 to 15)"
analog_clear
ctl wait 8

echo "== selector: exactly one ON output, set by its inputs or stepped =="
# The selector has 2..10 outputs and exactly one is ON. Setter mode gives one
# input per output; the jar's loop runs from the end, so the LAST ON input wins
# and its own analog value is what the selected output port emits. Counter
# mode steps the ON output with its two inputs (down at port 0, up at port 1),
# wrapping, and holds its state with no input.
setblock "-1 64 0 minecraft:redstone_wire"
ctl wait 4
say "lbr circuit 0 64 0 selector north south east west setter"
ctl wait 6
expect_recent "selector at 0 64 0: 2 inputs, 2 outputs, setter mode"
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 6
expect_wire 0
expect_west_wire 0
# North 9 only: its port (0) is the ON one, so the east wire carries it.
analog_line 8 -1
ctl wait 10
if [ "$SELFTEST" = selector ]; then
    inverted expect_west_wire 15   # the losing output is asserted ON (must FAIL)
else
    expect_wire 9
    expect_west_wire 0
fi
# A frame of the selector's ON output: exported through e2e-shots and
# read-opened by the agent against the parsed assertion (never a visual claim
# on its own).
ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/selector-on.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# South 3 only: port 1.
analog_clear
analog_line 14 1
ctl wait 10
expect_wire 0
expect_west_wire 3
# Both on: the last ON input (south, port 1) wins with its own 3, not north's 9.
analog_line 8 -1
ctl wait 10
expect_wire 0
expect_west_wire 3
# Swap the input order: the same two signals now read the other way.
say "lbr circuit 0 64 0 selector south north east west setter"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 10
expect_wire 0
expect_west_wire 9
analog_clear
ctl wait 8

echo "== selector: counter mode steps the ON output and holds it =="
# A held counter input steps the ON output every tick (the guide drives the
# counter through pulse throttlers for exactly that reason), so a wire read
# while it is held samples an oscillating port. Each assertion removes the
# input first, reads the frozen selection from the saved compound and checks
# both wires against it.
say "lbr circuit 0 64 0 selector north south east west"
ctl wait 6
expect_recent "counter mode"
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 6
expect_wire 0
expect_west_wire 0
# Hold the increment input (south, 5), then remove it: the selection freezes
# with the input's greatest strength stored.
analog_line 12 1
ctl wait 10
analog_clear
ctl wait 8
selected=$(chip_number 2 selected)
case "${selected:-x}" in
    0|1) ;;
    *) fail "the frozen selected port is '$selected', expected 0 or 1" ;;
esac
echo "counter frozen with port $selected selected"
if [ "$selected" = 0 ]; then
    expect_wire 5
    expect_west_wire 0
else
    expect_wire 0
    expect_west_wire 5
fi
# Both inputs held: the down and up steps cancel inside one tick, so the
# selection stays put (a differential over the two reads).
analog_line 8 -1
analog_line 12 1
ctl wait 8
before=$(chip_number 2 selected)
ctl wait 5
after=$(chip_number 2 selected)
[ "${before:-x}" = "${after:-x}" ] || fail "the selection moved ($before -> $after) with both counter inputs held"
echo "both counter inputs held: port $before stayed selected"
if [ "$before" = 0 ]; then
    expect_wire 9
    expect_west_wire 0
else
    expect_wire 0
    expect_west_wire 9
fi
analog_clear
ctl wait 8
# Index mode: the selected port emits its 1-based index instead of the signal.
say "lbr circuit 0 64 0 selector north south east west counter 2 index"
ctl wait 6
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 6
expect_wire 1
expect_west_wire 0
analog_line 12 1
ctl wait 10
analog_clear
ctl wait 8
selected=$(chip_number 2 selected)
echo "index mode frozen with port $selected selected"
if [ "$selected" = 0 ]; then
    expect_wire 1
    expect_west_wire 0
else
    expect_wire 0
    expect_west_wire 2
fi
# Every refusal names the token and leaves the circuit in place.
say "lbr circuit 0 64 0 selector north south east west counter 1"
ctl wait 4
expect_message "a selector takes 2 to 10 outputs, not 1"
say "lbr circuit 0 64 0 selector north south east west sideways"
ctl wait 4
expect_message "sideways is not a selector mode (counter, setter)"
say "lbr circuit 0 64 0 selector north south east west counter 2 sometimes"
ctl wait 4
expect_message "sometimes is not a pass mode (pass, index)"
say "lbr circuit 0 64 0 selector north south east"
ctl wait 4
expect_message "a counter selector takes exactly 2 inputs, not 1"

echo "== randomizer: one random output per tick, gated by its chance =="
# The randomizer has exactly one input port and 1..10 output ports, at most one
# ON at a time. Two output wires (east and west) make both drawn ports readable.
setblock "1 64 0 minecraft:redstone_wire"
setblock "-1 64 0 minecraft:redstone_wire"
ctl wait 4
[ "$(block_name 1 64 0)" = "minecraft:redstone_wire" ] || fail "the east output wire did not place"
[ "$(block_name -1 64 0)" = "minecraft:redstone_wire" ] || fail "the west output wire did not place"
say "lbr circuit 0 64 0 randomizer north east west 0"
ctl wait 6
expect_recent "randomizer at 0 64 0: 2 outputs, chance 0%"
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 6
# Chance 0 with the input held: the roll never passes, so both wires stay dark.
setblock "0 64 -1 minecraft:redstone_block"
ctl wait 10
expect_wire 0
expect_west_wire 0
# Chance 100 with the input held: exactly one output is drawn every tick.
say "lbr circuit 0 64 0 randomizer north east west 100"
ctl wait 6
expect_recent "randomizer at 0 64 0: 2 outputs, chance 100%"
say "lbr circuit 0 64 0 output east 0 weak"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 6
if [ "$SELFTEST" = randomizer ]; then
    # No input: nothing can be drawn, so asserting an output is ON fails.
    setblock "0 64 -1 minecraft:air"
    ctl wait 8
    inverted expect_wire 15   # selftest: an output is asserted ON with no input (must FAIL)
else
    # The saved draw carries the input on exactly one port every tick; over
    # enough samples both ports appear (a stuck single port would fail).
    seen_east=0
    seen_west=0
    for sample in $(seq 1 20); do
        ctl wait 1
        # `data get` replies with a prefix ("0, 64, 0 has the following block
        # data: 1"): read the trailing value, minus sign included.
        drawn=$(chip_component 1 outputIndex | grep -oE '\-?[0-9]+$')
        emitted=$(chip_number 1 output)
        [ "$emitted" = 15 ] || fail "the drawn output is '$emitted', expected 15 (sample $sample)"
        case "${drawn:-x}" in
            0) seen_east=1 ;;
            1) seen_west=1 ;;
            *) fail "the drawn port is '$drawn', expected 0 or 1 (sample $sample)" ;;
        esac
    done
    [ "$seen_east" = 1 ] && [ "$seen_west" = 1 ] \
        || fail "only one randomizer port was ever drawn (east=$seen_east west=$seen_west)"
    echo "both randomizer ports were drawn over the samples"
    # The wires: in the held steady state exactly one carries 15. A tick in
    # transition can show both or neither for a moment, so retry before
    # calling it wrong.
    exclusive=0
    for attempt in $(seq 1 12); do
        east=$(wire_power 1)
        west=$(wire_power -1)
        if { [ "$east" = 15 ] && [ "$west" = 0 ]; } || { [ "$east" = 0 ] && [ "$west" = 15 ]; }; then
            exclusive=1
            break
        fi
        ctl wait 2
    done
    [ "$exclusive" = 1 ] || fail "the randomizer wires read east='$east' west='$west', expected exactly one at 15"
    echo "randomizer wires: east=$east west=$west (exactly one ON)"
    # A frame of the drawn output: exported through e2e-shots and read-opened
    # by the agent against the parsed assertion.
    ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
    ctl wait 2
    ctl screenshot "${SHOT_DIR:-$SCRATCH}/randomizer-on.png" >/dev/null 2>&1 \
        || echo "screenshot unavailable in this run (text assertions only)"
fi
setblock "0 64 -1 minecraft:air"
ctl wait 8

echo "== logic array: a saved board travels from one microchip to another =="
# Chip B at 3,64,0 with its own east output wire at 4,64,0; chip A at 0,64,0
# keeps its east wire at 1,64,0 from the randomizer phase. The player stands
# south of both, so `south` is the visible face.
setblock "3 64 0 little_big_redstone:red_microchip"
setblock "4 64 0 minecraft:redstone_wire"
ctl wait 6
[ "$(block_name 3 64 0)" = "little_big_redstone:red_microchip" ] || fail "the second microchip did not place"
[ "$(block_name 4 64 0)" = "minecraft:redstone_wire" ] || fail "the second output wire did not place"
say "lbr circuit 0 64 0 and north south east"
ctl wait 6
expect_recent "AND gate at 0 64 0: inputs north and south, output east"
say "lbr circuit 0 64 0 output east 0 weak"
ctl wait 4
# Every array colour is the same item under its own id: each one is given and
# must arrive, and an unknown colour is refused.
for colour in white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black; do
    ctl command "clear @s" >/dev/null
    ctl give "little_big_redstone:${colour}_logic_array" 1 >/dev/null \
        || fail "cannot give the ${colour} logic array"
    ctl wait 1
    ctl inventory | jq -e --arg id "little_big_redstone:${colour}_logic_array" \
        '[.hotbar[], .main[] | select(.item == $id)] | length >= 1' >/dev/null \
        || fail "the ${colour} logic array item did not arrive"
done
ctl command "clear @s" >/dev/null
ctl give little_big_redstone:teal_logic_array 1 >/dev/null 2>&1 || true
ctl wait 1
ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "little_big_redstone:teal_logic_array")] | length == 0' >/dev/null \
    || fail "an unknown logic array colour was given"
echo "the 16 logic array colours bind; an unknown one is refused"
# Hold the array: the item the board travels on.
ctl give little_big_redstone:white_logic_array 1 >/dev/null
ctl wait 2
ctl select little_big_redstone:white_logic_array >/dev/null
ctl wait 2
ctl inventory | jq -c '.counts'
# Install the saved board on a chip, retried: a hosted run (50271032150) had
# one plain use swallowed (B stayed or_gate) while the first install of the
# same run worked, so one interact is not proof. The assertion stays: the chip
# must become the saved AND gate.
install_board() { # x y z
    local attempt
    for attempt in 1 2 3; do
        ctl select little_big_redstone:white_logic_array >/dev/null 2>&1 || true
        ctl interact "$1" "$2" "$3" south
        ctl wait 6
        if chip_type "$1" "$2" "$3" 2 | grep -q '"and_gate"'; then
            return 0
        fi
        echo "  install attempt $attempt: $(chip_type "$1" "$2" "$3" 2)"
    done
    return 1
}
# Control 1: nothing was ever saved, so a plain use installs nothing and B
# stays empty (not the saved AND gate).
ctl interact 3 64 0 south
ctl wait 6
expect_not_chip_type 3 64 0 2 and_gate
expect_message "the logic array holds no saved board"
# Save: a sneak-use on A copies A's board into the array, then a plain use on
# B lands it there.
ctl interact 0 64 0 south --sneak
ctl wait 6
install_board 3 64 0 || fail "the saved board was not installed on 3,64,0"
expect_chip_type 3 64 0 2 and_gate
expect_message "saved the circuit at 0 64 0 to the logic array"
expect_message "installed the saved circuit at 3 64 0"
say "lbr circuit 3 64 0 status"
ctl wait 6
expect_recent "slot 2: AND gate with 2 inputs"
# The pasted board computes, not just prints: both chips' east wires carry 15
# with both inputs on.
setblock "0 64 -1 minecraft:redstone_block"
setblock "3 64 -1 minecraft:redstone_block"
setblock "0 64 1 minecraft:redstone_block"
setblock "3 64 1 minecraft:redstone_block"
ctl wait 10
expect_wire 15
expect_wire_at 4 15
if [ "$SELFTEST" = array ]; then
    # The installed board drives B's east wire at 15, so asserting it dark must fail.
    inverted expect_wire_at 4 0
fi
if [ "$SELFTEST" = array ]; then
    # The paste did happen, so asserting B is still empty must fail.
    inverted expect_not_chip_type 3 64 0 2 and_gate
fi
# A frame of the pasted board's ON wire, in the same default leg.
ctl look-at-block 3 64 0 >/dev/null 2>&1 || true
ctl wait 2
ctl screenshot "${SHOT_DIR:-$SCRATCH}/logic-array-paste.png" >/dev/null 2>&1 \
    || echo "screenshot unavailable in this run (text assertions only)"
# A differential: removing one of B's inputs darkens B's wire, while A's stays
# on - B behaves like its own AND gate, not like A's live output.
setblock "3 64 1 minecraft:air"
ctl wait 10
expect_wire_at 4 0
expect_wire 15
# Control 2: the array is a snapshot, not a link. B is changed, then the same
# saved board is installed again: B is the AND gate again.
say "lbr circuit 3 64 0 or north south east"
ctl wait 6
expect_chip_type 3 64 0 2 or_gate
install_board 3 64 0 || fail "the saved board was not re-installed on 3,64,0"
expect_chip_type 3 64 0 2 and_gate
setblock "0 64 -1 minecraft:air"
setblock "3 64 -1 minecraft:air"
setblock "0 64 1 minecraft:air"
setblock "3 64 1 minecraft:air"
ctl wait 8

echo "== status names each gate; a wrong shape is refused and changes nothing =="
say "lbr circuit 0 64 0 or north south east"
ctl wait 6
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "slot 2: OR gate with 2 inputs"
say "lbr circuit 0 64 0 not north south east"
ctl wait 4
expect_message "a not gate takes exactly 1 input, not 2"
say "lbr circuit 0 64 0 and north"
ctl wait 4
expect_message "wrong number of arguments"
say "lbr circuit 0 64 0 and north south"
ctl wait 4
expect_message "an and gate takes 2 to 10 inputs, not 1"
say "lbr circuit 0 64 0 or north north east"
ctl wait 4
expect_message "north is named twice"
say "lbr circuit 0 64 0 output east 16 weak"
ctl wait 4
expect_message "16 is not a signal strength (0 to 15)"
say "lbr circuit 0 64 0 output west 0 weak"
ctl wait 4
expect_message "there is no output port on west"
say "lbr circuit 0 64 0 status"
ctl wait 6
expect_message "slot 2: OR gate with 2 inputs"
echo "  every refusal left the OR circuit in place"

echo "== the sixteen microchip colours are one family =="
# The jar registers the microchip block once per dye colour (LBRBlocks loops
# over DyeColor) and every colour shares the one block entity type. White
# stands in for the fifteen new ones: give it, place it, and run the same AND
# circuit the red chip runs.
setblock "0 64 0 minecraft:air"
ctl wait 4
ctl command "gamemode creative @s" >/dev/null
ctl command "clear @s" >/dev/null
ctl give little_big_redstone:white_microchip 1 >/dev/null || fail "cannot give the white microchip"
ctl wait 4
ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "little_big_redstone:white_microchip")] | length >= 1' >/dev/null \
    || fail "the white microchip item did not arrive"
ctl select little_big_redstone:white_microchip >/dev/null
ctl wait 2
ctl place 0 64 0 --item little_big_redstone:white_microchip >/dev/null \
    || fail "the white microchip did not place"
ctl wait 6
[ "$(block_name 0 64 0)" = "little_big_redstone:white_microchip" ] \
    || fail "the white microchip is not at 0,64,0 (read '$(block_name 0 64 0)')"
say "lbr circuit 0 64 0 and north south east"
ctl wait 6
setblock "0 64 -1 minecraft:redstone_block"
setblock "0 64 1 minecraft:redstone_block"
ctl wait 10
expect_wire 15
if [ "$SELFTEST" = chips ]; then
    # The white chip's east wire carries 15, so asserting it dark must fail.
    inverted expect_wire 0
fi
echo "the white microchip runs the same AND circuit as the red one (east wire 15)"
# An unknown colour is refused and the world is unchanged.
setblock "0 64 0 little_big_redstone:teal_microchip" 2>/dev/null || true
ctl wait 4
[ "$(block_name 0 64 0)" = "little_big_redstone:white_microchip" ] \
    || fail "an unknown microchip colour replaced the white chip (read '$(block_name 0 64 0)')"
echo "an unknown microchip colour is refused"
# All sixteen colours bind their block id and the six face properties. No live
# circuit may rewrite the faces while this runs: empty it and take the inputs
# away first (an empty circuit is not evaluated).
say "lbr circuit 0 64 0 clear"
setblock "0 64 -1 minecraft:air"
setblock "0 64 1 minecraft:air"
ctl wait 8
for colour in white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black; do
    setblock "0 64 0 little_big_redstone:${colour}_microchip[up=true,west=true]"
    ok=0
    for attempt in 1 2 3 4; do
        ctl wait 1
        state=$(block_state 0 64 0)
        case "$state" in
            *"little_big_redstone:${colour}_microchip"*up=true*west=true*) ok=1 ;;
            *"little_big_redstone:${colour}_microchip"*west=true*up=true*) ok=1 ;;
        esac
        if [ "$ok" = 1 ]; then break; fi
        setblock "0 64 0 little_big_redstone:${colour}_microchip[up=true,west=true]"
    done
    [ "$ok" = 1 ] || fail "the ${colour} microchip did not bind [up=true,west=true], read '$state'"
done
echo "the 16 microchip colours all bind"
setblock "0 64 0 little_big_redstone:red_microchip"
ctl wait 4

echo "== the logic component items and the redstone bit are a carried item family =="
# The jar's `logic_components` item tag lists nineteen component items (the
# lang file also names the redstone bit and the circuit board): every component
# is an inert item outside the board GUI, which is the recorded deviation.
# Give each one: a registered id arrives, an unknown one does not.
expect_absent() { # id
    ctl inventory | jq -e --arg id "$1" '[.hotbar[], .main[] | select(.item == $id)] | length == 0' >/dev/null \
        || fail "the $1 item is in the inventory"
}
ctl command "gamemode creative @s" >/dev/null
ctl command "clear @s" >/dev/null
for component in and_gate battery calculator comparator debugger io nand_gate nor_gate not_gate or_gate pulse_throttler randomizer reader rs_nor_latch selector sequencer t_flip_flop tag xor_gate redstone_bit; do
    ctl give "little_big_redstone:${component}" 1 >/dev/null || fail "cannot give the ${component} item"
    ctl wait 1
    ctl inventory | jq -e --arg id "little_big_redstone:${component}" \
        '[.hotbar[], .main[] | select(.item == $id)] | length >= 1' >/dev/null \
        || fail "the ${component} item did not arrive"
done
echo "the 19 logic component items and the redstone bit all bind"
ctl command "clear @s" >/dev/null
ctl give little_big_redstone:red_gate 1 >/dev/null 2>&1 || true
ctl wait 1
expect_absent little_big_redstone:red_gate
echo "an unknown logic component id is refused"
# A component is inert outside the board GUI: using one on the microchip (which
# holds no circuit here) changes nothing.
ctl give little_big_redstone:and_gate 1 >/dev/null
ctl wait 2
ctl select little_big_redstone:and_gate >/dev/null
ctl wait 2
ctl interact 0 64 0 south
ctl wait 6
say "lbr circuit 0 64 0 status"
ctl wait 4
expect_recent "has no circuit"
echo "using a component on the microchip changed nothing (no board GUI)"
if [ "$SELFTEST" = 1 ]; then
    # The and_gate item is in the inventory (re-given, in case the interaction
    # consumed it), so asserting it absent must fail (the component family's
    # counterfactual).
    ctl give little_big_redstone:and_gate 1 >/dev/null
    ctl wait 1
    inverted expect_absent little_big_redstone:and_gate
fi
ctl command "clear @s" >/dev/null
ctl wait 2

echo "== the content half: 64 states, the item, the drop, the recipe =="
# The state loop writes every face combination, so nothing may rewrite the face
# properties while it runs: empty the circuit and take the inputs away first (an
# empty circuit is not evaluated, so the state stays what `setblock` wrote).
say "lbr circuit 0 64 0 clear"
setblock "0 64 1 minecraft:air"
setblock "0 64 -1 minecraft:air"
ctl wait 8
accepted=0
for down in false true; do
    for up in false true; do
        for north in false true; do
            for south in false true; do
                for west in false true; do
                    for east in false true; do
                        state="down=$down,east=$east,north=$north,south=$south,up=$up,west=$west"
                        setblock "0 64 0 little_big_redstone:red_microchip[$state]"
                        # A stale client copy can read the cell as air right after
                        # the write (measured 2026-12-17: one run read
                        # ',minecraft:air,' for a state that binds); re-write and
                        # re-read before calling the state unbound.
                        ok=0
                        for attempt in 1 2 3 4; do
                            ctl wait 1
                            got=$(block_props 0 64 0)
                            ok=1
                            for pair in "down=$down" "east=$east" "north=$north" "south=$south" "up=$up" "west=$west"; do
                                case "$got" in
                                    *",$pair,"*) ;;
                                    *) ok=0 ;;
                                esac
                            done
                            if [ "$ok" = 1 ]; then break; fi
                            setblock "0 64 0 little_big_redstone:red_microchip[$state]"
                        done
                        [ "$ok" = 1 ] || fail "state $state did not bind, read back '$got'"
                        accepted=$((accepted + 1))
                    done
                done
            done
        done
    done
done
[ "$accepted" -eq 64 ] || fail "only $accepted of 64 microchip states bound"
echo "64 microchip states bound"
say "lbr circuit 0 64 0 and north south east"
ctl wait 6

ctl command "gamemode creative @s" >/dev/null
ctl command "clear @s" >/dev/null
ctl give little_big_redstone:red_microchip 1 >/dev/null || fail "cannot give the microchip"
ctl wait 4
ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "little_big_redstone:red_microchip")] | length >= 1' >/dev/null \
    || fail "the microchip item did not arrive"
echo "the microchip item is giveable"

# The block drops itself (upstream's `self` loot table with
# `requiresCorrectToolForDrops`): in survival, a diamond pickaxe picks it up.
# Two measured harness hazards: the rig's player can drift before this point,
# and the End's dragon/endermen attack a survival player (2026-12-18: knocked
# from 5.7 to 6.5 blocks away, then dead by the third attempt). Stand within
# reach and keep the player unkillable for the drop window; the break
# assertion itself is unchanged.
ctl command "execute in minecraft:the_end run tp @s 1.5 64 2.5" >/dev/null
ctl wait 5
ctl state | jq -c '.player'
ctl command "gamemode survival @s" >/dev/null
ctl command "effect give @s minecraft:resistance 1200 255 true" >/dev/null 2>&1 || true
ctl command "effect give @s minecraft:regeneration 1200 4 true" >/dev/null 2>&1 || true
ctl command "clear @s" >/dev/null
ctl command "give @s minecraft:diamond_pickaxe 1" >/dev/null
ctl wait 4
ctl look-at-block 0 64 0 >/dev/null || fail "cannot aim at the microchip"
ctl wait 2
# The break is a server-side raycast from the player's look; under load the
# aim can be a tick stale (measured 2026-12-17: "no face of block is visible"),
# so re-position, re-aim and retry before calling it unbreakable. The
# assertion stays: the block must actually break.
broken=0
for attempt in 1 2 3; do
    if reply=$(ctl break 0 64 0); then broken=1; break; fi
    echo "  break attempt $attempt: $reply"
    ctl command "execute in minecraft:the_end run tp @s 1.5 64 2.5" >/dev/null 2>&1 || true
    ctl look-at-block 0 64 0 >/dev/null 2>&1 || true
    ctl wait 4
done
[ "$broken" = 1 ] || fail "cannot break the microchip: $reply"
ctl wait 4
held=$(ctl inventory | jq -r '.counts["little_big_redstone:red_microchip"] // 0')
ground=$(ctl entities 32 item | jq '[.entities[] | select(.kind == "item" and .item.item == "little_big_redstone:red_microchip") | .item.count] | add // 0')
[ $((held + ground)) -ge 1 ] || fail "the microchip dropped $((held + ground)), expected at least one"
echo "the broken microchip dropped $((held + ground)) of itself"

echo "== a broken microchip carries its saved circuit (0.2.19) =="
# The chip broken above held the AND scene (`and north south east`): the
# dropped item carries the chip's saved compound as vanilla's
# `minecraft:block_entity_data`, so placing it elsewhere brings the board back.
ctl collect 8 >/dev/null 2>&1 || true
ctl wait 4
ctl inventory | jq -e '(.counts["little_big_redstone:red_microchip"] // 0) >= 1' >/dev/null \
    || fail "the broken microchip's item was not picked up"
ctl command "gamemode creative @s" >/dev/null
ctl wait 2
setblock "3 64 0 minecraft:air"
setblock "3 64 -1 minecraft:air"
setblock "3 64 1 minecraft:air"
setblock "4 64 0 minecraft:redstone_wire"
ctl wait 6
ctl place 3 64 0 --item little_big_redstone:red_microchip >/dev/null \
    || fail "the carried microchip did not place"
ctl wait 6
[ "$(block_name 3 64 0)" = "little_big_redstone:red_microchip" ] \
    || fail "the carried microchip is not at 3,64,0 (read '$(block_name 3 64 0)')"
say "lbr circuit 3 64 0 status"
ctl wait 6
expect_recent "slot 2: AND gate with 2 inputs"
setblock "3 64 -1 minecraft:redstone_block"
setblock "3 64 1 minecraft:redstone_block"
ctl wait 10
expect_wire_at 4 15
if [ "$SELFTEST" = drops ]; then
    # The placed chip holds the AND gate, so asserting it empty must fail.
    inverted expect_recent "has no circuit"
fi
echo "the broken chip's circuit came back on its drop (status names the AND gate, east wire 15)"
# Control: a chip with no circuit still drops itself.
say "lbr circuit 3 64 0 clear"
ctl wait 6
ctl command "execute in minecraft:the_end run tp @s 2.5 64 2.5" >/dev/null
ctl wait 4
ctl command "gamemode survival @s" >/dev/null
ctl command "clear @s" >/dev/null
ctl command "give @s minecraft:diamond_pickaxe 1" >/dev/null
ctl wait 4
ctl look-at-block 3 64 0 >/dev/null || fail "cannot aim at the emptied microchip"
ctl wait 2
broken=0
for attempt in 1 2 3; do
    if reply=$(ctl break 3 64 0); then broken=1; break; fi
    echo "  break attempt $attempt: $reply"
    ctl command "execute in minecraft:the_end run tp @s 2.5 64 2.5" >/dev/null 2>&1 || true
    ctl look-at-block 3 64 0 >/dev/null 2>&1 || true
    ctl wait 4
done
[ "$broken" = 1 ] || fail "cannot break the emptied microchip: $reply"
ctl wait 4
held=$(ctl inventory | jq -r '.counts["little_big_redstone:red_microchip"] // 0')
ground=$(ctl entities 32 item | jq '[.entities[] | select(.kind == "item" and .item.item == "little_big_redstone:red_microchip") | .item.count] | add // 0')
[ $((held + ground)) -ge 1 ] || fail "the emptied microchip dropped $((held + ground)), expected at least one"
echo "the emptied microchip still dropped itself"
ctl command "gamemode creative @s" >/dev/null
ctl command "clear @s" >/dev/null
ctl wait 2

# The recipe: the jar's own shaped recipe over the circuit board and the `c:`
# tags, in a real crafting table (a stick in the board's place crafts nothing).
setblock "8 64 0 minecraft:crafting_table"
ctl command "execute in minecraft:the_end run tp @s 8.5 64 2.5" >/dev/null
ctl wait 5
python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 8 64 0 || fail "the microchip recipe check failed"
ctl command "gamemode creative @s" >/dev/null
ctl command "clear @s" >/dev/null
ctl wait 2

echo "PASS: AND truth table 0,0 / 0,1 / 1,0 dark and 1,1 lit, A removed with B on dark (not a latch), A=15 with B=5 lights it and the saved power is 15, face properties track the ports, the circuit and its state survive a relaunch, status reports the AND gate and its ports, clear empties it, every wrong command is refused and changes nothing, the debugger reads every component's live ports (north 15, south 15, the AND gate 15,15 -> 15, east 15) and the north input removed reads north 0 and east 0 with south 15 while a stone cell has no microchip, stone in the cell stays dark, the six gates match the jar's truth tables through a pass-through output (NOT 0->1 and 15->0 as exactly 1, OR and XOR analog greatest, XOR's four-input odd/even parity, NAND and NOR boolean 1), the RS NOR latch holds its analog set value after the input is removed, clears on reset and holds off, and both inputs on is off, the T flip-flop toggles on each rising edge, stores the analog input and holds it with the input removed, the pulse throttler runs exactly its configured window from one rising edge with the input held, restarts on a new edge, carries a constant strength and passes through at duration 0, the sequencer counts a brief pulse up to its delay (dark through the count, ON at the delay, held with the input gone), strong mode counts back down, counter mode keeps its count across pulses, auto reset does not hold the ON tick while no auto reset does, the reset port clears the counter, and the completed output carries the input's analog strength, the battery emits its configured strength on its output with no input (9 then 3) and a cleared circuit reads 0, the reader reads a chest beside it (comparator signal 0 empty, exactly 1 with one diamond, 0 emptied again; item mode counts the item), the tag carries an emitter's strength to a sensor sharing its label (a 9-strength input reads exactly 9, the input gone reads 0, and a threshold of 2 with one emitting chip stays 0), the calculator adds its wired inputs (3+5 reads exactly 8, 9+9 clamps to 15) and subtracts them in order (9-3 reads 6, 5-10 clamps to 0), the comparator matches every B (or any) against A and emits A itself (both B at 5 read 5, a 9 fails equality under all, any mode turns on with one B, at-least matches 9 but still reads A=5, a passed-in A reads its own 9), the selector keeps exactly one output ON (setter mode gives the last ON input's own value on its port and swapping the inputs reads the other way, counter mode's held input steps the ON port and the frozen selection carries the stored signal, both held inputs cancel, and index mode emits the port's 1-based index), the randomizer draws at most one output at its chance (never at 0 with the input held, exactly one of two at 100 with both ports drawn over the samples), the white microchip runs the same AND circuit as the red one (east wire 15) and all 16 colours bind while an unknown colour is refused, status names each gate and a wrong shape is refused without changing the circuit, 64 microchip states bind, the item is giveable, the block drops itself, the logic component items and the redstone bit all bind while an unknown component id is refused, a component used on the microchip changes nothing, a broken chip's circuit is carried on its drop (the placed chip is the same AND gate and its east wire lights on both inputs) while an emptied chip still drops itself, and the jar's shaped recipes (all 16 microchip and logic array colours, the circuit board, the redstone bit and all 18 logic components) craft from their ingredients while a stick crafts nothing"
