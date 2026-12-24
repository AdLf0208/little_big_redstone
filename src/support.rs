//! Game glue for the microchip: the block entity that holds the circuit, the per-face redstone
//! answers, the level-tick evaluation and the `/lbr` configuration surface.
//!
//! Upstream ticks the microchip's block entity every server tick (`MicrochipBlockEntity.tick`),
//! evaluates its components in traversal order and writes the six face properties plus targeted
//! neighbour updates when a signal changed. A write inside a block entity's own tick does not
//! survive at this pin, so the work is split: `block_entity_tick` only registers the position for
//! the tick, and `level_tick_post` reads the circuit, evaluates it and writes the compound, the
//! face properties and the neighbour notifications where the level is in place.
//!
//! Two facts of the SDK shape the glue:
//!
//! * `block_signal` is asked from inside the level's update and may not read the world, and a
//!   `&dyn LevelHost` cannot hand out a block-entity handle, so the per-face power a microchip
//!   emits is kept in this module's registry (filled from the saved compound in
//!   `block_entity_tick`, and from the evaluation's result) instead of being read back from the
//!   block entity as the retired bundle did.
//! * `LevelRef::signal` reads what a block gives its neighbour in one direction, so an input port
//!   now sees the game's own `getSignal` answer — another mod's `block_signal` included. The
//!   retired bundle rebuilt that answer from the neighbour's public state.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use mod_api::{
    AnalogOutputEvent, BlockDropsEvent, BlockEntityEvent, BlockEntityPart, BlockEntitySubmitEvent,
    BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent, BlockEntityUpdateTagEvent,
    BlockPart, BlockSignalEvent, ClientHost, Command, CommandArgument, CommandArgumentValue,
    CommandInvocation, Compound, CrosshairTarget, CubeFace, Direction, Flow, Hand,
    HasAnalogOutputEvent, Host, HostBlockStates, HostSide, HostTransaction, ITEMS, Identifier,
    InteractionResult, IsSignalSourceEvent, ItemKey, ItemPart, ItemPlace, ItemResource, ItemStack,
    LevelHost, LevelRef, LevelSide, MenuClickedEvent, MenuRef, MenuReplace, NeighbourUpdate,
    Registrar, RunModCommandEvent, ServerHost, Tag, Text, UseOnEvent, UseWithoutItemEvent,
    WorldLifecycleEvent,
};

use crate::runtime::{
    AccumulationMode, Battery, Calculator, CalculatorMode, Circuit, Command as Action,
    CommandError, Comparator, Comparison, Component, ComponentKind, ContainerRead, CursorHold,
    FACE_COUNT, Face, FaceMark, FillThreshold, Gate, GateKind, IoConfig, ItemCost, Live,
    NOTE_BOARD_ROWS, NOTE_BOARD_SLOTS, NoteClick, NoteColor, Port, PowerType, PulseThrottler,
    Randomizer, Reader, ReaderMode, Rolls, Selector, SelectorMode, Sequencer, SequencerMode,
    SlotFill, StickyNote, TagConfig, TagMode, TagTable, Wire, WorldReads, check_layout,
    crouch_highlight, face_marks, install_plan, microchip_title, note_board_cell, note_click,
    parse_battery_tokens, parse_calculator_tokens, parse_comparator_tokens,
    parse_randomizer_tokens, parse_reader_tokens, parse_selector_tokens, parse_sequencer_tokens,
    parse_tag_tokens, parse_throttler_tokens,
};

/// The microchip blocks this port carries: upstream registers one block per dye colour
/// (`LBRBlocks` loops over `DyeColor`), and all of them share one block entity type.
pub const MICROCHIPS: [&str; 16] = [
    "little_big_redstone:white_microchip",
    "little_big_redstone:orange_microchip",
    "little_big_redstone:magenta_microchip",
    "little_big_redstone:light_blue_microchip",
    "little_big_redstone:yellow_microchip",
    "little_big_redstone:lime_microchip",
    "little_big_redstone:pink_microchip",
    "little_big_redstone:gray_microchip",
    "little_big_redstone:light_gray_microchip",
    "little_big_redstone:cyan_microchip",
    "little_big_redstone:purple_microchip",
    "little_big_redstone:blue_microchip",
    "little_big_redstone:brown_microchip",
    "little_big_redstone:green_microchip",
    "little_big_redstone:red_microchip",
    "little_big_redstone:black_microchip",
];
/// The block entity type, in this mod's own namespace. Upstream calls it `microchip`; the port
/// keeps the id its published versions saved under, so a world's chips keep their circuits.
const BLOCK_ENTITY_TYPE: &str = "red_microchip";
/// The logic array items that carry a saved board between microchips: upstream registers
/// one per dye colour (`LBRItems` loops over `DyeColor`), and every colour is the same item
/// under its own id.
pub const LOGIC_ARRAYS: [&str; 16] = [
    "little_big_redstone:white_logic_array",
    "little_big_redstone:orange_logic_array",
    "little_big_redstone:magenta_logic_array",
    "little_big_redstone:light_blue_logic_array",
    "little_big_redstone:yellow_logic_array",
    "little_big_redstone:lime_logic_array",
    "little_big_redstone:pink_logic_array",
    "little_big_redstone:gray_logic_array",
    "little_big_redstone:light_gray_logic_array",
    "little_big_redstone:cyan_logic_array",
    "little_big_redstone:purple_logic_array",
    "little_big_redstone:blue_logic_array",
    "little_big_redstone:brown_logic_array",
    "little_big_redstone:green_logic_array",
    "little_big_redstone:red_logic_array",
    "little_big_redstone:black_logic_array",
];
/// The floppy disk items: upstream registers one per dye colour too
/// (`FloppyDiskItem`), every colour the same item under its own id. A floppy
/// disk stores a chip's program and installs it on another chip, charging the
/// logic components and redstone bits the program is made of.
pub const FLOPPY_DISKS: [&str; 16] = [
    "little_big_redstone:white_floppy_disk",
    "little_big_redstone:orange_floppy_disk",
    "little_big_redstone:magenta_floppy_disk",
    "little_big_redstone:light_blue_floppy_disk",
    "little_big_redstone:yellow_floppy_disk",
    "little_big_redstone:lime_floppy_disk",
    "little_big_redstone:pink_floppy_disk",
    "little_big_redstone:gray_floppy_disk",
    "little_big_redstone:light_gray_floppy_disk",
    "little_big_redstone:cyan_floppy_disk",
    "little_big_redstone:purple_floppy_disk",
    "little_big_redstone:blue_floppy_disk",
    "little_big_redstone:brown_floppy_disk",
    "little_big_redstone:green_floppy_disk",
    "little_big_redstone:red_floppy_disk",
    "little_big_redstone:black_floppy_disk",
];
/// The logic component items this port carries: the jar's own `logic_components` item tag
/// (`LBRItems` registers one item per component). Outside the board GUI they are inert, exactly
/// as upstream - the port has no use-on behaviour for them.
pub const LOGIC_COMPONENTS: [&str; 19] = [
    "little_big_redstone:and_gate",
    "little_big_redstone:battery",
    "little_big_redstone:calculator",
    "little_big_redstone:comparator",
    "little_big_redstone:debugger",
    "little_big_redstone:io",
    "little_big_redstone:nand_gate",
    "little_big_redstone:nor_gate",
    "little_big_redstone:not_gate",
    "little_big_redstone:or_gate",
    "little_big_redstone:pulse_throttler",
    "little_big_redstone:randomizer",
    "little_big_redstone:reader",
    "little_big_redstone:rs_nor_latch",
    "little_big_redstone:selector",
    "little_big_redstone:sequencer",
    "little_big_redstone:t_flip_flop",
    "little_big_redstone:tag",
    "little_big_redstone:xor_gate",
];
/// The redstone bit: the ingredient every component recipe names (and the array's inventory
/// content upstream).
pub const REDSTONE_BIT: &str = "little_big_redstone:redstone_bit";
/// The compound holding the circuit, as upstream's `MicrochipBlockEntity` does.
const CIRCUIT_TAG: &str = "microchip";
/// The `minecraft:custom_data` key a logic array's saved board lives under.
const ARRAY_TAG: &str = "little_big_redstone:logic_array";
/// The `minecraft:custom_data` key a floppy disk's saved program lives under
/// (upstream's `LBRComponents.FLOPPY_DISK`).
const FLOPPY_TAG: &str = "little_big_redstone:floppy_disk";
/// The last emitted power per face (upstream keeps it in its redstone awareness; the port caches
/// it in the saved compound so `block_signal` is a read, not an evaluation).
const POWER_TAG: &str = "power";
/// Whether each face's output port is strong (upstream's `outputStrongSides`).
const STRONG_TAG: &str = "strong";
/// The circuit format's version, so a later slice can migrate.
const FORMAT_VERSION: i32 = 1;
/// The overlay sprites on a port face: the jar's `signal_on_overlay` and
/// `signal_off_overlay` textures, which its model loader draws over the chip's
/// `base` texture (`MicrochipUnbakedModel` reads them as materials).
const SIGNAL_ON: &str = "little_big_redstone:block/microchip/signal_on_overlay";
const SIGNAL_OFF: &str = "little_big_redstone:block/microchip/signal_off_overlay";
/// The block entity type's registered id (`BLOCK_ENTITY_TYPE` in this mod's namespace): the `id`
/// a dropped chip's `minecraft:block_entity_data` payload names, so placement loads it back into
/// the chip it is placed as (`TypedEntityData.loadInto` only loads data whose `id` matches).
const BLOCK_ENTITY_TYPE_ID: &str = "little_big_redstone:red_microchip";
/// The vanilla component carrying a block entity's saved data on its item
/// (`BlockEntity.applyComponentsFromItemStack`).
const BLOCK_ENTITY_DATA: &str = "minecraft:block_entity_data";
/// The command roots the port answers; `runtime::parse_command` owns the same pair.
const ROOTS: [&str; 2] = ["lbr", "little_big_redstone"];

/// What one microchip emits, by [`Face::index`]: the power and whether the output is strong.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Power {
    power: [u8; FACE_COUNT],
    strong: [bool; FACE_COUNT],
}

/// This tick's registered microchips, and the last power each one emits.
#[derive(Default)]
struct Registry {
    /// The level whose block entities registered; a different one starts a new table.
    level: Option<LevelRef>,
    /// Positions to evaluate at the end of this tick.
    chips: BTreeSet<[i32; 3]>,
    /// The last answer of every microchip, by position, for `block_signal`.
    power: BTreeMap<[i32; 3], Power>,
    /// The note-board menus this mod opened, by player and window: the chip each edits.
    boards: BTreeMap<(u128, i32), (LevelRef, [i32; 3])>,
}

static STATE: Mutex<Option<Registry>> = Mutex::new(None);

fn registry() -> MutexGuard<'static, Option<Registry>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One microchip on the tag bus: its level and position (upstream's ticket is a
/// world position).
type TagTicket = (LevelRef, [i32; 3]);

/// Every chip's ON tag emissions, server-wide (upstream's `MicrochipTagSystem`
/// map): a chip in another level keeps emitting while this level ticks.
static TAGS: Mutex<TagTable<TagTicket>> = Mutex::new(TagTable::empty());

fn tags() -> MutexGuard<'static, TagTable<TagTicket>> {
    TAGS.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

/// The microchip items, resolved at registration: `block_drops` gets no registry,
/// so a dropped stack can only be matched against keys the registry handed out.
static MICROCHIP_ITEMS: OnceLock<Vec<ItemKey>> = OnceLock::new();

/// Declare the microchip blocks, their block entity type and the Part that answers for it.
pub fn declare(r: &mut dyn Registrar) {
    let kind = r
        .block_entity_type(BLOCK_ENTITY_TYPE)
        .blocks(&MICROCHIPS)
        .build();
    // Two Parts, not one attached twice: the engine refuses the same Part on a block and on
    // its block entity type ("attached ... twice"), which crashed the world at load in 0.2.0.
    for id in MICROCHIPS {
        let block = r.block_key(id);
        r.block_part(block, Microchip);
    }
    let mut items = Vec::with_capacity(MICROCHIPS.len());
    for id in MICROCHIPS {
        items.push(r.item_key(id));
    }
    let _ = MICROCHIP_ITEMS.set(items);
    r.block_entity_part(&kind, MicrochipEntity)
        .expect("the microchip's block entity Part attaches to the type this mod just declared");
    for id in LOGIC_ARRAYS {
        let array = r.item_key(id);
        r.item_part(array, LogicArrayPart);
    }
    for id in FLOPPY_DISKS {
        let disk = r.item_key(id);
        r.item_part(disk, FloppyDiskPart);
    }
}

/// The microchip block's Part: its redstone answers (the block moments).
pub struct Microchip;

/// The microchip block entity's Part: the tick (the entity moments). A distinct type because a
/// Part may be attached only once; `BlockEntityPart` requires a `BlockPart` impl, which answers
/// no block moment here.
#[derive(Clone, Copy, Debug, Default)]
pub struct MicrochipEntity;

#[mod_api::horizon_part]
impl BlockPart for MicrochipEntity {}

#[mod_api::horizon_part]
impl BlockPart for Microchip {
    /// The stored power on the face the signal leaves through, weak or direct
    /// (`MicrochipBlock.getSignal` / `getDirectSignal`).
    fn block_signal(&self, _level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        let index = to_face(event.face).index();
        let power = cached_power(at(event.pos));
        event.signal = if event.direct {
            if power.strong[index] {
                i32::from(power.power[index])
            } else {
                0
            }
        } else {
            i32::from(power.power[index])
        };
    }

    /// A microchip answers on its output faces, so redstone wire connects to it
    /// (`MicrochipBlock.isSignalSource`).
    fn is_signal_source(&self, _level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        event.source = true;
    }

    /// The microchip is an analog source: a comparator beside it may read a
    /// strength off any face (`MicrochipBlock` has no such override upstream;
    /// this is the campaign's comparator-output gap).
    fn has_analog_output(&self, _level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        event.output = true;
    }

    /// The strength a comparator reads: the chip's emitted weak power on the
    /// face that touches it (or the conductor in front of it) - the same
    /// per-face cache `block_signal` answers from.
    fn analog_output(&self, _level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        let power = cached_power(at(event.pos));
        event.output = analog_strength(&power, to_face(event.face));
    }

    /// A use with an empty (or unhandled) hand opens the note board: upstream's
    /// `MicrochipBlock.useWithoutItem` opens the microchip menu, and the port's
    /// menu lists the board's sticky notes as slots (the board GUI's notes,
    /// which have no renderer here).
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        // The port's own chip-acting items go first: at this pin use_without_item
        // runs before the held item's use_on, so answering here would preempt a
        // logic array's save/install or a floppy disk's.
        if let Some(stack) = event.click.stack {
            let id = stack.item().id(host);
            if LOGIC_ARRAYS.contains(&id.as_str()) || FLOPPY_DISKS.contains(&id.as_str()) {
                return None;
            }
        }
        let dimension = event.click.dimension.key().id();
        let level = host.level(dimension)?;
        let pos = event.click.pos;
        let player = event.click.player;
        let circuit = read_circuit(host, level, pos);
        let block_id = event.state.block().id(host);
        let mut items: Vec<Option<ItemStack>> = Vec::with_capacity(NOTE_BOARD_SLOTS);
        for slot in circuit.note_board_slots() {
            items.push(slot.and_then(|note| note_stack(host, note)));
        }
        let title = Text::literal(microchip_title(&block_id));
        let opened = host.open_menu(
            player,
            NOTE_BOARD_ROWS,
            title,
            items,
            MenuReplace::CloseFirst,
        );
        let window = opened.ok()?;
        if let Some(window) = window {
            // The click that comes back names the player and the window, not the chip:
            // remember which chip this menu edits (one menu per player; a new open
            // replaces the old one).
            let mut guard = registry();
            let registry = guard.get_or_insert_with(Registry::default);
            registry.boards.retain(|(owner, _), _| *owner != player);
            registry.boards.insert((player, window), (level, pos));
        }
        Some(InteractionResult::Consume)
    }
}

/// The menu item standing for `note`: its colour's sticky note carrying the
/// note's text as its display name, so the slot shows what the board holds.
fn note_stack(host: &dyn ServerHost, note: &StickyNote) -> Option<ItemStack> {
    let key = item_key(host, note.color.item())?;
    let mut stack = ItemStack::of(key);
    let text = Text::literal(note.text.clone());
    let _ = stack.set_display(host, Some(&text), &[]);
    Some(stack)
}

/// A click in a menu this mod opened. The pin's native menus move nothing by
/// themselves: every click is the mod's to answer (`menu_clicked`), and the
/// note board answers it as the jar's `MicrochipWidget` does - a sticky note on
/// the cursor is pinned to a free board slot, an empty cursor takes a pinned
/// note back, and the player's inventory slots load and unload the cursor.
pub fn menu_clicked(host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
    if event.slot < 0 || event.mode != 0 {
        return;
    }
    let Some((level, pos)) = board_menu(event.uuid, event.window) else {
        return;
    };
    if !is_microchip_at(host, level, pos) {
        return;
    }
    let Ok(slot) = usize::try_from(event.slot) else {
        return;
    };
    let Some(menu) = host.menu(event.uuid, event.window) else {
        return;
    };
    if slot < NOTE_BOARD_SLOTS {
        board_slot_click(host, menu, level, pos, slot);
    } else {
        inventory_slot_click(host, menu, slot);
    }
}

/// The chip a note-board menu edits, by the player and window `open_menu` gave.
fn board_menu(player: u128, window: i32) -> Option<(LevelRef, [i32; 3])> {
    let guard = registry();
    guard.as_ref()?.boards.get(&(player, window)).copied()
}

/// One of the board's own menu slots: pin the note the cursor carries, or take
/// the one the slot holds.
fn board_slot_click(
    host: &mut dyn ServerHost,
    menu: MenuRef,
    level: LevelRef,
    pos: [i32; 3],
    slot: usize,
) {
    let Ok(board_slot) = i32::try_from(slot) else {
        return;
    };
    let cursor = menu.cursor();
    let place = ItemPlace::MenuSlot { menu, slot };
    let cursor_stack = cursor.stack(host);
    let slot_stack = place.stack(host);
    let hold = match cursor_stack.as_ref().map(|stack| stack.item().id(host)) {
        None => CursorHold::Empty,
        Some(id) if NoteColor::from_item(&id).is_some() => CursorHold::Note,
        Some(_) => CursorHold::Other,
    };
    let board_has_note = read_circuit(host, level, pos).has_note_slot(board_slot);
    match note_click(hold, slot_stack.is_some() || board_has_note) {
        NoteClick::Place => {
            let Some(stack) = cursor_stack else {
                return;
            };
            let id = stack.item().id(host);
            let Some(color) = NoteColor::from_item(&id) else {
                return;
            };
            let text = stack.display_name_plain(host).unwrap_or_default();
            let (x, y) = note_board_cell(slot);
            let mut circuit = read_circuit(host, level, pos);
            if !circuit.place_note(slot, x, y, color, &text) {
                return;
            }
            commit_circuit(host, level, pos, &circuit);
            move_between(host, &cursor, &place, 1);
        }
        NoteClick::Take => {
            let mut circuit = read_circuit(host, level, pos);
            let Some(note) = circuit.note_at(board_slot).cloned() else {
                return;
            };
            let Some(stack) = note_stack(host, &note) else {
                return;
            };
            if move_between(host, &place, &cursor, stack.count()) == 0 {
                return;
            }
            let _ = circuit.remove_note(note.slot);
            commit_circuit(host, level, pos, &circuit);
        }
        NoteClick::Refuse => {}
    }
}

/// One of the player's inventory slots the menu shows: load the cursor with the
/// stack there, or put the cursor's stack down, as a plain click does.
fn inventory_slot_click(host: &mut dyn ServerHost, menu: MenuRef, slot: usize) {
    let cursor = menu.cursor();
    let place = ItemPlace::MenuSlot { menu, slot };
    match (cursor.stack(host), place.stack(host)) {
        (None, Some(_)) => {
            move_between(host, &place, &cursor, u32::MAX);
        }
        (Some(_), _) => {
            move_between(host, &cursor, &place, u32::MAX);
        }
        (None, None) => {}
    }
}

/// Move up to `amount` of the stack at `from` into `to`, in one transaction:
/// how much moved (none when either place refuses).
fn move_between(host: &mut dyn ServerHost, from: &ItemPlace, to: &ItemPlace, amount: u32) -> u32 {
    let Some(stack) = from.stack(host) else {
        return 0;
    };
    let resource = ItemResource::of(&stack);
    let amount = amount.min(stack.count());
    host.transaction(|host, tx| {
        let moved = to.insert(host, tx, &resource, amount);
        if moved > 0 {
            let _ = from.extract(host, tx, &resource, moved);
        }
        Ok::<u32, ()>(moved)
    })
    .unwrap_or(0)
}

#[mod_api::horizon_part]
impl BlockEntityPart for MicrochipEntity {
    /// A fresh microchip starts with an empty compound, as the retired bundle's
    /// `native_block_entity` did.
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    /// The microchip ticks on the server.
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// One server tick: register the position for this tick's evaluation and keep
    /// `block_signal`'s answer in step with the saved compound. Nothing is written here — a block
    /// entity's own tick cannot persist its compound.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let power = stored_power(&event.entity.nbt);
        let Some(level) = level_in_place(host) else {
            return;
        };
        let pos = event.pos;
        {
            let mut guard = registry();
            let registry = guard.get_or_insert_with(Registry::default);
            if registry.level != Some(level) {
                *registry = Registry {
                    level: Some(level),
                    ..Registry::default()
                };
            }
            registry.chips.insert(pos);
            registry.power.insert(pos, power);
        }
        *event.reply = BlockEntityTickReply::Unchanged;
    }

    /// What clients get of the chip: its saved circuit, so the client copy names the same port
    /// faces the overlay is drawn on (upstream syncs its whole `Microchip` to the client in
    /// `UpdateMicrochipWatcherPacket`).
    fn block_entity_update_tag(
        &self,
        event: &mut BlockEntityUpdateTagEvent<'_>,
    ) -> Option<Compound> {
        let circuit = match field(&event.entity.nbt, CIRCUIT_TAG) {
            Some(Tag::Compound(compound)) => compound.clone(),
            _ => Compound::new(),
        };
        let mut tag = Compound::new();
        tag.insert(CIRCUIT_TAG.into(), Tag::Compound(circuit));
        Some(tag)
    }

    /// The redstone-face overlay: a mark on every face carrying a port, red while the face is
    /// live (upstream's `MicrochipBakedModel` second element, which its model loader bakes on the
    /// sides the model data names), and the crouch highlight: the face the crosshair is on wears
    /// the jar's own overlay for that direction while the player crouches (upstream's
    /// `MicrochipOverlayRenderer`, which draws it from the block highlight event).
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let circuit = match field(&event.entity.nbt, CIRCUIT_TAG) {
            Some(Tag::Compound(compound)) => circuit_from_nbt(compound),
            _ => Circuit::new(),
        };
        let ports = circuit.port_faces();
        if ports.iter().any(|port| *port) {
            let blocks = host.block_states();
            let mut active = [false; FACE_COUNT];
            for face in Face::ALL {
                active[face.index()] =
                    matches!(event.state.property(&blocks, face.name()), Ok(Some("true")));
            }
            let marks = face_marks(ports, active);
            let mut faces: [Option<CubeFace<'_>>; FACE_COUNT] = [None; FACE_COUNT];
            for face in Face::ALL {
                faces[face.index()] = match marks[face.index()] {
                    FaceMark::None => None,
                    FaceMark::Off => Some(CubeFace::new(SIGNAL_OFF)),
                    FaceMark::On => Some(CubeFace::new(SIGNAL_ON)),
                };
            }
            // A hair outside the block, so the overlay never z-fights the chip's own
            // cube faces (0.016 texels at 16 per block is 0.001 blocks).
            event
                .draw
                .cube([-0.016; 3], [16.016; 3], faces, 0x00FF_FFFF);
        }
        // The crouch highlight. Upstream draws it from the block highlight event, which has no
        // draw context at this pin; the block entity renderer gets the same target (the
        // crosshair), the same crouch state and a draw context, so the jar's texture is drawn
        // here instead.
        let crouching = host
            .camera_entity()
            .and_then(|player| player.is_crouching(host))
            .unwrap_or(false);
        let targeted_face = match host.crosshair_target() {
            Some(CrosshairTarget::Block { pos, hit, .. }) if at(pos) == event.pos => {
                Face::from_normal(hit.face)
            }
            _ => None,
        };
        if let Some(face) = targeted_face
            && let Some(overlay) = crouch_highlight(crouching, Some(face))
        {
            let mut faces: [Option<CubeFace<'_>>; FACE_COUNT] = [None; FACE_COUNT];
            faces[face.index()] = Some(CubeFace::new(overlay));
            // Upstream translates -0.005 blocks and scales 1.01: -0.08 to 16.08 texels.
            event.draw.cube([-0.08; 3], [16.08; 3], faces, 0x00FF_FFFF);
        }
    }
}

// ---------------------------------------------------------------------------
// The logic array
// ---------------------------------------------------------------------------

/// The logic array item's Part: a sneak-use on a microchip saves its board into
/// the array, a plain use on a microchip installs the saved board there.
///
/// Upstream splits this across two items: the **floppy disk** stores a
/// microchip's program and installs it on another microchip (`FloppyDiskItem`
/// and `FloppyDiskInstaller`, consuming the logic components the program needs
/// from the player's inventory), while the **logic array** is a 28-slot
/// container of components opened in a GUI. This port has no board GUI and no
/// component items, so the logic array carries one whole saved board and
/// installs it without a component cost - the documented subset.
pub struct LogicArrayPart;

/// The item component the saved board lives in (`minecraft:custom_data`, the
/// same route the connector and the coffee cup use), read and written as the raw
/// compound the game keeps.
struct BoardData;

impl mod_api::Component for BoardData {
    type Value = Compound;

    fn id(&self) -> &str {
        "minecraft:custom_data"
    }

    fn decode(&self, value: &Tag) -> Option<Compound> {
        match value {
            Tag::Compound(compound) => Some(compound.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

#[mod_api::horizon_part]
impl ItemPart for LogicArrayPart {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        let player = host.player(event.player)?;
        let level = player.level(&*host)?;
        if !is_microchip_at(host, level, event.pos) {
            return None;
        }
        if player.entity().is_shift_key_down(&*host).unwrap_or(false) {
            let circuit = read_circuit(host, level, event.pos);
            let saved = write_saved_board(
                host,
                event.player,
                event.hand,
                saved_board_data_with(
                    &event.stack.get(&BoardData).unwrap_or_default(),
                    ARRAY_TAG,
                    &circuit,
                ),
            );
            for line in describe(&circuit) {
                tell(host, event.player, line);
            }
            let at = format!("{} {} {}", event.pos[0], event.pos[1], event.pos[2]);
            if saved {
                tell(
                    host,
                    event.player,
                    format!("lbr: saved the circuit at {at} to the logic array"),
                );
            } else {
                tell(
                    host,
                    event.player,
                    format!("lbr: could not save the circuit at {at} to the logic array"),
                );
            }
            return Some(InteractionResult::Success);
        }
        let Some(board) = event
            .stack
            .get(&BoardData)
            .and_then(|data| saved_board_from(&data, ARRAY_TAG))
        else {
            tell(
                host,
                event.player,
                "lbr: the logic array holds no saved board".to_owned(),
            );
            return Some(InteractionResult::Success);
        };
        for line in describe(&board) {
            tell(host, event.player, line);
        }
        write_microchip(
            host,
            level,
            event.pos,
            circuit_compound(&board, &Live::dark()),
        );
        tell(
            host,
            event.player,
            format!(
                "lbr: installed the saved circuit at {} {} {}",
                event.pos[0], event.pos[1], event.pos[2]
            ),
        );
        Some(InteractionResult::Success)
    }
}

/// The floppy disk item's Part: a sneak-use on a microchip stores its program
/// in the disk, a plain use installs it on another microchip.
///
/// Upstream (`FloppyDiskItem.onItemUseFirst`) the saved program is a microchip's
/// whole board and the install is charged: `FloppyDiskInstaller.consumeItems`
/// needs the logic component item of every component and a redstone bit per
/// wire, taken from the target chip's own contents first and from the player's
/// inventory after, dropping the target's unused items back to the player. This
/// port has no board GUI, so the program is the saved circuit compound and the
/// cost is counted by item id ([`Circuit::component_cost`] + [`install_plan`]).
pub struct FloppyDiskPart;

#[mod_api::horizon_part]
impl ItemPart for FloppyDiskPart {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        let player = host.player(event.player)?;
        let level = player.level(&*host)?;
        if !is_microchip_at(host, level, event.pos) {
            return None;
        }
        let at = format!("{} {} {}", event.pos[0], event.pos[1], event.pos[2]);
        if player.entity().is_shift_key_down(&*host).unwrap_or(false) {
            let circuit = read_circuit(host, level, event.pos);
            let existing = event.stack.get(&BoardData).unwrap_or_default();
            let data = saved_board_data_with(&existing, FLOPPY_TAG, &circuit);
            let saved = write_saved_board(host, event.player, event.hand, data);
            if saved {
                tell(
                    host,
                    event.player,
                    format!("lbr: saved the circuit at {at} to the floppy disk"),
                );
            } else {
                tell(
                    host,
                    event.player,
                    format!("lbr: could not save the circuit at {at} to the floppy disk"),
                );
            }
            return Some(InteractionResult::Success);
        }
        let Some(board) = event
            .stack
            .get(&BoardData)
            .and_then(|data| saved_board_from(&data, FLOPPY_TAG))
        else {
            tell(
                host,
                event.player,
                "lbr: the floppy disk holds no saved board".to_owned(),
            );
            return Some(InteractionResult::Success);
        };
        // Creative mode has infinite materials: the cost is waived and nothing is
        // consumed or returned (`FloppyDiskInstaller.consumeItems` returns an
        // empty result for a player with infinite materials).
        if !player.is_creative(&*host).unwrap_or(false) {
            let target = read_circuit(host, level, event.pos);
            let cost = board.component_cost();
            let plan = install_plan(
                &cost,
                &target.component_cost(),
                &inventory_items(host, event.player, &cost),
            );
            if !plan.is_satisfied() {
                let mut missing: Vec<String> = Vec::new();
                for line in &plan.missing {
                    missing.push(format!("{} x{}", line.short_name(), line.count));
                }
                let message = format!(
                    "lbr: missing items to install the circuit: {}",
                    missing.join(", ")
                );
                tell(host, event.player, message);
                return Some(InteractionResult::Success);
            }
            consume_items(host, event.player, &plan.from_player);
            return_items(host, event.player, &plan.returned);
        }
        write_microchip(
            host,
            level,
            event.pos,
            circuit_compound(&board, &Live::dark()),
        );
        tell(
            host,
            event.player,
            format!("lbr: installed the saved circuit at {at}"),
        );
        Some(InteractionResult::Success)
    }
}

/// The player's inventory as install-cost lines, one per cost item: how many of
/// that item the inventory holds across its non-empty slots.
fn inventory_items(host: &dyn ServerHost, player: u128, cost: &[ItemCost]) -> Vec<ItemCost> {
    let Some(player) = host.player(player) else {
        return Vec::new();
    };
    let slots = player.inventory_slots(host).unwrap_or_default();
    let mut lines = Vec::new();
    for line in cost {
        let Some(key) = item_key(host, &line.item) else {
            continue;
        };
        let mut count: u32 = 0;
        for (_, stack) in &slots {
            if stack.item() == key {
                count += stack.count();
            }
        }
        if count > 0 {
            lines.push(ItemCost::new(&line.item, count));
        }
    }
    lines
}

/// `item`'s registry key, or none when this game does not know the item.
fn item_key(host: &dyn ServerHost, item: &str) -> Option<ItemKey> {
    let id = Identifier::parse(item).ok()?;
    host.item_key(&id)
}

/// Take the planned items from the player's inventory, slot by slot.
fn consume_items(host: &mut dyn ServerHost, player: u128, lines: &[ItemCost]) {
    if lines.is_empty() {
        return;
    }
    let Some(player) = host.player(player) else {
        return;
    };
    let mut needed: Vec<(ItemKey, u32)> = Vec::new();
    for line in lines {
        if let Some(key) = item_key(host, &line.item) {
            needed.push((key, line.count));
        }
    }
    'slots: for (slot, mut stack) in player.inventory_slots(host).unwrap_or_default() {
        if needed.iter().all(|(_, count)| *count == 0) {
            break;
        }
        for (key, count) in &mut needed {
            if *key != stack.item() || *count == 0 {
                continue;
            }
            let take = (*count).min(stack.count());
            *count -= take;
            let left = stack.count() - take;
            let replacement = if left == 0 {
                None
            } else {
                stack.set_count(left).ok().map(|()| stack)
            };
            let _ = player.set_inventory_slot(host, slot, replacement);
            continue 'slots;
        }
    }
}

/// Give the target board's unused items back to the player
/// (`FloppyDiskItem.dropAll` after the install).
fn return_items(host: &mut dyn ServerHost, player: u128, lines: &[ItemCost]) {
    if lines.is_empty() {
        return;
    }
    let Some(player) = host.player(player) else {
        return;
    };
    for line in lines {
        let Some(key) = item_key(host, &line.item) else {
            continue;
        };
        let mut left = line.count;
        while left > 0 {
            let count = left.min(64);
            left -= count;
            let Some(stack) = ItemStack::new(key, count) else {
                break;
            };
            let _ = player.give_stack(host, stack);
        }
    }
}

/// A chat line to the clicking player (a hook has no command source for `feedback`).
fn tell(host: &mut dyn ServerHost, player: u128, line: String) {
    if let Some(player) = host.player(player) {
        let _ = player.tell(host, Text::literal(line));
    }
}

/// Write `data` as the saved board's custom data in the stack held at `hand`.
fn write_saved_board(host: &mut dyn ServerHost, player: u128, hand: Hand, data: Compound) -> bool {
    let Some(player) = host.player(player) else {
        return false;
    };
    let Some(living) = host.living(player.entity()) else {
        return false;
    };
    let Some(mut stack): Option<ItemStack> = living.hand_item(&*host, hand) else {
        return false;
    };
    if stack.set(&BoardData, data).is_err() {
        return false;
    }
    living
        .set_hand_item(host, hand, Some(stack))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// The level tick
// ---------------------------------------------------------------------------

/// The level tick is over: evaluate every microchip registered this tick.
pub fn level_tick_post(host: &mut dyn ServerHost, level: LevelRef) {
    if !level.in_place(host) {
        return;
    }
    let positions: Vec<[i32; 3]> = {
        let mut guard = registry();
        let Some(registry) = guard.as_mut() else {
            return;
        };
        if registry.level != Some(level) {
            return;
        }
        std::mem::take(&mut registry.chips).into_iter().collect()
    };
    // A chip that is gone stops emitting: its tag ticket would otherwise
    // outlive the block (upstream stops it in the awareness's `removed`).
    let stale: Vec<[i32; 3]> = tags()
        .chips()
        .copied()
        .filter(|(ticket_level, pos)| *ticket_level == level && !is_microchip_at(host, level, *pos))
        .map(|(_, pos)| pos)
        .collect();
    for pos in stale {
        tags().forget((level, pos));
    }
    for pos in positions {
        evaluate(host, level, pos);
    }
}

/// Evaluate one microchip: read its circuit and the signal on each face, evaluate, then persist
/// the outputs and sync the block's face properties.
fn evaluate(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<Live> {
    if !is_microchip_at(host, level, pos) {
        return None;
    }
    let before = read_circuit(host, level, pos);
    let mut circuit = before.clone();
    let reads = world_reads(host, level, pos, &circuit);
    let live = circuit.evaluate_with(face_signals(host, level, pos), &reads);
    // The bus is published after the evaluation: a sensor in the same circuit
    // reads the previous tick's emissions, as upstream's awareness does.
    publish_tags(level, pos, &circuit);
    if before.is_empty() {
        return None;
    }
    let power_before = before.power();
    let power_after = circuit.power();
    let compound = circuit_compound(&circuit, &live);
    remember_power(pos, power_of_compound(&compound));
    if circuit != before {
        write_microchip(host, level, pos, compound);
    }
    sync_faces(host, level, pos, &live, power_before != power_after);
    Some(live)
}

/// The readout's evaluation: the same circuit maths as a tick, with no write back.
/// `/lbr circuit <pos> status` and `debug` must not change the chip they read.
fn inspect(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<(Circuit, Live)> {
    if !is_microchip_at(host, level, pos) {
        return None;
    }
    let mut circuit = read_circuit(host, level, pos);
    if circuit.is_empty() {
        return None;
    }
    let reads = world_reads(host, level, pos, &circuit);
    let live = circuit.evaluate_with(face_signals(host, level, pos), &reads);
    Some((circuit, live))
}

/// Write the six face properties when they changed, and tell the neighbours when a face's emitted
/// power changed (`RedstoneAwareness.postTick`).
fn sync_faces(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    live: &Live,
    power_changed: bool,
) {
    let mut changed = false;
    for face in Face::ALL {
        let want = if live.active[face.index()] {
            "true"
        } else {
            "false"
        };
        if level.block_property(host, pos, face.name()).as_deref() == Some(want) {
            continue;
        }
        changed |= host.set_block_property(pos, face.name(), want);
    }
    if !(changed || power_changed) {
        return;
    }
    if let Some(source) = level.block_state(host, pos) {
        let _ = level.update_neighbors(host, pos, source, NeighbourUpdate::Neighbours);
    }
}

/// The signal arriving at each face from the block beside it.
fn face_signals(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> [u8; FACE_COUNT] {
    let mut inputs = [0u8; FACE_COUNT];
    for face in Face::ALL {
        inputs[face.index()] = signal_toward(host, level, pos, face);
    }
    inputs
}

/// `getSignal(neighbour, face)`: what the block on `face` gives toward the microchip, by the
/// game's own read (`LevelRef::signal`), this port's `block_signal` included.
fn signal_toward(host: &dyn Host, level: LevelRef, pos: [i32; 3], face: Face) -> u8 {
    let neighbour = offset(pos, face);
    let signal = level
        .signal(host, neighbour, direction(face))
        .unwrap_or_default();
    u8::try_from(signal.clamp(0, 15)).unwrap_or_default()
}

/// The container beside each face a reader on the board names, read once per
/// evaluation (`LogicReader`'s capability awareness).
fn world_reads(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    circuit: &Circuit,
) -> WorldReads {
    let mut reads = WorldReads::default();
    for component in circuit.components() {
        if let ComponentKind::Reader(reader) = &component.kind {
            let index = reader.direction.index();
            if reads.containers[index].is_none() {
                reads.containers[index] =
                    read_container(host, level, offset(pos, reader.direction));
            }
        }
    }
    reads.tags = tags().reads();
    reads
}

/// One chip's tag emissions on the bus, after its evaluation.
fn publish_tags(level: LevelRef, pos: [i32; 3], circuit: &Circuit) {
    let emitted = circuit.tag_emissions();
    tags().publish((level, pos), &emitted);
}

/// The container at `pos` as the reader counts it: its slots' contents through
/// the game's own item capability (`LogicReader.processTickInternal`).
fn read_container(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<ContainerRead> {
    let items = level.capability(host, &ITEMS, pos, None)?;
    let size = items.size(host);
    let mut slots = Vec::with_capacity(size);
    for index in 0..size {
        let Some(resource) = items.resource(host, index) else {
            slots.push(SlotFill {
                count: 0,
                max_stack: 1,
            });
            continue;
        };
        let count = items.amount(host, index);
        let max_stack = items.capacity(host, index, &resource).max(1);
        slots.push(SlotFill { count, max_stack });
    }
    Some(ContainerRead { slots })
}

/// A block position as the plain array the port's runtime speaks.
fn at(pos: mod_api::BlockPos) -> [i32; 3] {
    [pos.x, pos.y, pos.z]
}

/// The level whose tick this is: a block entity's tick is not told its level.
fn level_in_place(host: &mut dyn ServerHost) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|level| level.in_place(host))
}

// ---------------------------------------------------------------------------
// Saved state
// ---------------------------------------------------------------------------

/// The saved `microchip` compound, or an empty circuit when there is none or it is unreadable.
fn read_circuit(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> Circuit {
    host.block_entity(level, pos)
        .and_then(|entity| entity.data(host))
        .and_then(|data| match field(&data, CIRCUIT_TAG) {
            Some(Tag::Compound(compound)) => Some(circuit_from_nbt(compound)),
            _ => None,
        })
        .unwrap_or_default()
}

fn write_microchip(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], compound: Compound) {
    let mut data = Compound::new();
    data.insert(CIRCUIT_TAG.into(), Tag::Compound(compound));
    if let Some(entity) = host.block_entity(level, pos) {
        let _ = entity.merge_data(host, data);
    }
    // The client's copy of the board is the overlay's input: resend the block
    // entity data with the block, as upstream's update packet does.
    let _ = level.send_block_updated(host, pos);
}

/// The `minecraft:block_entity_data` patch a broken microchip's drop carries: the chip's saved
/// compound, tagged with its own type id so vanilla's placement loads it back into the chip it is
/// placed as. Only a chip holding a real circuit carries one: an untouched or cleared chip drops
/// exactly the plain item, stackable with a fresh one.
fn microchip_drop_patch(saved: &Compound) -> Option<Compound> {
    if circuit_from_nbt(saved).is_empty() {
        return None;
    }
    let mut payload = Compound::new();
    payload.insert("id".into(), Tag::String(BLOCK_ENTITY_TYPE_ID.into()));
    payload.insert(CIRCUIT_TAG.into(), Tag::Compound(saved.clone()));
    let mut patch = Compound::new();
    patch.insert(BLOCK_ENTITY_DATA.into(), Tag::Compound(payload));
    Some(patch)
}

/// A broken microchip's drop carries its saved circuit (`MicrochipBlockEntity`'s compound as
/// vanilla's `minecraft:block_entity_data`), so placing the item brings the board back: its gate,
/// its wires, the ports and the power cache. A drop that is not a microchip is left alone, and an
/// empty board carries nothing.
pub fn block_drops(level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) {
    let Some(entity) = event.block_entity else {
        return;
    };
    let Some(saved) = level.block_entity_data(entity) else {
        return;
    };
    let Some(Tag::Compound(circuit)) = field(&saved, CIRCUIT_TAG) else {
        return;
    };
    let Some(patch) = microchip_drop_patch(circuit) else {
        return;
    };
    let Some(items) = MICROCHIP_ITEMS.get() else {
        return;
    };
    for drop in event.drops.iter_mut() {
        if items.contains(&drop.stack.item()) {
            let _ = drop.stack.apply_components(&patch);
        }
    }
}

/// The saved board written into `existing` custom data under `key`, keeping any
/// other keys the stack already carries.
fn saved_board_data_with(existing: &Compound, key: &str, circuit: &Circuit) -> Compound {
    let mut data = existing.clone();
    data.insert(
        key.into(),
        Tag::Compound(circuit_compound(circuit, &Live::dark())),
    );
    data
}

/// The board saved under `key`, or none when nothing was saved or the saved
/// board names another format version (a half-readable board is refused, never
/// installed).
fn saved_board_from(data: &Compound, key: &str) -> Option<Circuit> {
    let Tag::Compound(board) = field(data, key)? else {
        return None;
    };
    match field(board, "version") {
        Some(Tag::Int(version)) if *version == FORMAT_VERSION => {}
        _ => return None,
    }
    Some(circuit_from_nbt(board))
}

/// The per-face power and strength flags, zero when there is no circuit.
fn stored_power(nbt: &Compound) -> Power {
    match field(nbt, CIRCUIT_TAG) {
        Some(Tag::Compound(compound)) => power_of_compound(compound),
        _ => Power::default(),
    }
}

fn power_of_compound(compound: &Compound) -> Power {
    let mut power = Power::default();
    if let Some(Tag::IntArray(values)) = field(compound, POWER_TAG) {
        for (slot, value) in power.power.iter_mut().zip(values) {
            *slot = u8::try_from((*value).clamp(0, 15)).unwrap_or_default();
        }
    }
    if let Some(Tag::ByteArray(values)) = field(compound, STRONG_TAG) {
        for (slot, value) in power.strong.iter_mut().zip(values) {
            *slot = *value != 0;
        }
    }
    power
}

fn cached_power(pos: [i32; 3]) -> Power {
    registry()
        .as_ref()
        .and_then(|registry| registry.power.get(&pos).copied())
        .unwrap_or_default()
}

fn remember_power(pos: [i32; 3], power: Power) {
    let mut guard = registry();
    guard
        .get_or_insert_with(Registry::default)
        .power
        .insert(pos, power);
}

/// What a comparator touching `face` reads: the microchip's emitted weak power there, in
/// vanilla's 0..=15 range (`BlockState.getAnalogOutputSignal`).
fn analog_strength(power: &Power, face: Face) -> i32 {
    i32::from(power.power[face.index()]).clamp(0, 15)
}

fn is_microchip_at(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(block) = level.block(host, pos) else {
        return false;
    };
    MICROCHIPS
        .iter()
        .any(|id| host.block_key(id) == Some(block))
}

// ---------------------------------------------------------------------------
// The command surface
// ---------------------------------------------------------------------------

/// Declare the `/lbr` usages this slice implements (`register_commands`, API 8).
pub fn declare_commands(commands: &mut Vec<Command>) {
    for (usage, level) in usages() {
        commands.push(Command::op(&usage, level));
    }
}

/// The usages and the level each is registered at. `status` only reads (level 0);
/// `clear` and `and` replace a chip's wiring at coordinates with no reach or build
/// check of their own, so they are gamemaster tools (level 2), as `/data` is.
pub fn usages() -> Vec<(String, u8)> {
    let mut usages = Vec::new();
    for root in ROOTS {
        usages.push((format!("{root} help"), 0));
        usages.push((format!("{root} circuit <pos:block_pos> status"), 0));
        usages.push((format!("{root} circuit <pos:block_pos> debug"), 0));
        usages.push((format!("{root} circuit <pos:block_pos> clear"), 2));
        usages.push((
            format!("{root} circuit <pos:block_pos> <gate:word> <faces:text>"),
            2,
        ));
        usages.push((
            format!(
                "{root} circuit <pos:block_pos> output <face:word> <strength:integer> <power:word>"
            ),
            2,
        ));
        // Notes are board decoration any player edits in upstream's GUI, so
        // the port's substitute is open to everyone (it changes no signal).
        usages.push((
            format!(
                "{root} circuit <pos:block_pos> note add <x:integer> <y:integer> <color:word> <text:text>"
            ),
            0,
        ));
        usages.push((
            format!("{root} circuit <pos:block_pos> note remove <slot:integer>"),
            0,
        ));
    }
    usages
}

/// Run a `/lbr` line (`run_mod_command`, API 8, which replaces `perform_command`). Upstream edits a
/// circuit in the microchip's GUI; the port offers the same operations on the command line (a
/// documented deviation).
pub fn run_command(host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
    let invocation: &CommandInvocation = event.command;
    match action(&invocation.literals, &invocation.arguments) {
        Ok(Action::Unknown) => Flow::Continue,
        Ok(command) => {
            perform(host, command, invocation.dimension);
            Flow::Cancel
        }
        Err(error) => {
            say(host, format!("lbr: {error} (try /lbr help)"));
            Flow::Cancel
        }
    }
}

/// The typed invocation as this port's own action. The dispatcher has already parsed and resolved
/// the arguments, so this is the retired parser's job done on typed values; the refusals are the
/// runtime's own [`CommandError`], so the replies are the ones 0.1.0 gave.
fn action(literals: &[String], arguments: &[CommandArgument]) -> Result<Action, CommandError> {
    let root = literals.first().map_or("", String::as_str);
    if !ROOTS.contains(&root) {
        return Ok(Action::Unknown);
    }
    match literals.get(1).map(String::as_str) {
        Some("help") => Ok(Action::Help),
        Some("circuit") => {
            let Some(pos) = block_pos(argument(arguments, "pos")) else {
                return Err(CommandError::WrongArity);
            };
            match literals.get(2).map(String::as_str) {
                Some("status") => Ok(Action::Status { pos }),
                Some("debug") => Ok(Action::Debug { pos }),
                Some("clear") => Ok(Action::Clear { pos }),
                Some("output") => Ok(Action::SetOutput {
                    pos,
                    face: face_argument(arguments, "face")?,
                    strength: strength_argument(arguments)?,
                    power_type: power_argument(arguments)?,
                }),
                Some("note") => note_action(pos, literals.get(3).map(String::as_str), arguments),
                None => gate_action(pos, arguments),
                Some(other) => Err(CommandError::UnknownAction(other.to_owned())),
            }
        }
        Some(other) => Err(CommandError::UnknownAction((*other).to_owned())),
        None => Err(CommandError::WrongArity),
    }
}

fn argument<'a>(arguments: &'a [CommandArgument], name: &str) -> Option<&'a CommandArgumentValue> {
    arguments
        .iter()
        .rev()
        .find(|argument| argument.name == name)
        .map(|argument| &argument.value)
}

fn block_pos(value: Option<&CommandArgumentValue>) -> Option<[i32; 3]> {
    match value {
        Some(CommandArgumentValue::BlockPos(pos)) => Some(*pos),
        _ => None,
    }
}

/// The sticky note form: `note add <x> <y> <color> <text>` pins a note at a
/// board position, `note remove <slot>` takes one off. Upstream places and
/// edits notes in the board GUI; the port's command surface is the documented
/// deviation.
fn note_action(
    pos: [i32; 3],
    form: Option<&str>,
    arguments: &[CommandArgument],
) -> Result<Action, CommandError> {
    match form {
        Some("add") => Ok(Action::AddNote {
            pos,
            x: integer_argument(arguments, "x")?,
            y: integer_argument(arguments, "y")?,
            color: note_color_argument(arguments)?,
            text: text_argument(arguments, "text")?,
        }),
        Some("remove") => Ok(Action::RemoveNote {
            pos,
            slot: integer_argument(arguments, "slot")?,
        }),
        Some(other) => Err(CommandError::UnknownAction(other.to_owned())),
        None => Err(CommandError::WrongArity),
    }
}

fn integer_argument(arguments: &[CommandArgument], name: &str) -> Result<i32, CommandError> {
    match argument(arguments, name) {
        Some(CommandArgumentValue::Integer(value)) => Ok(*value),
        _ => Err(CommandError::WrongArity),
    }
}

fn text_argument(arguments: &[CommandArgument], name: &str) -> Result<String, CommandError> {
    match argument(arguments, name) {
        Some(CommandArgumentValue::String(text)) => Ok(text.clone()),
        _ => Err(CommandError::WrongArity),
    }
}

fn note_color_argument(arguments: &[CommandArgument]) -> Result<NoteColor, CommandError> {
    let Some(CommandArgumentValue::String(token)) = argument(arguments, "color") else {
        return Err(CommandError::WrongArity);
    };
    match NoteColor::parse(token) {
        Some(color) => Ok(color),
        None => Err(CommandError::UnknownNoteColor(token.clone())),
    }
}

fn face_argument(arguments: &[CommandArgument], name: &str) -> Result<Face, CommandError> {
    let Some(CommandArgumentValue::String(token)) = argument(arguments, name) else {
        return Err(CommandError::WrongArity);
    };
    Face::parse(token).ok_or_else(|| CommandError::UnknownFace(token.clone()))
}

/// The gate or latch form: a component word and the face list. For a gate the
/// last face is the output; for the latch the first two are set and reset and
/// the last is the output. The layout's refusals are the runtime's
/// ([`Circuit::with_gate`], [`Circuit::with_latch`]), so the replies are the
/// same as the line parser's.
fn gate_action(pos: [i32; 3], arguments: &[CommandArgument]) -> Result<Action, CommandError> {
    let word = match argument(arguments, "gate") {
        Some(CommandArgumentValue::String(token)) => token,
        _ => return Err(CommandError::WrongArity),
    };
    let Some(CommandArgumentValue::String(text)) = argument(arguments, "faces") else {
        return Err(CommandError::WrongArity);
    };
    if word == "throttle" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (input, output, throttler) = parse_throttler_tokens(&tokens)?;
        Circuit::with_pulse_throttler(input, output, throttler)?;
        return Ok(Action::ConfigurePulseThrottler {
            pos,
            input,
            output,
            throttler,
        });
    }
    if word == "sequencer" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (input, output, reset, sequencer) = parse_sequencer_tokens(&tokens)?;
        Circuit::with_sequencer(input, reset, output, sequencer)?;
        return Ok(Action::ConfigureSequencer {
            pos,
            input,
            output,
            reset,
            sequencer,
        });
    }
    if word == "battery" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (output, battery) = parse_battery_tokens(&tokens)?;
        return Ok(Action::ConfigureBattery {
            pos,
            output,
            battery,
        });
    }
    if word == "reader" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (direction, output, reader) = parse_reader_tokens(&tokens)?;
        Circuit::with_reader(direction, output, reader)?;
        return Ok(Action::ConfigureReader {
            pos,
            direction,
            output,
            reader,
        });
    }
    if word == "tag" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (label, emitters, sensor, threshold) = parse_tag_tokens(&tokens)?;
        Circuit::with_tag(&label, &emitters, sensor, threshold)?;
        return Ok(Action::ConfigureTag {
            pos,
            label,
            emitters,
            sensor,
            threshold,
        });
    }
    if word == "calculator" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (inputs, output, calculator) = parse_calculator_tokens(&tokens)?;
        Circuit::with_calculator(&inputs, output, calculator.mode)?;
        return Ok(Action::ConfigureCalculator {
            pos,
            inputs,
            output,
            calculator,
        });
    }
    if word == "comparator" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (inputs, output, comparator) = parse_comparator_tokens(&tokens)?;
        Circuit::with_comparator(&inputs, output, comparator)?;
        return Ok(Action::ConfigureComparator {
            pos,
            inputs,
            output,
            comparator,
        });
    }
    if word == "selector" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (inputs, outputs, selector) = parse_selector_tokens(&tokens)?;
        Circuit::with_selector(&inputs, &outputs, selector)?;
        return Ok(Action::ConfigureSelector {
            pos,
            inputs,
            outputs,
            selector,
        });
    }
    if word == "randomizer" {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let (input, outputs, randomizer) = parse_randomizer_tokens(&tokens)?;
        Circuit::with_randomizer(input, &outputs, randomizer)?;
        return Ok(Action::ConfigureRandomizer {
            pos,
            input,
            outputs,
            randomizer,
        });
    }
    let faces = text
        .split_whitespace()
        .map(|token| Face::parse(token).ok_or_else(|| CommandError::UnknownFace(token.to_owned())))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    if word == "latch" {
        let [set, reset, output] = faces.as_slice() else {
            return Err(CommandError::WrongArity);
        };
        Circuit::with_latch(*set, *reset, *output)?;
        return Ok(Action::ConfigureLatch {
            pos,
            set: *set,
            reset: *reset,
            output: *output,
        });
    }
    if word == "tff" {
        let [input, output] = faces.as_slice() else {
            return Err(CommandError::WrongArity);
        };
        Circuit::with_t_flip_flop(*input, *output)?;
        return Ok(Action::ConfigureTFlipFlop {
            pos,
            input: *input,
            output: *output,
        });
    }
    let gate = GateKind::parse(word).ok_or_else(|| CommandError::UnknownAction(word.clone()))?;
    if faces.len() < 2 {
        return Err(CommandError::WrongArity);
    }
    let (output, inputs) = faces.split_last().ok_or(CommandError::WrongArity)?;
    check_layout(gate, inputs, *output)?;
    Ok(Action::Configure {
        pos,
        gate,
        inputs: inputs.to_vec(),
        output: *output,
    })
}

fn strength_argument(arguments: &[CommandArgument]) -> Result<u8, CommandError> {
    let Some(CommandArgumentValue::Integer(value)) = argument(arguments, "strength") else {
        return Err(CommandError::WrongArity);
    };
    u8::try_from(*value)
        .ok()
        .filter(|strength| *strength <= 15)
        .ok_or_else(|| CommandError::BadStrength(value.to_string()))
}

fn power_argument(arguments: &[CommandArgument]) -> Result<PowerType, CommandError> {
    let Some(CommandArgumentValue::String(token)) = argument(arguments, "power") else {
        return Err(CommandError::WrongArity);
    };
    match token.as_str() {
        "weak" => Ok(PowerType::Weak),
        "strong" => Ok(PowerType::Strong),
        other => Err(CommandError::UnknownPowerType(other.to_owned())),
    }
}

/// Run one action and answer through the command's feedback.
fn perform(host: &mut dyn ServerHost, action: Action, dimension: mod_api::DimensionKey) {
    let Some(level) = dimension.id(host).and_then(|name| host.level(&name)) else {
        say(host, "lbr: no such dimension".to_owned());
        return;
    };
    match action {
        Action::Unknown => {}
        Action::Help => {
            for line in [
                "/lbr circuit <x> <y> <z> <gate> <input...> <output>",
                "  Build a gate: and, or, xor, nand, nor (2..10 inputs) or not (1).",
                "/lbr circuit <x> <y> <z> latch <set> <reset> <output>",
                "  Build the RS NOR latch: it holds its last value until reset.",
                "/lbr circuit <x> <y> <z> tff <input> <output>",
                "  Build the T flip-flop: it toggles on each rising input and stores its strength.",
                "/lbr circuit <x> <y> <z> throttle <input> <output> [duration] [strength]",
                "  Build the pulse throttler: one pulse of <duration> ticks (default 1) per rising edge.",
                "/lbr circuit <x> <y> <z> sequencer <input> <output> [delay] [weak|strong|counter] [on|off] [reset]",
                "  Build the sequencer: counts to <delay> (default 20) and turns ON; weak keeps counting, strong counts down, counter holds.",
                "/lbr circuit <x> <y> <z> battery <output> [strength]",
                "  Build the battery: emits <strength> (default 1) with no input.",
                "/lbr circuit <x> <y> <z> reader <direction> <output> [item|comparator] [threshold] [<=|==|>=]",
                "  Build the reader: reads the block beside it on <direction> (item fill 50% by default).",
                "/lbr circuit <x> <y> <z> tag <label> <emitter...> <sensor> [threshold]",
                "  Build a tag pair: emitters send their inputs on <label>, the sensor outputs it when enough are on.",
                "/lbr circuit <x> <y> <z> calculator <input...> <output> [addition|subtraction]",
                "  Build the calculator: adds (or subtracts) its inputs, clamped to 0..15.",
                "/lbr circuit <x> <y> <z> comparator <input...> <output> [strength] [all|any] [<=|==|>=] [override]",
                "  Build the comparator: every B (or any) against A, emitting A when it matches.",
                "/lbr circuit <x> <y> <z> selector <input...> <output...> [counter|setter] [outputs] [pass|index]",
                "  Build the selector: one ON output at a time, stepped or set by its inputs.",
                "/lbr circuit <x> <y> <z> randomizer <input> <output...> [chance]",
                "  Build the randomizer: an ON input is routed to one random output (chance in percent).",
                "/lbr circuit <x> <y> <z> output <face> <strength> <weak|strong>",
                "  Retarget the output port; strength 0 passes the gate's value through.",
                "/lbr circuit <x> <y> <z> note add <note-x> <note-y> <colour> <text>",
                "  Pin a sticky note on the board; <colour> is a dye colour.",
                "/lbr circuit <x> <y> <z> note remove <slot>",
                "  Take the note in <slot> off the board.",
                "/lbr circuit <x> <y> <z> status",
                "  Report the microchip's circuit and its last live signals.",
                "/lbr circuit <x> <y> <z> debug",
                "  Read out every component's live inputs and output (the debugger).",
                "/lbr circuit <x> <y> <z> clear",
                "  Empty the microchip.",
            ] {
                say(host, line.to_owned());
            }
        }
        Action::Configure {
            pos,
            gate,
            inputs,
            output,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_gate(gate, &inputs, output) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: {} gate at {} {} {}: {}, output {}",
                    gate.label(),
                    pos[0],
                    pos[1],
                    pos[2],
                    inputs_phrase(&inputs),
                    output.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureLatch {
            pos,
            set,
            reset,
            output,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_latch(set, reset, output) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: RS NOR latch at {} {} {}: set {}, reset {}, output {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    set.name(),
                    reset.name(),
                    output.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureTFlipFlop { pos, input, output } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_t_flip_flop(input, output) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: T flip-flop at {} {} {}: input {}, output {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    input.name(),
                    output.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigurePulseThrottler {
            pos,
            input,
            output,
            throttler,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_pulse_throttler(input, output, throttler) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: pulse throttler at {} {} {}: input {}, output {}, {} ticks, {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    input.name(),
                    output.name(),
                    throttler.duration,
                    if throttler.signal_strength == 0 {
                        "passing the input's strength".to_owned()
                    } else {
                        format!("signal {}", throttler.signal_strength)
                    }
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureSequencer {
            pos,
            input,
            output,
            reset,
            sequencer,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_sequencer(input, reset, output, sequencer) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: sequencer at {} {} {}: input {}, output {}, {} mode, {} ticks, auto-reset {}, {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    input.name(),
                    output.name(),
                    sequencer.mode.name(),
                    sequencer.delay,
                    if sequencer.auto_reset { "on" } else { "off" },
                    match reset {
                        Some(face) => format!("reset port {}", face.name()),
                        None => "no reset port".to_owned(),
                    }
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureBattery {
            pos,
            output,
            battery,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = Circuit::with_battery(output, battery);
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: battery at {} {} {}: output {}, signal {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    output.name(),
                    battery.signal_strength
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureReader {
            pos,
            direction,
            output,
            reader,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_reader(direction, output, reader) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: reader at {} {} {}: reading {}, output {}, {} mode, {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    direction.name(),
                    output.name(),
                    reader.mode.name(),
                    match reader.mode {
                        ReaderMode::Item => format!(
                            "fill {} {}",
                            comparison_name(reader.comparison),
                            reader.fill_threshold.text()
                        ),
                        ReaderMode::Comparator => format!(
                            "signal {} {}",
                            comparison_name(reader.comparison),
                            reader.signal_threshold
                        ),
                    }
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureTag {
            pos,
            label,
            emitters,
            sensor,
            threshold,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_tag(&label, &emitters, sensor, threshold) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: tag at {} {} {}: label {}, {}, sensor {}, threshold {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    label,
                    faces_phrase("emitter", &emitters),
                    sensor.name(),
                    threshold
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureCalculator {
            pos,
            inputs,
            output,
            calculator,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_calculator(&inputs, output, calculator.mode) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: calculator at {} {} {}: {} inputs, {} mode, output {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    calculator.inputs,
                    calculator.mode.name(),
                    output.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureComparator {
            pos,
            inputs,
            output,
            comparator,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_comparator(&inputs, output, comparator) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: comparator at {} {} {}: {} inputs, {} mode, {} {}, output {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    comparator.inputs,
                    comparator.mode.name(),
                    comparison_name(comparator.comparison),
                    against_text(comparator.signal_strength),
                    output.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureSelector {
            pos,
            inputs,
            outputs,
            selector,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_selector(&inputs, &outputs, selector) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: selector at {} {} {}: {} inputs, {} outputs, {} mode, {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    inputs.len(),
                    outputs.len(),
                    selector.mode.name(),
                    if selector.pass_signal {
                        "passing the signal"
                    } else {
                        "outputting the index"
                    }
                ),
            );
            report_live(host, pos, &live);
        }
        Action::ConfigureRandomizer {
            pos,
            input,
            outputs,
            randomizer,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = match Circuit::with_randomizer(input, &outputs, randomizer) {
                Ok(circuit) => circuit,
                Err(error) => {
                    say(host, format!("lbr: {error}"));
                    return;
                }
            };
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                format!(
                    "lbr: randomizer at {} {} {}: {} outputs, chance {}%, input {}",
                    pos[0],
                    pos[1],
                    pos[2],
                    outputs.len(),
                    randomizer.chance,
                    input.name()
                ),
            );
            report_live(host, pos, &live);
        }
        Action::SetOutput {
            pos,
            face,
            strength,
            power_type,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let mut circuit = read_circuit(host, level, pos);
            if circuit.is_empty() {
                say(
                    host,
                    format!(
                        "lbr: the microchip at {} {} {} has no circuit",
                        pos[0], pos[1], pos[2]
                    ),
                );
                return;
            }
            if let Err(error) = circuit.set_output_port(face, strength, power_type) {
                say(host, format!("lbr: {error}"));
                return;
            }
            let live = write_circuit(host, level, pos, &circuit);
            say(
                host,
                if strength == 0 {
                    format!(
                        "lbr: the output port on {} passes its input through ({})",
                        face.name(),
                        power_name(power_type)
                    )
                } else {
                    format!(
                        "lbr: the output port on {} emits {} ({})",
                        face.name(),
                        strength,
                        power_name(power_type)
                    )
                },
            );
            report_live(host, pos, &live);
        }
        Action::Status { pos } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let circuit = read_circuit(host, level, pos);
            if circuit.is_empty() {
                say(
                    host,
                    format!(
                        "lbr: the microchip at {} {} {} has no circuit",
                        pos[0], pos[1], pos[2]
                    ),
                );
                return;
            }
            for line in describe(&circuit) {
                say(host, line);
            }
            // A readout must not write: `inspect` runs the same circuit maths
            // without storing the evaluated circuit or touching the faces.
            let live = inspect(host, level, pos).map_or_else(Live::dark, |(_, live)| live);
            report_live(host, pos, &live);
        }
        Action::Debug { pos } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let Some((circuit, live)) = inspect(host, level, pos) else {
                say(
                    host,
                    format!(
                        "lbr: the microchip at {} {} {} has no circuit",
                        pos[0], pos[1], pos[2]
                    ),
                );
                return;
            };
            // The debugger's board view: every component's live inputs and
            // output, over the saved circuit and the live power.
            for line in circuit.debug_lines(&live) {
                say(host, format!("lbr: {line}"));
            }
        }
        Action::Clear { pos } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            clear_circuit(host, level, pos);
            say(
                host,
                format!(
                    "lbr: cleared the microchip at {} {} {}",
                    pos[0], pos[1], pos[2]
                ),
            );
        }
        Action::AddNote {
            pos,
            x,
            y,
            color,
            text,
        } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let mut circuit = read_circuit(host, level, pos);
            match circuit.add_note(x, y, color, &text) {
                Ok(slot) => {
                    let live = commit_circuit(host, level, pos, &circuit);
                    say(
                        host,
                        format!(
                            "lbr: saved note {slot} at {x},{y} on the microchip at {} {} {}",
                            pos[0], pos[1], pos[2]
                        ),
                    );
                    report_live(host, pos, &live);
                }
                Err(error) => say(host, format!("lbr: {error}")),
            }
        }
        Action::RemoveNote { pos, slot } => {
            if !is_microchip_at(host, level, pos) {
                say(
                    host,
                    format!("lbr: no microchip at {} {} {}", pos[0], pos[1], pos[2]),
                );
                return;
            }
            let mut circuit = read_circuit(host, level, pos);
            match circuit.remove_note(slot) {
                Ok(()) => {
                    let live = commit_circuit(host, level, pos, &circuit);
                    say(
                        host,
                        format!(
                            "lbr: removed note {slot} from the microchip at {} {} {}",
                            pos[0], pos[1], pos[2]
                        ),
                    );
                    report_live(host, pos, &live);
                }
                Err(error) => say(host, format!("lbr: {error}")),
            }
        }
    }
}

/// The `/lbr ... and` command: store the circuit, evaluate it once and return what the faces see.
/// A component command replaces the components and the wires but keeps the board's notes:
/// upstream's notes are a separate container, edited independently of the logic.
fn write_circuit(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    circuit: &Circuit,
) -> Live {
    let mut circuit = circuit.clone();
    circuit.replace_notes(read_circuit(host, level, pos).notes().to_vec());
    commit_circuit(host, level, pos, &circuit)
}

/// Store `circuit` exactly as given (notes included), evaluate it once and return what
/// the faces see.
fn commit_circuit(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    circuit: &Circuit,
) -> Live {
    let mut circuit = circuit.clone();
    let reads = world_reads(host, level, pos, &circuit);
    let live = circuit.evaluate_with(face_signals(host, level, pos), &reads);
    let compound = circuit_compound(&circuit, &live);
    remember_power(pos, power_of_compound(&compound));
    write_microchip(host, level, pos, compound);
    sync_faces(host, level, pos, &live, true);
    live
}

fn clear_circuit(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if let Some(entity) = host.block_entity(level, pos) {
        let _ = entity.replace_data(host, Compound::new());
    }
    tags().forget((level, pos));
    remember_power(pos, Power::default());
    sync_faces(host, level, pos, &Live::dark(), true);
}

fn say(host: &mut dyn ServerHost, line: String) {
    let _ = host.commands().feedback(Text::literal(line));
}

/// "input north", "inputs north and south", "inputs north, south and west".
fn inputs_phrase(inputs: &[Face]) -> String {
    faces_phrase("input", inputs)
}

/// The same list under another noun: "emitter north", "emitters north and south".
fn faces_phrase(noun: &str, faces: &[Face]) -> String {
    let names: Vec<&str> = faces.iter().map(|face| face.name()).collect();
    let plural = format!("{noun}s");
    match names.as_slice() {
        [] => format!("no {plural}"),
        [one] => format!("{noun} {one}"),
        [first, second] => format!("{plural} {first} and {second}"),
        _ => {
            let (last, rest) = names.split_last().expect("a non-empty list");
            format!("{plural} {} and {last}", rest.join(", "))
        }
    }
}

fn report_live(host: &mut dyn ServerHost, pos: [i32; 3], live: &Live) {
    let mut parts = Vec::new();
    for face in Face::ALL {
        if live.active[face.index()] || live.power[face.index()] > 0 {
            parts.push(format!(
                "{}: in {} out {}",
                face.name(),
                live.inputs[face.index()],
                live.power[face.index()]
            ));
        }
    }
    if parts.is_empty() {
        parts.push("all faces dark".to_owned());
    }
    say(
        host,
        format!(
            "lbr: microchip at {} {} {}: {}",
            pos[0],
            pos[1],
            pos[2],
            parts.join(", ")
        ),
    );
}

/// The circuit's components and wires, one line each, for `/lbr ... status`.
fn describe(circuit: &Circuit) -> Vec<String> {
    let mut lines = Vec::new();
    for component in circuit.components() {
        lines.push(match &component.kind {
            ComponentKind::Io(config) => format!(
                "lbr: slot {}: I/O {} on {} (strength {}, {}, {}), output {}",
                component.slot,
                if config.input { "input" } else { "output" },
                config.face.name(),
                config.signal_strength,
                comparison_name(config.comparison),
                power_name(config.power_type),
                component.output
            ),
            ComponentKind::Gate(gate) => format!(
                "lbr: slot {}: {} gate with {} input{}, output {}",
                component.slot,
                gate.kind.label(),
                gate.inputs,
                if gate.inputs == 1 { "" } else { "s" },
                component.output
            ),
            ComponentKind::Latch => format!(
                "lbr: slot {}: RS NOR latch, output {}",
                component.slot, component.output
            ),
            ComponentKind::TFlipFlop => format!(
                "lbr: slot {}: T flip-flop, output {}",
                component.slot, component.output
            ),
            ComponentKind::PulseThrottler(config) => format!(
                "lbr: slot {}: pulse throttler ({} ticks, {}), output {}",
                component.slot,
                config.duration,
                if config.signal_strength == 0 {
                    "passing the input's strength".to_owned()
                } else {
                    format!("signal {}", config.signal_strength)
                },
                component.output
            ),
            ComponentKind::Sequencer(config) => format!(
                "lbr: slot {}: sequencer ({} mode, {} ticks, auto-reset {}, {}), output {}",
                component.slot,
                config.mode.name(),
                config.delay,
                if config.auto_reset { "on" } else { "off" },
                if config.reset_port {
                    "reset port"
                } else {
                    "no reset port"
                },
                component.output
            ),
            ComponentKind::Battery(config) => format!(
                "lbr: slot {}: battery (signal {}), output {}",
                component.slot, config.signal_strength, component.output
            ),
            ComponentKind::Reader(config) => format!(
                "lbr: slot {}: reader ({} mode, reading {}, {}, {}), output {}",
                component.slot,
                config.mode.name(),
                config.direction.name(),
                match config.mode {
                    ReaderMode::Item => format!("fill {}", config.fill_threshold.text()),
                    ReaderMode::Comparator => format!("signal {}", config.signal_threshold),
                },
                comparison_name(config.comparison),
                component.output
            ),
            ComponentKind::Tag(config) => format!(
                "lbr: slot {}: tag ({}, label {}{}), output {}",
                component.slot,
                config.mode.name(),
                config.label,
                match config.mode {
                    TagMode::Sensor => format!(
                        ", threshold {}{}",
                        config.threshold,
                        if config.global { ", global" } else { "" }
                    ),
                    TagMode::Emitter => String::new(),
                },
                component.output
            ),
            ComponentKind::Calculator(config) => format!(
                "lbr: slot {}: calculator ({} mode, {} inputs), output {}",
                component.slot,
                config.mode.name(),
                config.inputs,
                component.output
            ),
            ComponentKind::Comparator(config) => format!(
                "lbr: slot {}: comparator ({} mode, {} {}, {} inputs), output {}",
                component.slot,
                config.mode.name(),
                comparison_name(config.comparison),
                against_text(config.signal_strength),
                config.inputs,
                component.output
            ),
            ComponentKind::Selector(config) => format!(
                "lbr: slot {}: selector ({} mode, {} outputs, {}, selected port {}), output {}",
                component.slot,
                config.mode.name(),
                config.outputs,
                if config.pass_signal {
                    "passing the signal"
                } else {
                    "outputting the index"
                },
                component.selected,
                component.output
            ),
            ComponentKind::Randomizer(config) => format!(
                "lbr: slot {}: randomizer ({} outputs, chance {}%), output {}",
                component.slot, config.outputs, config.chance, component.output
            ),
        });
    }
    for wire in circuit.wires() {
        lines.push(format!(
            "lbr: wire {}#{} -> {}#{}",
            wire.output.slot, wire.output.index, wire.input.slot, wire.input.index
        ));
    }
    for note in circuit.notes() {
        lines.push(note.line());
    }
    lines
}

fn comparison_name(comparison: Comparison) -> &'static str {
    match comparison {
        Comparison::LessThanOrEqual => "at most",
        Comparison::Equal => "exactly",
        Comparison::GreaterThanOrEqual => "at least",
    }
}

/// A's name in a readout: its constant strength, or `A` when A is the first
/// input port (a signal strength of 0 passes it in).
fn against_text(signal_strength: u8) -> String {
    if signal_strength == 0 {
        "A".to_owned()
    } else {
        signal_strength.to_string()
    }
}

fn power_name(power: PowerType) -> &'static str {
    match power {
        PowerType::Weak => "weak",
        PowerType::Strong => "strong",
    }
}

fn comparison_code(comparison: Comparison) -> &'static str {
    match comparison {
        Comparison::LessThanOrEqual => "less_than_or_equal_to",
        Comparison::Equal => "equal_to",
        Comparison::GreaterThanOrEqual => "greater_than_or_equal_to",
    }
}

fn comparison_from(text: &str) -> Comparison {
    match text {
        "less_than_or_equal_to" => Comparison::LessThanOrEqual,
        "equal_to" => Comparison::Equal,
        _ => Comparison::GreaterThanOrEqual,
    }
}

fn power_code(power: PowerType) -> &'static str {
    match power {
        PowerType::Weak => "weak",
        PowerType::Strong => "strong",
    }
}

fn power_from(text: &str) -> PowerType {
    match text {
        "strong" => PowerType::Strong,
        _ => PowerType::Weak,
    }
}

// ---------------------------------------------------------------------------
// Directions
// ---------------------------------------------------------------------------

fn direction(face: Face) -> Direction {
    match face {
        Face::Down => Direction::Down,
        Face::Up => Direction::Up,
        Face::North => Direction::North,
        Face::South => Direction::South,
        Face::West => Direction::West,
        Face::East => Direction::East,
    }
}

fn to_face(direction: Direction) -> Face {
    match direction {
        Direction::Down => Face::Down,
        Direction::Up => Face::Up,
        Direction::North => Face::North,
        Direction::South => Face::South,
        Direction::West => Face::West,
        Direction::East => Face::East,
    }
}

fn offset([x, y, z]: [i32; 3], face: Face) -> [i32; 3] {
    match face {
        Face::Down => [x, y - 1, z],
        Face::Up => [x, y + 1, z],
        Face::North => [x, y, z - 1],
        Face::South => [x, y, z + 1],
        Face::West => [x - 1, y, z],
        Face::East => [x + 1, y, z],
    }
}

// ---------------------------------------------------------------------------
// The circuit's saved compound
// ---------------------------------------------------------------------------

/// The tag saved under `name`, by the plain name the game's own readers use.
fn field<'a>(nbt: &'a Compound, name: &str) -> Option<&'a Tag> {
    nbt.iter()
        .find(|(key, _)| key.to_string_lossy() == name)
        .map(|(_, tag)| tag)
}

/// The circuit as the saved compound: components, wires and the per-face power cache. Field names
/// follow upstream's codec where the slice has the concept (`components`, `wires`, `config`,
/// `output`, `slot`, `index`).
fn circuit_compound(circuit: &Circuit, live: &Live) -> Compound {
    let mut components = Vec::with_capacity(circuit.components().len());
    for component in circuit.components() {
        let mut entry = Compound::new();
        entry.insert("slot".into(), Tag::Int(component.slot));
        entry.insert("output".into(), Tag::Int(i32::from(component.output)));
        let mut config = Compound::new();
        match &component.kind {
            ComponentKind::Io(io) => {
                entry.insert("type".into(), Tag::String("io".into()));
                config.insert("input".into(), Tag::Byte(i8::from(io.input)));
                config.insert("direction".into(), Tag::String(io.face.name().into()));
                config.insert(
                    "signal_strength".into(),
                    Tag::Int(i32::from(io.signal_strength)),
                );
                config.insert(
                    "signal_comparison".into(),
                    Tag::String(comparison_code(io.comparison).into()),
                );
                config.insert(
                    "power_type".into(),
                    Tag::String(power_code(io.power_type).into()),
                );
            }
            ComponentKind::Gate(gate) => {
                entry.insert("type".into(), Tag::String(gate.kind.type_name().into()));
                // A NOT gate has no config upstream (`NOTGate`'s codec is colour and
                // output only); the multi-input gates save their port count.
                if gate.kind != GateKind::Not {
                    config.insert("input_count".into(), Tag::Int(i32::from(gate.inputs)));
                }
            }
            // `RSNORLatchConfig` is a unit codec: no config fields. The latch's
            // state is the component's own saved `output`, as upstream's codec
            // writes it.
            ComponentKind::Latch => {
                entry.insert("type".into(), Tag::String("rs_nor_latch".into()));
            }
            // `TFlipFlopConfig` is a unit codec too; its edge memory is the
            // component's saved `last_input`, beside `output` (upstream's
            // `TFlipFlop` map codec).
            ComponentKind::TFlipFlop => {
                entry.insert("type".into(), Tag::String("t_flip_flop".into()));
                entry.insert(
                    "last_input".into(),
                    Tag::Byte(i8::from(component.last_input)),
                );
            }
            // `PulseThrottlerConfig` saves the window length and the fixed strength;
            // the component saves its edge memory, its counter and its latched
            // signal beside `output` (upstream's `PulseThrottler` map codec).
            ComponentKind::PulseThrottler(throttler) => {
                entry.insert("type".into(), Tag::String("pulse_throttler".into()));
                config.insert("duration".into(), Tag::Long(i64::from(throttler.duration)));
                config.insert(
                    "signal_strength".into(),
                    Tag::Int(i32::from(throttler.signal_strength)),
                );
                entry.insert(
                    "last_input".into(),
                    Tag::Byte(i8::from(component.last_input)),
                );
                entry.insert(
                    "processed_ticks".into(),
                    Tag::Long(i64::from(component.processed_ticks)),
                );
                entry.insert(
                    "stored_signal".into(),
                    Tag::Int(i32::from(component.stored_signal)),
                );
            }
            // `LogicSequencerConfig` saves the mode, the delay, auto reset and the
            // reset port; the component saves its counter, the last ON input and
            // the output (upstream's `LogicSequencer` map codec).
            ComponentKind::Sequencer(sequencer) => {
                entry.insert("type".into(), Tag::String("sequencer".into()));
                config.insert("mode".into(), Tag::String(sequencer.mode.name().into()));
                config.insert("delay".into(), Tag::Long(i64::from(sequencer.delay)));
                config.insert(
                    "auto_reset".into(),
                    Tag::Byte(i8::from(sequencer.auto_reset)),
                );
                config.insert(
                    "reset_port".into(),
                    Tag::Byte(i8::from(sequencer.reset_port)),
                );
                entry.insert(
                    "processed_ticks".into(),
                    Tag::Long(i64::from(component.processed_ticks)),
                );
                entry.insert(
                    "last_input".into(),
                    Tag::Int(i32::from(component.stored_signal)),
                );
            }
            // `LogicBatteryConfig` saves only the emitted strength; the output
            // is the component's own saved field (upstream's `LogicBattery` map
            // codec).
            ComponentKind::Battery(battery) => {
                entry.insert("type".into(), Tag::String("battery".into()));
                config.insert(
                    "signal_strength".into(),
                    Tag::Int(i32::from(battery.signal_strength)),
                );
            }
            ComponentKind::Reader(reader) => {
                entry.insert("type".into(), Tag::String("reader".into()));
                config.insert("mode".into(), Tag::String(reader.mode.name().into()));
                config.insert(
                    "direction".into(),
                    Tag::String(reader.direction.name().into()),
                );
                config.insert(
                    "fill_threshold".into(),
                    Tag::String(reader.fill_threshold.text().as_str().into()),
                );
                config.insert(
                    "signal_threshold".into(),
                    Tag::Int(i32::from(reader.signal_threshold)),
                );
                config.insert(
                    "comparison".into(),
                    Tag::String(comparison_code(reader.comparison).into()),
                );
            }
            ComponentKind::Tag(tag) => {
                entry.insert("type".into(), Tag::String("tag".into()));
                config.insert(
                    "input".into(),
                    Tag::Byte(i8::from(tag.mode == TagMode::Sensor)),
                );
                config.insert("label".into(), Tag::String(tag.label.as_str().into()));
                config.insert("threshold".into(), Tag::Int(i32::from(tag.threshold)));
                config.insert("global".into(), Tag::Byte(i8::from(tag.global)));
            }
            // `LogicCalculatorConfig` saves the mode (a lowercase enum) and
            // the input count; the output is the component's own saved field
            // (upstream's `LogicCalculator` map codec).
            ComponentKind::Calculator(calculator) => {
                entry.insert("type".into(), Tag::String("calculator".into()));
                config.insert("mode".into(), Tag::String(calculator.mode.name().into()));
                config.insert("inputs".into(), Tag::Int(i32::from(calculator.inputs)));
            }
            // `LogicComparatorConfig` saves the accumulation mode, A (0 = passed
            // in), the comparison, the output override and the B count; the
            // output is the component's own saved field (upstream's
            // `LogicComparator` map codec).
            ComponentKind::Comparator(comparator) => {
                entry.insert("type".into(), Tag::String("comparator".into()));
                config.insert("mode".into(), Tag::String(comparator.mode.name().into()));
                config.insert(
                    "signal_strength".into(),
                    Tag::Int(i32::from(comparator.signal_strength)),
                );
                config.insert(
                    "signal_comparison".into(),
                    Tag::String(comparison_code(comparator.comparison).into()),
                );
                config.insert(
                    "output_override".into(),
                    Tag::Int(i32::from(comparator.output_override)),
                );
                config.insert("inputs".into(), Tag::Int(i32::from(comparator.inputs)));
            }
            // `LogicSelectorConfig` saves the mode, the output count and whether
            // it passes the signal; the component saves the selected port and
            // the output (upstream's `LogicSelector` map codec).
            ComponentKind::Selector(selector) => {
                entry.insert("type".into(), Tag::String("selector".into()));
                entry.insert("selected".into(), Tag::Int(i32::from(component.selected)));
                config.insert("mode".into(), Tag::String(selector.mode.name().into()));
                config.insert("outputs".into(), Tag::Int(i32::from(selector.outputs)));
                config.insert(
                    "pass_signal".into(),
                    Tag::Byte(i8::from(selector.pass_signal)),
                );
            }
            // `LogicRandomizerConfig` saves the output count and the chance
            // fraction; the component saves the drawn port (`outputIndex`, -1
            // for none) and the output (upstream's `LogicRandomizer` map codec).
            ComponentKind::Randomizer(randomizer) => {
                entry.insert("type".into(), Tag::String("randomizer".into()));
                entry.insert(
                    "outputIndex".into(),
                    Tag::Int(if component.selected == u8::MAX {
                        -1
                    } else {
                        i32::from(component.selected)
                    }),
                );
                config.insert("outputs".into(), Tag::Int(i32::from(randomizer.outputs)));
                // NBT floats are stored as their bits.
                config.insert(
                    "chance".into(),
                    Tag::Float(randomizer.chance_fraction().to_bits()),
                );
                // The draw source's state is the port's own field (upstream
                // keeps one shared in-memory `RandomSource`); saving it makes
                // the sequence advance across ticks and reloads.
                entry.insert(
                    "randomState".into(),
                    Tag::Int(component.rolls.state() as i32),
                );
            }
        }
        entry.insert("config".into(), Tag::Compound(config));
        components.push(Tag::Compound(entry));
    }
    let mut wires = Vec::with_capacity(circuit.wires().len());
    for wire in circuit.wires() {
        let mut entry = Compound::new();
        entry.insert("output".into(), Tag::Compound(port_to_nbt(wire.output)));
        entry.insert("input".into(), Tag::Compound(port_to_nbt(wire.input)));
        wires.push(Tag::Compound(entry));
    }
    // `MicrochipStickyNotes.CODEC`'s list, beside the components and the wires.
    let mut notes = Vec::with_capacity(circuit.notes().len());
    for note in circuit.notes() {
        let mut entry = Compound::new();
        entry.insert("slot".into(), Tag::Int(note.slot));
        entry.insert("x".into(), Tag::Int(note.x));
        entry.insert("y".into(), Tag::Int(note.y));
        entry.insert("color".into(), Tag::String(note.color.name().into()));
        entry.insert("note".into(), Tag::String(note.text.as_str().into()));
        entry.insert(
            "text_color".into(),
            Tag::String(note.text_color.name().into()),
        );
        entry.insert("editable".into(), Tag::Byte(i8::from(note.editable)));
        notes.push(Tag::Compound(entry));
    }
    let power: Vec<i32> = live.power.iter().map(|value| i32::from(*value)).collect();
    let strong: Vec<u8> = circuit
        .components()
        .iter()
        .filter_map(|component| match &component.kind {
            ComponentKind::Io(io) if !io.input => Some(*io),
            _ => None,
        })
        .fold(vec![0u8; FACE_COUNT], |mut strong, io| {
            let index = io.face.index();
            if strong[index] == 0 {
                strong[index] = u8::from(io.power_type == PowerType::Strong);
            }
            strong
        });
    let mut compound = Compound::new();
    compound.insert("version".into(), Tag::Int(FORMAT_VERSION));
    compound.insert("components".into(), Tag::List(components));
    compound.insert("wires".into(), Tag::List(wires));
    compound.insert("sticky_notes".into(), Tag::List(notes));
    compound.insert("power".into(), Tag::IntArray(power));
    compound.insert("strong".into(), Tag::ByteArray(strong));
    compound
}

/// One sticky note entry (`StickyNoteEntry.CODEC`), or `None` when it names no
/// colour or a position off the board: a tampered entry is skipped, never
/// half-loaded.
fn note_from_nbt(entry: &Compound) -> Option<StickyNote> {
    let slot = match field(entry, "slot")? {
        Tag::Int(slot) => *slot,
        _ => return None,
    };
    let x = match field(entry, "x")? {
        Tag::Int(x) => *x,
        _ => return None,
    };
    let y = match field(entry, "y")? {
        Tag::Int(y) => *y,
        _ => return None,
    };
    if x < 0 || y < 0 {
        return None;
    }
    let color = match field(entry, "color")? {
        Tag::String(color) => NoteColor::parse(color.to_string_lossy().as_str())?,
        _ => return None,
    };
    let text = match field(entry, "note") {
        Some(Tag::String(text)) => text.to_string_lossy(),
        _ => String::new(),
    };
    let text_color = match field(entry, "text_color") {
        Some(Tag::String(name)) => match NoteColor::parse(name.to_string_lossy().as_str()) {
            Some(parsed) => parsed,
            None => color.default_text_color(),
        },
        _ => color.default_text_color(),
    };
    let editable = match field(entry, "editable") {
        Some(Tag::Byte(value)) => *value != 0,
        _ => true,
    };
    Some(StickyNote {
        slot,
        x,
        y,
        color,
        text,
        text_color,
        editable,
    })
}

fn port_to_nbt(port: Port) -> Compound {
    let mut compound = Compound::new();
    compound.insert("slot".into(), Tag::Int(port.slot));
    compound.insert("index".into(), Tag::Int(i32::from(port.index)));
    compound
}

/// Read a circuit, skipping entries this slice cannot express. A tampered file gives an empty
/// board, never a panic.
fn circuit_from_nbt(compound: &Compound) -> Circuit {
    let mut circuit = Circuit::new();
    if let Some(Tag::List(entries)) = field(compound, "components") {
        for entry in entries {
            let Tag::Compound(entry) = entry else {
                continue;
            };
            if let Some(component) = component_from_nbt(entry) {
                circuit.push_component(component);
            }
        }
    }
    if let Some(Tag::List(entries)) = field(compound, "wires") {
        for entry in entries {
            let Tag::Compound(entry) = entry else {
                continue;
            };
            let (Some(output), Some(input)) = (
                field(entry, "output").and_then(port_from_nbt),
                field(entry, "input").and_then(port_from_nbt),
            ) else {
                continue;
            };
            let known = |slot: i32| {
                circuit
                    .components()
                    .iter()
                    .any(|component| component.slot == slot)
            };
            if known(output.slot) && known(input.slot) {
                circuit.push_wire(Wire { output, input });
            }
        }
    }
    if let Some(Tag::List(entries)) = field(compound, "sticky_notes") {
        for entry in entries {
            let Tag::Compound(entry) = entry else {
                continue;
            };
            let Some(note) = note_from_nbt(entry) else {
                continue;
            };
            // A slot is unique per board: a tampered duplicate is dropped.
            if !circuit.has_note_slot(note.slot) {
                circuit.push_note(note);
            }
        }
    }
    circuit
}

fn component_from_nbt(entry: &Compound) -> Option<Component> {
    let slot = match field(entry, "slot")? {
        Tag::Int(slot) => *slot,
        _ => return None,
    };
    let output = match field(entry, "output") {
        Some(Tag::Int(output)) => u8::try_from((*output).clamp(0, 15)).unwrap_or_default(),
        _ => 0,
    };
    let kind = match field(entry, "type")? {
        Tag::String(kind) if kind.to_string_lossy() == "io" => {
            let Some(Tag::Compound(config)) = field(entry, "config") else {
                return None;
            };
            let face = match field(config, "direction") {
                Some(Tag::String(face)) => Face::parse(face.to_string_lossy().as_str())?,
                _ => Face::North,
            };
            let input = matches!(field(config, "input"), Some(Tag::Byte(value)) if *value != 0);
            let signal_strength = match field(config, "signal_strength") {
                Some(Tag::Int(strength)) => u8::try_from((*strength).clamp(0, 15)).unwrap_or(1),
                _ => 1,
            };
            let comparison = match field(config, "signal_comparison") {
                Some(Tag::String(comparison)) => {
                    comparison_from(comparison.to_string_lossy().as_str())
                }
                _ => Comparison::GreaterThanOrEqual,
            };
            let power_type = match field(config, "power_type") {
                Some(Tag::String(power)) => power_from(power.to_string_lossy().as_str()),
                _ => PowerType::Weak,
            };
            ComponentKind::Io(IoConfig {
                input,
                face,
                signal_strength,
                comparison,
                power_type,
            })
        }
        Tag::String(kind) => {
            let names = kind.to_string_lossy();
            if names == "rs_nor_latch" {
                let mut component = Component::new(slot, ComponentKind::Latch);
                component.output = output;
                return Some(component);
            }
            if names == "t_flip_flop" {
                let mut component = Component::new(slot, ComponentKind::TFlipFlop);
                component.output = output;
                component.last_input =
                    matches!(field(entry, "last_input"), Some(Tag::Byte(value)) if *value != 0);
                return Some(component);
            }
            if names == "pulse_throttler" {
                let (duration, signal_strength) = match field(entry, "config") {
                    Some(Tag::Compound(config)) => (
                        match field(config, "duration") {
                            Some(Tag::Long(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                            Some(Tag::Int(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                            _ => PulseThrottler::DEFAULT.duration,
                        },
                        match field(config, "signal_strength") {
                            Some(Tag::Int(strength)) => {
                                u8::try_from((*strength).clamp(0, 15)).unwrap_or_default()
                            }
                            _ => PulseThrottler::DEFAULT.signal_strength,
                        },
                    ),
                    _ => (
                        PulseThrottler::DEFAULT.duration,
                        PulseThrottler::DEFAULT.signal_strength,
                    ),
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::PulseThrottler(PulseThrottler {
                        duration,
                        signal_strength,
                    }),
                );
                component.output = output;
                component.last_input =
                    matches!(field(entry, "last_input"), Some(Tag::Byte(value)) if *value != 0);
                component.processed_ticks = match field(entry, "processed_ticks") {
                    Some(Tag::Long(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                    Some(Tag::Int(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                    _ => 0,
                };
                component.stored_signal = match field(entry, "stored_signal") {
                    Some(Tag::Int(signal)) => {
                        u8::try_from((*signal).clamp(0, 15)).unwrap_or_default()
                    }
                    _ => 0,
                };
                return Some(component);
            }
            if names == "sequencer" {
                let (mode, delay, auto_reset, reset_port) = match field(entry, "config") {
                    Some(Tag::Compound(config)) => (
                        match field(config, "mode") {
                            Some(Tag::String(mode)) => {
                                SequencerMode::parse(mode.to_string_lossy().as_str())
                                    .unwrap_or(Sequencer::DEFAULT.mode)
                            }
                            _ => Sequencer::DEFAULT.mode,
                        },
                        match field(config, "delay") {
                            Some(Tag::Long(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                            Some(Tag::Int(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                            _ => Sequencer::DEFAULT.delay,
                        },
                        matches!(field(config, "auto_reset"), Some(Tag::Byte(value)) if *value != 0),
                        matches!(field(config, "reset_port"), Some(Tag::Byte(value)) if *value != 0),
                    ),
                    _ => (
                        Sequencer::DEFAULT.mode,
                        Sequencer::DEFAULT.delay,
                        false,
                        false,
                    ),
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Sequencer(Sequencer {
                        mode,
                        delay,
                        auto_reset,
                        reset_port,
                    }),
                );
                component.output = output;
                component.processed_ticks = match field(entry, "processed_ticks") {
                    Some(Tag::Long(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                    Some(Tag::Int(ticks)) => u32::try_from(*ticks).unwrap_or_default(),
                    _ => 0,
                };
                component.stored_signal = match field(entry, "last_input") {
                    Some(Tag::Int(signal)) => {
                        u8::try_from((*signal).clamp(0, 15)).unwrap_or_default()
                    }
                    Some(Tag::Byte(signal)) => {
                        u8::try_from((*signal).clamp(0, 15)).unwrap_or_default()
                    }
                    _ => 0,
                };
                return Some(component);
            }
            if names == "battery" {
                let signal_strength = match field(entry, "config") {
                    Some(Tag::Compound(config)) => match field(config, "signal_strength") {
                        Some(Tag::Int(strength)) => u8::try_from((*strength).clamp(0, 15))
                            .unwrap_or(Battery::DEFAULT.signal_strength),
                        _ => Battery::DEFAULT.signal_strength,
                    },
                    _ => Battery::DEFAULT.signal_strength,
                };
                let mut component =
                    Component::new(slot, ComponentKind::Battery(Battery::new(signal_strength)));
                component.output = output;
                return Some(component);
            }
            if names == "reader" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let mode = match read("mode") {
                    Some(Tag::String(mode)) => ReaderMode::parse(mode.to_string_lossy().as_str())
                        .unwrap_or(Reader::DEFAULT.mode),
                    _ => Reader::DEFAULT.mode,
                };
                let direction = match read("direction") {
                    Some(Tag::String(face)) => Face::parse(face.to_string_lossy().as_str())
                        .unwrap_or(Reader::DEFAULT.direction),
                    _ => Reader::DEFAULT.direction,
                };
                let fill_threshold = match read("fill_threshold") {
                    Some(Tag::String(text)) => {
                        FillThreshold::parse(text.to_string_lossy().as_str())
                            .unwrap_or(Reader::DEFAULT.fill_threshold)
                    }
                    _ => Reader::DEFAULT.fill_threshold,
                };
                let signal_threshold = match read("signal_threshold") {
                    Some(Tag::Int(signal)) => u8::try_from(
                        (*signal)
                            .clamp(i32::from(Reader::MIN_SIGNAL), i32::from(Reader::MAX_SIGNAL)),
                    )
                    .unwrap_or(Reader::DEFAULT.signal_threshold),
                    _ => Reader::DEFAULT.signal_threshold,
                };
                let comparison = match read("comparison") {
                    Some(Tag::String(comparison)) => {
                        comparison_from(comparison.to_string_lossy().as_str())
                    }
                    _ => Reader::DEFAULT.comparison,
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Reader(Reader {
                        mode,
                        direction,
                        fill_threshold,
                        signal_threshold,
                        comparison,
                    }),
                );
                component.output = output;
                return Some(component);
            }
            if names == "tag" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let mode = match read("input") {
                    Some(Tag::Byte(value)) if *value != 0 => TagMode::Sensor,
                    Some(Tag::Byte(_)) => TagMode::Emitter,
                    _ => TagConfig::DEFAULT.mode,
                };
                let label = match read("label") {
                    Some(Tag::String(label)) => label.to_string_lossy(),
                    _ => TagConfig::DEFAULT.label.clone(),
                };
                let threshold = match read("threshold") {
                    Some(Tag::Int(value)) => u8::try_from((*value).clamp(
                        i32::from(TagConfig::MIN_THRESHOLD),
                        i32::from(TagConfig::MAX_THRESHOLD),
                    ))
                    .unwrap_or(TagConfig::DEFAULT.threshold),
                    _ => TagConfig::DEFAULT.threshold,
                };
                let global = matches!(read("global"), Some(Tag::Byte(value)) if *value != 0);
                let mut component = Component::new(
                    slot,
                    ComponentKind::Tag(TagConfig {
                        mode,
                        label,
                        threshold,
                        global,
                    }),
                );
                component.output = output;
                return Some(component);
            }
            if names == "calculator" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let mode = match read("mode") {
                    Some(Tag::String(mode)) => {
                        CalculatorMode::parse(mode.to_string_lossy().as_str())
                            .unwrap_or(Calculator::DEFAULT.mode)
                    }
                    _ => Calculator::DEFAULT.mode,
                };
                let inputs = match read("inputs") {
                    Some(Tag::Int(inputs)) => u8::try_from((*inputs).clamp(
                        i32::from(Calculator::MIN_INPUTS),
                        i32::from(Calculator::MAX_INPUTS),
                    ))
                    .unwrap_or(Calculator::DEFAULT.inputs),
                    _ => Calculator::DEFAULT.inputs,
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Calculator(Calculator::new(mode, inputs)),
                );
                component.output = output;
                return Some(component);
            }
            if names == "comparator" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let mode = match read("mode") {
                    Some(Tag::String(mode)) => {
                        AccumulationMode::parse(mode.to_string_lossy().as_str())
                            .unwrap_or(Comparator::DEFAULT.mode)
                    }
                    _ => Comparator::DEFAULT.mode,
                };
                let signal_strength = match read("signal_strength") {
                    Some(Tag::Int(value)) => u8::try_from((*value).clamp(0, 15))
                        .unwrap_or(Comparator::DEFAULT.signal_strength),
                    _ => Comparator::DEFAULT.signal_strength,
                };
                let comparison = match read("signal_comparison") {
                    Some(Tag::String(comparison)) => {
                        comparison_from(comparison.to_string_lossy().as_str())
                    }
                    _ => Comparator::DEFAULT.comparison,
                };
                let output_override = match read("output_override") {
                    Some(Tag::Int(value)) => u8::try_from((*value).clamp(0, 15)).unwrap_or(0),
                    _ => Comparator::DEFAULT.output_override,
                };
                let inputs = match read("inputs") {
                    Some(Tag::Int(inputs)) => u8::try_from((*inputs).clamp(
                        i32::from(Comparator::MIN_INPUTS),
                        i32::from(Comparator::MAX_INPUTS),
                    ))
                    .unwrap_or(Comparator::DEFAULT.inputs),
                    _ => Comparator::DEFAULT.inputs,
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Comparator(Comparator {
                        mode,
                        signal_strength,
                        comparison,
                        output_override,
                        inputs,
                    }),
                );
                component.output = output;
                return Some(component);
            }
            if names == "selector" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let mode = match read("mode") {
                    Some(Tag::String(mode)) => SelectorMode::parse(mode.to_string_lossy().as_str())
                        .unwrap_or(Selector::DEFAULT.mode),
                    _ => Selector::DEFAULT.mode,
                };
                let outputs = match read("outputs") {
                    Some(Tag::Int(outputs)) => u8::try_from((*outputs).clamp(
                        i32::from(Selector::MIN_OUTPUTS),
                        i32::from(Selector::MAX_OUTPUTS),
                    ))
                    .unwrap_or(Selector::DEFAULT.outputs),
                    _ => Selector::DEFAULT.outputs,
                };
                let pass_signal = match read("pass_signal") {
                    Some(Tag::Byte(value)) => *value != 0,
                    _ => Selector::DEFAULT.pass_signal,
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Selector(Selector {
                        mode,
                        outputs,
                        pass_signal,
                    }),
                );
                component.output = output;
                component.selected = match field(entry, "selected") {
                    Some(Tag::Int(selected)) => {
                        u8::try_from((*selected).clamp(0, 255)).unwrap_or_default()
                    }
                    _ => 0,
                };
                return Some(component);
            }
            if names == "randomizer" {
                let config = field(entry, "config");
                let read = |name: &str| match config {
                    Some(Tag::Compound(config)) => field(config, name),
                    _ => None,
                };
                let outputs = match read("outputs") {
                    Some(Tag::Int(outputs)) => u8::try_from((*outputs).clamp(
                        i32::from(Randomizer::MIN_OUTPUTS),
                        i32::from(Randomizer::MAX_OUTPUTS),
                    ))
                    .unwrap_or(Randomizer::DEFAULT.outputs),
                    _ => Randomizer::DEFAULT.outputs,
                };
                // The codec's chance is the 0.0..=1.0 fraction; the port keeps
                // the menu slider's percent granularity.
                let chance = match read("chance") {
                    Some(Tag::Float(bits)) => {
                        (f32::from_bits(*bits).clamp(0.0, 1.0) * 100.0).round() as u8
                    }
                    Some(Tag::Int(chance)) => {
                        u8::try_from((*chance).clamp(0, 100)).unwrap_or_default()
                    }
                    _ => Randomizer::DEFAULT.chance,
                };
                let mut component = Component::new(
                    slot,
                    ComponentKind::Randomizer(Randomizer { outputs, chance }),
                );
                component.output = output;
                component.selected = match field(entry, "outputIndex") {
                    Some(Tag::Int(index)) if *index >= 0 => {
                        u8::try_from((*index).clamp(0, 9)).unwrap_or_default()
                    }
                    _ => u8::MAX,
                };
                component.rolls = Rolls::new(match field(entry, "randomState") {
                    Some(Tag::Int(state)) => *state as u32,
                    _ => component.rolls.state(),
                });
                return Some(component);
            }
            let gate_kind = GateKind::from_type(names.as_str())?;
            let inputs = if gate_kind == GateKind::Not {
                1
            } else {
                match field(entry, "config") {
                    Some(Tag::Compound(config)) => match field(config, "input_count") {
                        Some(Tag::Int(inputs)) => {
                            u8::try_from((*inputs).clamp(0, 255)).unwrap_or(GateKind::MIN_INPUTS)
                        }
                        _ => GateKind::MIN_INPUTS,
                    },
                    _ => GateKind::MIN_INPUTS,
                }
            };
            ComponentKind::Gate(Gate::new(gate_kind, inputs))
        }
        _ => return None,
    };
    let mut component = Component::new(slot, kind);
    component.output = output;
    Some(component)
}

fn port_from_nbt(tag: &Tag) -> Option<Port> {
    let Tag::Compound(compound) = tag else {
        return None;
    };
    let slot = match field(compound, "slot")? {
        Tag::Int(slot) => *slot,
        _ => return None,
    };
    let index = match field(compound, "index")? {
        Tag::Int(index) => u8::try_from((*index).clamp(0, 255)).unwrap_or_default(),
        _ => return None,
    };
    Some(Port { slot, index })
}

// ---------------------------------------------------------------------------
// World lifecycle
// ---------------------------------------------------------------------------

/// A world opened or closed: the registered positions belong to the world that is going away
/// (`morered`'s `world_lifecycle` finding).
pub fn world_lifecycle(_event: &mut WorldLifecycleEvent<'_>) {
    *registry() = None;
    *tags() = TagTable::empty();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{FillThreshold, Reader, ReaderMode};

    fn io_circuit() -> Circuit {
        Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("distinct faces")
    }

    fn live_with(power: [u8; FACE_COUNT]) -> Live {
        let mut live = Live::dark();
        live.power = power;
        live
    }

    #[test]
    fn a_circuit_round_trips_through_the_saved_compound() {
        let mut circuit = io_circuit();
        let live = circuit.evaluate({
            let mut inputs = [0u8; FACE_COUNT];
            inputs[Face::North.index()] = 15;
            inputs[Face::South.index()] = 5;
            inputs
        });
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(read, circuit, "components and wires survive a save");
        assert_eq!(
            read.power(),
            circuit.power(),
            "the power cache is rebuilt from the components"
        );
    }

    /// A broken chip's drop carries its saved board: the vanilla
    /// `minecraft:block_entity_data` component names the chip's block entity type and holds the
    /// circuit, so placement reads it back. A chip with no circuit carries nothing.
    #[test]
    fn a_broken_microchip_carries_its_saved_circuit_on_its_drop() {
        let mut circuit = io_circuit();
        let live = circuit.evaluate({
            let mut inputs = [0u8; FACE_COUNT];
            inputs[Face::North.index()] = 15;
            inputs[Face::South.index()] = 15;
            inputs
        });
        let saved = circuit_compound(&circuit, &live);
        let patch = microchip_drop_patch(&saved).expect("a chip with a circuit carries it");
        let component = field(&patch, BLOCK_ENTITY_DATA).expect("the vanilla component");
        let Tag::Compound(payload) = component else {
            panic!("block_entity_data is a compound");
        };
        let Some(Tag::String(id)) = field(payload, "id") else {
            panic!("the payload's id is a string");
        };
        assert_eq!(id.to_string_lossy(), BLOCK_ENTITY_TYPE_ID);
        let carried = field(payload, CIRCUIT_TAG).expect("the circuit travels");
        let Tag::Compound(carried) = carried else {
            panic!("the circuit is a compound");
        };
        assert_eq!(circuit_from_nbt(carried), circuit, "the board reads back");
        assert_eq!(
            power_of_compound(carried),
            power_of_compound(&saved),
            "the power cache travels with it"
        );
        assert!(microchip_drop_patch(&Compound::new()).is_none());
        let cleared = circuit_compound(&Circuit::new(), &Live::dark());
        assert!(
            microchip_drop_patch(&cleared).is_none(),
            "an empty circuit is not a board"
        );
    }

    /// Every gate's own type name and port count survive a save and a reload, so
    /// a later slice reads the board 0.2.2 wrote.
    #[test]
    fn every_gate_round_trips_through_the_saved_compound() {
        for kind in GateKind::ALL {
            let inputs: &[Face] = if kind == GateKind::Not {
                &[Face::North]
            } else {
                &[Face::North, Face::South, Face::West]
            };
            let mut circuit = Circuit::with_gate(kind, inputs, Face::East).expect("distinct faces");
            let live = circuit.evaluate({
                let mut signals = [0u8; FACE_COUNT];
                signals[Face::North.index()] = 15;
                signals
            });
            let compound = circuit_compound(&circuit, &live);
            let read = circuit_from_nbt(&compound);
            assert_eq!(read, circuit, "{} survives a save", kind.name());
            assert!(
                read.components().iter().any(|component| matches!(
                    &component.kind,
                    ComponentKind::Gate(gate) if gate.kind == kind
                )),
                "{} keeps its kind",
                kind.name()
            );
        }
    }

    /// The RS NOR latch's type and held state survive a save and a reload:
    /// `output` is the state upstream's codec stores.
    #[test]
    fn a_latch_round_trips_through_the_saved_compound() {
        let mut circuit =
            Circuit::with_latch(Face::North, Face::South, Face::East).expect("distinct faces");
        let live = circuit.evaluate({
            let mut signals = [0u8; FACE_COUNT];
            signals[Face::North.index()] = 7;
            signals
        });
        assert_eq!(
            live.power[Face::East.index()],
            15,
            "the output port emits its fixed strength"
        );
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the latch and its held output survive a save"
        );
        let latch = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Latch))
            .expect("the latch is saved");
        assert_eq!(latch.output, 7, "the held set value is the saved output");
    }

    /// The latch's typed command form and its readout.
    #[test]
    fn the_typed_latch_command_builds_the_latch() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("latch".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureLatch {
                pos: [0, 64, 0],
                set: Face::North,
                reset: Face::South,
                output: Face::East,
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("latch".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit =
            Circuit::with_latch(Face::North, Face::South, Face::East).expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 2: RS NOR latch, output 0"),
            "{lines:?}"
        );
    }

    /// The T flip-flop's type, edge memory and stored output survive a save and
    /// a reload: `last_input` and `output` are the state upstream's codec stores.
    #[test]
    fn a_t_flip_flop_round_trips_through_the_saved_compound() {
        let mut circuit =
            Circuit::with_t_flip_flop(Face::North, Face::East).expect("distinct faces");
        let live = circuit.evaluate({
            let mut signals = [0u8; FACE_COUNT];
            signals[Face::North.index()] = 7;
            signals
        });
        assert_eq!(
            live.power[Face::East.index()],
            15,
            "the output port emits its fixed strength"
        );
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the flip-flop, its edge memory and output survive a save"
        );
        let tff = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::TFlipFlop))
            .expect("the flip-flop is saved");
        assert_eq!(tff.output, 7, "the stored analog value is the saved output");
        assert!(tff.last_input, "the edge memory is saved");
    }

    /// The T flip-flop's typed command form and its readout.
    #[test]
    fn the_typed_tff_command_builds_the_t_flip_flop() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("tff".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureTFlipFlop {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("tff".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_t_flip_flop(Face::North, Face::East).expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 1: T flip-flop, output 0"),
            "{lines:?}"
        );
    }

    /// The pulse throttler's type, config, counter, edge memory and latched
    /// signal survive a save and a reload: upstream's codec saves all five.
    #[test]
    fn a_pulse_throttler_round_trips_through_the_saved_compound() {
        let mut circuit = Circuit::with_pulse_throttler(
            Face::North,
            Face::East,
            PulseThrottler {
                duration: 10,
                signal_strength: 7,
            },
        )
        .expect("distinct faces");
        let input = {
            let mut signals = [0u8; FACE_COUNT];
            signals[Face::North.index()] = 5;
            signals
        };
        let mut live = Live::dark();
        for _ in 0..4 {
            live = circuit.evaluate(input);
        }
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the throttler, its counter, its edge memory and its signal survive a save"
        );
        let throttler = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::PulseThrottler(_)))
            .expect("the throttler is saved");
        assert_eq!(throttler.output, 7, "the configured strength is the output");
        assert_eq!(throttler.processed_ticks, 4, "the window counter is saved");
        assert_eq!(throttler.stored_signal, 5, "the latched input is saved");
        assert!(throttler.last_input, "the edge memory is saved");
    }

    /// The pulse throttler's typed command form and its readout.
    #[test]
    fn the_typed_throttle_command_builds_the_pulse_throttler() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("throttle".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east 20 9".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigurePulseThrottler {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
                throttler: PulseThrottler {
                    duration: 20,
                    signal_strength: 9,
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("throttle".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east ten".to_owned())
                    ),
                ],
            ),
            Err(CommandError::BadDuration("ten".to_owned()))
        );
        let circuit = Circuit::with_pulse_throttler(
            Face::North,
            Face::East,
            PulseThrottler {
                duration: 20,
                signal_strength: 9,
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 1: pulse throttler (20 ticks, signal 9), output 0"),
            "{lines:?}"
        );
    }

    /// The sequencer's type, config, counter, last ON input and output survive a
    /// save and a reload: upstream's codec saves them all.
    #[test]
    fn a_sequencer_round_trips_through_the_saved_compound() {
        let mut circuit = Circuit::with_sequencer(
            Face::North,
            Some(Face::South),
            Face::East,
            Sequencer {
                mode: SequencerMode::Counter,
                delay: 10,
                auto_reset: true,
                reset_port: true,
            },
        )
        .expect("distinct faces");
        let input = {
            let mut signals = [0u8; FACE_COUNT];
            signals[Face::North.index()] = 7;
            signals
        };
        let mut live = Live::dark();
        for _ in 0..4 {
            live = circuit.evaluate(input);
        }
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the sequencer, its counter and its last input survive a save"
        );
        let sequencer = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Sequencer(_)))
            .expect("the sequencer is saved");
        assert_eq!(sequencer.processed_ticks, 4, "the counter is saved");
        assert_eq!(sequencer.stored_signal, 7, "the last ON input is saved");
    }

    /// The sequencer's typed command form and its readout.
    #[test]
    fn the_typed_sequencer_command_builds_the_sequencer() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("sequencer".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east 10 counter on south".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureSequencer {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
                reset: Some(Face::South),
                sequencer: Sequencer {
                    mode: SequencerMode::Counter,
                    delay: 10,
                    auto_reset: true,
                    reset_port: true,
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("sequencer".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_sequencer(
            Face::North,
            None,
            Face::East,
            Sequencer {
                delay: 10,
                ..Sequencer::DEFAULT
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines.iter().any(|line| line
                == "lbr: slot 1: sequencer (weak mode, 10 ticks, auto-reset off, no reset port), output 0"),
            "{lines:?}"
        );
    }

    /// The battery's type, config and output survive a save and a reload.
    #[test]
    fn a_battery_round_trips_through_the_saved_compound() {
        let mut circuit = Circuit::with_battery(Face::East, Battery::new(9));
        let live = circuit.evaluate([0; FACE_COUNT]);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(read, circuit, "the battery and its strength survive a save");
        let battery = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Battery(_)))
            .expect("the battery is saved");
        assert_eq!(
            battery.output, 9,
            "the emitted strength is the saved output"
        );
    }

    /// The battery's typed command form and its readout.
    #[test]
    fn the_typed_battery_command_builds_the_battery() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("battery".to_owned())),
                    argument("faces", CommandArgumentValue::String("east 9".to_owned())),
                ],
            ),
            Ok(Action::ConfigureBattery {
                pos: [0, 64, 0],
                output: Face::East,
                battery: Battery::new(9),
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("battery".to_owned())),
                    argument("faces", CommandArgumentValue::String("east 16".to_owned())),
                ],
            ),
            Err(CommandError::BadStrength("16".to_owned()))
        );
        let circuit = Circuit::with_battery(Face::East, Battery::new(9));
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 0: battery (signal 9), output 0"),
            "{lines:?}"
        );
    }

    /// The reader's type, config and output survive a save and a reload.
    #[test]
    fn a_reader_round_trips_through_the_saved_compound() {
        let reader = Reader {
            mode: ReaderMode::Comparator,
            direction: Face::West,
            signal_threshold: 5,
            comparison: Comparison::LessThanOrEqual,
            ..Reader::DEFAULT
        };
        let mut circuit =
            Circuit::with_reader(Face::West, Face::East, reader).expect("distinct faces");
        let live = circuit.evaluate([0; FACE_COUNT]);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(read, circuit, "the reader and its config survive a save");
        let saved = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Reader(_)))
            .expect("the reader is saved");
        assert!(
            matches!(
                saved.kind,
                ComponentKind::Reader(reader)
                    if reader == Reader { direction: Face::West, ..reader_config() }
            ),
            "the direction, mode, threshold and comparison are the saved config"
        );
    }

    /// The reader's typed command form and its readout.
    #[test]
    fn the_typed_reader_command_builds_the_reader() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("reader".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("west east comparator".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureReader {
                pos: [0, 64, 0],
                direction: Face::West,
                output: Face::East,
                reader: Reader {
                    direction: Face::West,
                    mode: ReaderMode::Comparator,
                    ..Reader::DEFAULT
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("reader".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("west east item 50% >=".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureReader {
                pos: [0, 64, 0],
                direction: Face::West,
                output: Face::East,
                reader: Reader {
                    direction: Face::West,
                    fill_threshold: FillThreshold::Percentage(5_000),
                    ..Reader::DEFAULT
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("reader".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("west east fluid".to_owned())
                    ),
                ],
            ),
            Err(CommandError::UnknownReaderMode("fluid".to_owned()))
        );
        let circuit = Circuit::with_reader(
            Face::West,
            Face::East,
            Reader {
                mode: ReaderMode::Comparator,
                ..Reader::DEFAULT
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines.iter().any(|line| line
                == "lbr: slot 0: reader (comparator mode, reading west, signal 1, at least), output 0"),
            "{lines:?}"
        );
    }

    fn reader_config() -> Reader {
        Reader {
            mode: ReaderMode::Comparator,
            direction: Face::West,
            signal_threshold: 5,
            comparison: Comparison::LessThanOrEqual,
            ..Reader::DEFAULT
        }
    }

    /// The tag's two modes and their config survive a save and a reload: the
    /// mode (the codec's `input`), the label, the threshold and the global flag.
    #[test]
    fn a_tag_round_trips_through_the_saved_compound() {
        let mut circuit =
            Circuit::with_tag("red", &[Face::North], Face::East, 2).expect("distinct faces");
        let live = circuit.evaluate([0; FACE_COUNT]);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "both tag modes and their config survive a save"
        );
        let sensor = read
            .components()
            .iter()
            .find(|component| {
                matches!(&component.kind, ComponentKind::Tag(config) if config.mode == TagMode::Sensor)
            })
            .expect("the sensor is saved");
        assert!(
            matches!(
                &sensor.kind,
                ComponentKind::Tag(config)
                    if config.threshold == 2 && config.label == "red" && !config.global
            ),
            "{:?}",
            sensor.kind
        );
        let emitter = read
            .components()
            .iter()
            .find(|component| {
                matches!(&component.kind, ComponentKind::Tag(config) if config.mode == TagMode::Emitter)
            })
            .expect("the emitter is saved");
        assert!(matches!(
            &emitter.kind,
            ComponentKind::Tag(config) if config.label == "red"
        ));
    }

    /// The tag's typed command form and its readout.
    #[test]
    fn the_typed_tag_command_builds_the_tag() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("tag".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("red north east".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureTag {
                pos: [0, 64, 0],
                label: "red".to_owned(),
                emitters: vec![Face::North],
                sensor: Face::East,
                threshold: 1,
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("tag".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("red north north".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit =
            Circuit::with_tag("red", &[Face::North], Face::East, 1).expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 1: tag (emitter, label red), output 0"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 2: tag (sensor, label red, threshold 1), output 0"),
            "{lines:?}"
        );
    }

    /// The calculator's config and its saved output survive a save and a
    /// reload: the mode (a lowercase enum) and the input count.
    #[test]
    fn a_calculator_round_trips_through_the_saved_compound() {
        let mut circuit = Circuit::with_calculator(
            &[Face::North, Face::South, Face::West],
            Face::East,
            CalculatorMode::Subtraction,
        )
        .expect("distinct faces");
        let live = circuit.evaluate([0; FACE_COUNT]);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the calculator and its config survive a save"
        );
        let calculator = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Calculator(_)))
            .expect("the calculator is saved");
        assert!(
            matches!(
                &calculator.kind,
                ComponentKind::Calculator(config)
                    if config.mode == CalculatorMode::Subtraction && config.inputs == 3
            ),
            "{:?}",
            calculator.kind
        );
    }

    /// The calculator's typed command form and its readout.
    #[test]
    fn the_typed_calculator_command_builds_the_calculator() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("calculator".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east subtraction".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureCalculator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                output: Face::East,
                calculator: Calculator::new(CalculatorMode::Subtraction, 2),
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("calculator".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_calculator(
            &[Face::North, Face::South],
            Face::East,
            CalculatorMode::Addition,
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 2: calculator (addition mode, 2 inputs), output 0"),
            "{lines:?}"
        );
    }

    /// The comparator's config and its saved output survive a save and a
    /// reload: the accumulation mode, A, the comparison, the override and the
    /// B count.
    #[test]
    fn a_comparator_round_trips_through_the_saved_compound() {
        let comparator = Comparator {
            mode: AccumulationMode::Any,
            signal_strength: 5,
            comparison: Comparison::LessThanOrEqual,
            output_override: 7,
            ..Comparator::new(2)
        };
        let mut circuit =
            Circuit::with_comparator(&[Face::North, Face::South], Face::East, comparator)
                .expect("distinct faces");
        let live = circuit.evaluate([0; FACE_COUNT]);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(
            read, circuit,
            "the comparator and its config survive a save"
        );
        let comparator = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Comparator(_)))
            .expect("the comparator is saved");
        assert!(
            matches!(
                &comparator.kind,
                ComponentKind::Comparator(config)
                    if config.mode == AccumulationMode::Any
                        && config.signal_strength == 5
                        && config.comparison == Comparison::LessThanOrEqual
                        && config.output_override == 7
                        && config.inputs == 2
            ),
            "{:?}",
            comparator.kind
        );
    }

    /// The comparator's typed command form and its readout.
    #[test]
    fn the_typed_comparator_command_builds_the_comparator() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("comparator".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east 5 any >=".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureComparator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                output: Face::East,
                comparator: Comparator {
                    mode: AccumulationMode::Any,
                    signal_strength: 5,
                    comparison: Comparison::GreaterThanOrEqual,
                    output_override: 0,
                    inputs: 2,
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("comparator".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_comparator(
            &[Face::North, Face::South],
            Face::East,
            Comparator {
                signal_strength: 5,
                ..Comparator::new(2)
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line
                    == "lbr: slot 2: comparator (all mode, exactly 5, 2 inputs), output 0"),
            "{lines:?}"
        );
    }

    /// The selector's config, its selected port and its saved output survive a
    /// save and a reload.
    #[test]
    fn a_selector_round_trips_through_the_saved_compound() {
        let selector = Selector {
            mode: SelectorMode::Setter,
            outputs: 3,
            pass_signal: false,
        };
        let mut circuit = Circuit::with_selector(
            &[Face::North, Face::South, Face::Up],
            &[Face::East, Face::West, Face::Down],
            selector,
        )
        .expect("distinct faces");
        let mut inputs = [0u8; FACE_COUNT];
        inputs[Face::South.index()] = 9;
        let live = circuit.evaluate(inputs);
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        assert_eq!(read, circuit, "the selector and its config survive a save");
        let component = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Selector(_)))
            .expect("the selector is saved");
        assert_eq!(component.selected, 1, "the selected port is saved");
        assert!(
            matches!(
                &component.kind,
                ComponentKind::Selector(config)
                    if config.mode == SelectorMode::Setter
                        && config.outputs == 3
                        && !config.pass_signal
            ),
            "{:?}",
            component.kind
        );
    }

    /// The selector's typed command form and its readout.
    #[test]
    fn the_typed_selector_command_builds_the_selector() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("selector".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String(
                            "north south east west setter 2 index".to_owned()
                        )
                    ),
                ],
            ),
            Ok(Action::ConfigureSelector {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                outputs: vec![Face::East, Face::West],
                selector: Selector {
                    mode: SelectorMode::Setter,
                    outputs: 2,
                    pass_signal: false,
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("selector".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north east west".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_selector(
            &[Face::North, Face::South],
            &[Face::East, Face::West],
            Selector {
                mode: SelectorMode::Setter,
                ..Selector::new(2)
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines.iter().any(|line| line
                == "lbr: slot 2: selector (setter mode, 2 outputs, passing the signal, selected port 0), output 0"),
            "{lines:?}"
        );
    }

    /// The randomizer's config, its drawn port and its saved output survive a
    /// save and a reload.
    #[test]
    fn a_randomizer_round_trips_through_the_saved_compound() {
        let mut circuit = Circuit::with_randomizer(
            Face::North,
            &[Face::East, Face::West, Face::Up],
            Randomizer {
                outputs: 3,
                chance: 40,
            },
        )
        .expect("distinct faces");
        let mut inputs = [0u8; FACE_COUNT];
        inputs[Face::North.index()] = 9;
        let live = circuit.evaluate(inputs);
        let saved = circuit
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Randomizer(_)))
            .expect("the randomizer is on the board")
            .clone();
        let compound = circuit_compound(&circuit, &live);
        let read = circuit_from_nbt(&compound);
        let component = read
            .components()
            .iter()
            .find(|component| matches!(&component.kind, ComponentKind::Randomizer(_)))
            .expect("the randomizer is saved");
        assert!(
            matches!(
                &component.kind,
                ComponentKind::Randomizer(config) if config.outputs == 3 && config.chance == 40
            ),
            "{:?}",
            component.kind
        );
        assert_eq!(component.output, saved.output, "the drawn output is saved");
        assert_eq!(
            component.selected, saved.selected,
            "the drawn port is saved"
        );
        assert_eq!(component.rolls, saved.rolls, "the draw state is saved");
    }

    /// The logic array's saved board round-trips through the item's custom data,
    /// and a board it cannot read is refused instead of installed half-read.
    #[test]
    fn a_logic_array_round_trips_through_the_saved_compound() {
        let circuit = Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("two distinct inputs and an output");
        let data = saved_board_data_with(&Compound::new(), ARRAY_TAG, &circuit);
        assert_eq!(
            saved_board_from(&data, ARRAY_TAG),
            Some(circuit),
            "the saved board reads back"
        );
    }

    /// The floppy disk's saved program round-trips under its own key, and the
    /// two keys do not read each other's data.
    #[test]
    fn a_floppy_disk_round_trips_under_its_own_key() {
        let circuit = Circuit::with_gate(GateKind::Or, &[Face::North, Face::South], Face::East)
            .expect("two distinct inputs and an output");
        let data = saved_board_data_with(&Compound::new(), FLOPPY_TAG, &circuit);
        assert_eq!(saved_board_from(&data, FLOPPY_TAG), Some(circuit));
        assert_eq!(
            saved_board_from(&data, ARRAY_TAG),
            None,
            "a floppy disk's program is not a logic array's board"
        );
    }

    #[test]
    fn an_array_without_a_readable_board_reads_none() {
        assert_eq!(
            saved_board_from(&Compound::new(), ARRAY_TAG),
            None,
            "an array that was never written holds no board"
        );
        // A board from another format version is refused, not half-installed.
        let mut board = circuit_compound(&Circuit::new(), &Live::dark());
        board.insert("version".into(), Tag::Int(99));
        let mut data = Compound::new();
        data.insert(ARRAY_TAG.into(), Tag::Compound(board));
        assert_eq!(saved_board_from(&data, ARRAY_TAG), None);
    }

    /// The randomizer's typed command form and its readout.
    #[test]
    fn the_typed_randomizer_command_builds_the_randomizer() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("randomizer".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east west 0".to_owned())
                    ),
                ],
            ),
            Ok(Action::ConfigureRandomizer {
                pos: [0, 64, 0],
                input: Face::North,
                outputs: vec![Face::East, Face::West],
                randomizer: Randomizer {
                    outputs: 2,
                    chance: 0,
                },
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument(
                        "gate",
                        CommandArgumentValue::String("randomizer".to_owned())
                    ),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north north east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::DuplicateFace(Face::North))
        );
        let circuit = Circuit::with_randomizer(
            Face::North,
            &[Face::East, Face::West],
            Randomizer {
                outputs: 2,
                chance: 0,
            },
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 1: randomizer (2 outputs, chance 0%), output 0"),
            "{lines:?}"
        );
    }

    /// `/lbr circuit <pos> debug` is the debugger's typed form: the position and
    /// nothing else.
    #[test]
    fn the_typed_debugger_command_reads_the_board() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit", "debug"]),
                &[argument("pos", CommandArgumentValue::BlockPos([0, 64, 0]))],
            ),
            Ok(Action::Debug { pos: [0, 64, 0] })
        );
    }

    #[test]
    fn a_not_gate_saves_no_input_count() {
        let circuit =
            Circuit::with_gate(GateKind::Not, &[Face::North], Face::East).expect("distinct faces");
        let compound = circuit_compound(&circuit, &Live::dark());
        let Some(Tag::List(entries)) = field(&compound, "components") else {
            panic!("the compound has a component list");
        };
        let gate = entries
            .iter()
            .filter_map(|entry| match entry {
                Tag::Compound(entry) => Some(entry),
                _ => None,
            })
            .find(|entry| {
                matches!(field(entry, "type"), Some(Tag::String(kind)) if kind.to_string_lossy() == "not_gate")
            })
            .expect("the NOT gate is saved");
        let Some(Tag::Compound(config)) = field(gate, "config") else {
            panic!("the NOT gate still carries an (empty) config compound");
        };
        assert_eq!(
            field(config, "input_count"),
            None,
            "upstream's NOTGate has no input count"
        );
    }

    /// The readout names the gate, its input count and its last output.
    #[test]
    fn the_readout_names_each_gate() {
        let circuit = Circuit::with_gate(
            GateKind::Xor,
            &[Face::North, Face::South, Face::West, Face::Up],
            Face::East,
        )
        .expect("distinct faces");
        let lines = describe(&circuit);
        assert!(
            lines
                .iter()
                .any(|line| line == "lbr: slot 4: XOR gate with 4 inputs, output 0"),
            "{lines:?}"
        );
        let not =
            Circuit::with_gate(GateKind::Not, &[Face::North], Face::East).expect("distinct faces");
        assert!(
            describe(&not)
                .iter()
                .any(|line| line == "lbr: slot 1: NOT gate with 1 input, output 0"),
            "a single-input gate reads 'input', not 'inputs'"
        );
        let and = io_circuit();
        assert!(
            describe(&and)
                .iter()
                .any(|line| line == "lbr: slot 2: AND gate with 2 inputs, output 0"),
            "the AND readout 0.2.0 shipped is unchanged"
        );
    }

    #[test]
    fn the_saved_power_and_strength_arrays_are_read_back() {
        let mut circuit = io_circuit();
        let live = circuit.evaluate({
            let mut inputs = [0u8; FACE_COUNT];
            inputs[Face::North.index()] = 15;
            inputs[Face::South.index()] = 15;
            inputs
        });
        let compound = circuit_compound(&circuit, &live);
        assert_eq!(
            field(&compound, POWER_TAG),
            Some(&Tag::IntArray(vec![0, 0, 0, 0, 0, 15])),
            "east (index 5) emits 15, every other face is dark"
        );
        assert_eq!(
            field(&compound, STRONG_TAG),
            Some(&Tag::ByteArray(vec![0, 0, 0, 0, 0, 0])),
            "the slice's output port is weak, as upstream's default"
        );
    }

    #[test]
    fn a_tampered_compound_loads_as_an_empty_circuit() {
        let mut compound = Compound::new();
        let mut unknown = Compound::new();
        unknown.insert("slot".into(), Tag::Int(0));
        unknown.insert("type".into(), Tag::String("not_a_component".into()));
        compound.insert(
            "components".into(),
            Tag::List(vec![
                Tag::Compound(unknown),
                Tag::String("not a component".into()),
            ]),
        );
        let mut port = Compound::new();
        port.insert("slot".into(), Tag::Int(0));
        port.insert("index".into(), Tag::Int(0));
        let mut wire = Compound::new();
        wire.insert("output".into(), Tag::Compound(port));
        compound.insert("wires".into(), Tag::List(vec![Tag::Compound(wire)]));
        let circuit = circuit_from_nbt(&compound);
        assert!(
            circuit.is_empty(),
            "unknown components and dangling wires are dropped"
        );
    }

    #[test]
    fn a_missing_circuit_reads_as_empty() {
        assert!(circuit_from_nbt(&Compound::new()).is_empty());
    }

    #[test]
    fn every_comparison_and_power_mode_round_trips() {
        for comparison in [
            Comparison::LessThanOrEqual,
            Comparison::Equal,
            Comparison::GreaterThanOrEqual,
        ] {
            assert_eq!(comparison_from(comparison_code(comparison)), comparison);
        }
        for power in [PowerType::Weak, PowerType::Strong] {
            assert_eq!(power_from(power_code(power)), power);
        }
    }

    #[test]
    fn the_power_cache_survives_a_strong_output_port() {
        let mut circuit = Circuit::new();
        let mut component = Component::new(
            0,
            ComponentKind::Io(IoConfig {
                input: false,
                face: Face::East,
                signal_strength: 15,
                power_type: PowerType::Strong,
                ..IoConfig::default()
            }),
        );
        component.output = 15;
        circuit.push_component(component);
        let live = live_with([0, 0, 0, 0, 0, 15]);
        let compound = circuit_compound(&circuit, &live);
        assert_eq!(
            field(&compound, STRONG_TAG),
            Some(&Tag::ByteArray(vec![0, 0, 0, 0, 0, 1])),
            "a strong output port marks its face"
        );
    }

    #[test]
    fn every_face_maps_to_its_vanilla_direction_and_back() {
        for face in Face::ALL {
            assert_eq!(to_face(direction(face)), face);
            assert_eq!(direction(face) as u8, face.index() as u8);
        }
    }

    /// The typed invocation the dispatcher hands `run_mod_command` for
    /// `/lbr circuit 0 64 0 and north south east`: the gate is a word and the
    /// faces one greedy text, whose last face is the output.
    #[test]
    fn the_typed_arguments_become_the_slice_circuit() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("and".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east".to_owned())
                    ),
                ],
            ),
            Ok(Action::Configure {
                pos: [0, 64, 0],
                gate: GateKind::And,
                inputs: vec![Face::North, Face::South],
                output: Face::East,
            })
        );
    }

    /// Every gate word reaches the runtime, with as many inputs as the player
    /// typed.
    #[test]
    fn the_typed_gate_word_becomes_its_gate() {
        for (word, kind) in [
            ("and", GateKind::And),
            ("or", GateKind::Or),
            ("xor", GateKind::Xor),
            ("nand", GateKind::Nand),
            ("nor", GateKind::Nor),
        ] {
            assert_eq!(
                action(
                    &words(&["lbr", "circuit"]),
                    &[
                        argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                        argument("gate", CommandArgumentValue::String(word.to_owned())),
                        argument(
                            "faces",
                            CommandArgumentValue::String("north south west up east".to_owned())
                        ),
                    ],
                ),
                Ok(Action::Configure {
                    pos: [0, 64, 0],
                    gate: kind,
                    inputs: vec![Face::North, Face::South, Face::West, Face::Up],
                    output: Face::East,
                }),
                "{word}"
            );
        }
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("not".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north east".to_owned())
                    ),
                ],
            ),
            Ok(Action::Configure {
                pos: [0, 64, 0],
                gate: GateKind::Not,
                inputs: vec![Face::North],
                output: Face::East,
            })
        );
    }

    /// `/lbr circuit <pos> output <face> <strength> <weak|strong>`.
    #[test]
    fn the_typed_output_command_retargets_the_port() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit", "output"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("face", CommandArgumentValue::String("east".to_owned())),
                    argument("strength", CommandArgumentValue::Integer(0)),
                    argument("power", CommandArgumentValue::String("strong".to_owned())),
                ],
            ),
            Ok(Action::SetOutput {
                pos: [0, 64, 0],
                face: Face::East,
                strength: 0,
                power_type: PowerType::Strong,
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit", "output"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("face", CommandArgumentValue::String("east".to_owned())),
                    argument("strength", CommandArgumentValue::Integer(16)),
                    argument("power", CommandArgumentValue::String("weak".to_owned())),
                ],
            ),
            Err(CommandError::BadStrength("16".to_owned()))
        );
    }

    #[test]
    fn a_foreign_command_is_not_this_ports() {
        assert_eq!(
            action(&words(&["enderstorage", "info"]), &[]),
            Ok(Action::Unknown)
        );
    }

    #[test]
    fn the_typed_arguments_refuse_what_the_line_parser_refused() {
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("and".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north sideways east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("flip".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::UnknownAction("flip".to_owned()))
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("not".to_owned())),
                    argument(
                        "faces",
                        CommandArgumentValue::String("north south east".to_owned())
                    ),
                ],
            ),
            Err(CommandError::WrongInputCount {
                gate: GateKind::Not,
                got: 2,
            })
        );
        assert_eq!(
            action(
                &words(&["lbr", "circuit"]),
                &[
                    argument("pos", CommandArgumentValue::BlockPos([0, 64, 0])),
                    argument("gate", CommandArgumentValue::String("or".to_owned())),
                    argument("faces", CommandArgumentValue::String("north".to_owned())),
                ],
            ),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            action(&words(&["lbr", "circuit", "status"]), &[]),
            Err(CommandError::WrongArity)
        );
        assert_eq!(action(&words(&["lbr", "help"]), &[]), Ok(Action::Help));
    }

    fn words(items: &[&str]) -> Vec<String> {
        items.iter().map(|text| (*text).to_owned()).collect()
    }

    fn argument(name: &str, value: CommandArgumentValue) -> CommandArgument {
        CommandArgument::new(name.to_owned(), value)
    }

    #[test]
    fn a_compound_key_is_read_by_its_plain_name() {
        let mut compound = Compound::new();
        compound.insert(CIRCUIT_TAG.into(), Tag::Int(7));
        assert_eq!(field(&compound, CIRCUIT_TAG), Some(&Tag::Int(7)));
        assert_eq!(field(&compound, "nothing"), None);
    }

    #[test]
    fn only_the_mutating_usages_are_operator_gated() {
        let usages = usages();
        assert!(!usages.is_empty());
        for (usage, level) in &usages {
            let expected = if usage.contains(" status")
                || usage.contains(" debug")
                || usage.contains(" note ")
                || usage.ends_with(" help")
            {
                0
            } else {
                2
            };
            assert_eq!(*level, expected, "{usage}");
        }
        assert!(
            usages
                .iter()
                .any(|(usage, level)| usage.contains(" debug") && *level == 0),
            "debug only reads the chip: it must be level 0 like status"
        );
        assert!(
            usages
                .iter()
                .any(|(usage, level)| usage.contains(" note add") && *level == 0),
            "a note changes no signal: it must be level 0 like status"
        );
        assert!(
            usages
                .iter()
                .any(|(usage, level)| usage.contains(" clear") && *level == 2),
            "clear rewrites wiring at coordinates: it must be level 2"
        );
        assert!(
            usages
                .iter()
                .any(|(usage, level)| usage.contains("<gate:word>") && *level == 2),
            "a gate rewrites wiring at coordinates: it must be level 2"
        );
        assert!(
            usages
                .iter()
                .any(|(usage, level)| usage.contains("output <face:word>") && *level == 2),
            "retargeting the output port rewrites wiring: it must be level 2"
        );
    }

    /// The jar's sixteen dye colours, in `DyeColor` order (`LBRBlocks` loops over it).
    const COLOURS: [&str; 16] = [
        "white",
        "orange",
        "magenta",
        "light_blue",
        "yellow",
        "lime",
        "pink",
        "gray",
        "light_gray",
        "cyan",
        "purple",
        "blue",
        "brown",
        "green",
        "red",
        "black",
    ];

    /// The family is the jar's colour list and nothing else: sixteen microchip blocks, one per
    /// dye colour, registered against the one block entity type.
    #[test]
    fn the_port_carries_the_jars_sixteen_microchip_colours() {
        let expected: Vec<String> = COLOURS
            .iter()
            .map(|colour| format!("little_big_redstone:{colour}_microchip"))
            .collect();
        let carried: Vec<String> = MICROCHIPS.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(
            carried, expected,
            "the jar's sixteen colours, and nothing else"
        );
    }

    /// Every colour has its full carried set - assets, item definition, block declaration, loot,
    /// recipe and dye tag - so a forgotten file for one colour is a test failure, not a silent
    /// half-registered block.
    #[test]
    fn every_microchip_colour_carries_its_full_asset_and_data_set() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for colour in COLOURS {
            for file in [
                format!("assets/little_big_redstone/blockstates/{colour}_microchip.json"),
                format!("assets/little_big_redstone/items/{colour}_microchip.json"),
                format!("assets/little_big_redstone/models/block/{colour}_microchip.json"),
                format!("assets/little_big_redstone/models/item/{colour}_microchip.json"),
                format!("assets/little_big_redstone/textures/block/microchip/top/{colour}.png"),
                format!("assets/little_big_redstone/textures/block/microchip/bottom/{colour}.png"),
                format!("assets/little_big_redstone/textures/block/microchip/side/{colour}.png"),
                format!("data/little_big_redstone/horizon/block/{colour}_microchip.json"),
                format!("data/little_big_redstone/loot_table/blocks/{colour}_microchip.json"),
                format!("data/little_big_redstone/recipe/microchip/{colour}.json"),
                format!("data/c/tags/item/dyes/{colour}.json"),
            ] {
                assert!(root.join(&file).is_file(), "{file} is carried");
            }
        }
    }

    /// The logic array family is the jar's colour list and nothing else: sixteen array
    /// items, one per dye colour, each answering the save/install part.
    #[test]
    fn the_port_carries_the_jars_sixteen_logic_array_colours() {
        let expected: Vec<String> = COLOURS
            .iter()
            .map(|colour| format!("little_big_redstone:{colour}_logic_array"))
            .collect();
        let carried: Vec<String> = LOGIC_ARRAYS.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(
            carried, expected,
            "the jar's sixteen colours, and nothing else"
        );
    }

    /// Every array colour has its full carried set - item definition, model, texture, item
    /// declaration and recipe (the dye tag is shared with the microchips) - so a forgotten
    /// file for one colour is a test failure, not a silently half-registered item.
    #[test]
    fn every_logic_array_colour_carries_its_full_asset_and_data_set() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for colour in COLOURS {
            for file in [
                format!("assets/little_big_redstone/items/{colour}_logic_array.json"),
                format!("assets/little_big_redstone/models/item/{colour}_logic_array.json"),
                format!("assets/little_big_redstone/textures/item/logic_array/{colour}.png"),
                format!("data/little_big_redstone/horizon/item/{colour}_logic_array.json"),
                format!("data/little_big_redstone/recipe/{colour}_logic_array.json"),
                format!("data/c/tags/item/dyes/{colour}.json"),
            ] {
                assert!(root.join(&file).is_file(), "{file} is carried");
            }
        }
    }

    /// The floppy disk family is the jar's colour list and nothing else: sixteen disk
    /// items, one per dye colour, each answering the save/install part.
    #[test]
    fn the_port_carries_the_jars_sixteen_floppy_disk_colours() {
        let expected: Vec<String> = COLOURS
            .iter()
            .map(|colour| format!("little_big_redstone:{colour}_floppy_disk"))
            .collect();
        let carried: Vec<String> = FLOPPY_DISKS.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(
            carried, expected,
            "the jar's sixteen colours, and nothing else"
        );
    }

    /// Every floppy disk colour has its full carried set - item definition, model, texture,
    /// item declaration and recipe - and the jar's `floppy_disks` tag names them all, so a
    /// forgotten file for one colour is a test failure, not a silently half-registered item.
    #[test]
    fn every_floppy_disk_colour_carries_its_full_asset_and_data_set() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for colour in COLOURS {
            for file in [
                format!("assets/little_big_redstone/items/{colour}_floppy_disk.json"),
                format!("assets/little_big_redstone/models/item/{colour}_floppy_disk.json"),
                format!("assets/little_big_redstone/textures/item/floppy_disk/{colour}.png"),
                format!("data/little_big_redstone/horizon/item/{colour}_floppy_disk.json"),
                format!("data/little_big_redstone/recipe/floppy_disk/{colour}.json"),
                format!("data/c/tags/item/dyes/{colour}.json"),
            ] {
                assert!(root.join(&file).is_file(), "{file} is carried");
            }
        }
        let tag = std::fs::read_to_string(
            root.join("data/little_big_redstone/tags/item/floppy_disks.json"),
        )
        .expect("the floppy_disks tag is carried");
        for colour in COLOURS {
            let id = format!("little_big_redstone:{colour}_floppy_disk");
            assert!(tag.contains(&id), "{id} is in the floppy_disks tag");
        }
    }

    /// The jar's logic component items, in its own `logic_components` item tag order.
    const COMPONENTS: [&str; 19] = [
        "and_gate",
        "battery",
        "calculator",
        "comparator",
        "debugger",
        "io",
        "nand_gate",
        "nor_gate",
        "not_gate",
        "or_gate",
        "pulse_throttler",
        "randomizer",
        "reader",
        "rs_nor_latch",
        "selector",
        "sequencer",
        "t_flip_flop",
        "tag",
        "xor_gate",
    ];

    /// The family is the jar's own `logic_components` tag and nothing else. (The brief said 21
    /// component items; the jar's tag carries 19, and `redstone_bit` is the twentieth item of
    /// the family - `redstone_circuit_board` is already carried.)
    #[test]
    fn the_port_carries_the_jars_logic_component_items() {
        let expected: Vec<String> = COMPONENTS
            .iter()
            .map(|component| format!("little_big_redstone:{component}"))
            .collect();
        let carried: Vec<String> = LOGIC_COMPONENTS.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(
            carried, expected,
            "the jar's nineteen logic components, and nothing else"
        );
    }

    /// Every component has its full carried set - item definition, model, texture, item
    /// declaration and (except the debugger, whose jar has none) its shaped recipe - and the
    /// redstone bit has its own, so a forgotten file is a test failure, not a silently
    /// half-registered item.
    #[test]
    fn every_logic_component_carries_its_full_asset_and_data_set() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for component in COMPONENTS {
            for file in [
                format!("assets/little_big_redstone/items/{component}.json"),
                format!("assets/little_big_redstone/models/item/{component}.json"),
                format!("assets/little_big_redstone/textures/item/logic/{component}.png"),
                format!("data/little_big_redstone/horizon/item/{component}.json"),
            ] {
                assert!(root.join(&file).is_file(), "{file} is carried");
            }
            if component != "debugger" {
                let recipe = format!("data/little_big_redstone/recipe/logic/{component}.json");
                assert!(root.join(&recipe).is_file(), "{recipe} is carried");
            }
        }
        for file in [
            "assets/little_big_redstone/items/redstone_bit.json",
            "assets/little_big_redstone/models/item/redstone_bit.json",
            "assets/little_big_redstone/textures/item/redstone_bit.png",
            "data/little_big_redstone/horizon/item/redstone_bit.json",
            "data/little_big_redstone/recipe/redstone_bit.json",
        ] {
            assert!(root.join(file).is_file(), "{file} is carried");
        }
    }

    /// The family is namable and tagged: every carried component has its lang key, the
    /// redstone bit too, and the jar's `logic_components` tag names exactly them.
    #[test]
    fn the_logic_component_family_speaks_its_names_and_tag() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let lang = std::fs::read_to_string(root.join("assets/little_big_redstone/lang/en_us.json"))
            .expect("the lang file is carried");
        for component in COMPONENTS {
            let key = format!("\"item.little_big_redstone.{component}\"");
            assert!(lang.contains(&key), "{key} has a name");
        }
        assert!(lang.contains("\"item.little_big_redstone.redstone_bit\""));
        let tag = std::fs::read_to_string(
            root.join("data/little_big_redstone/tags/item/logic_components.json"),
        )
        .expect("the logic_components tag is carried");
        for component in COMPONENTS {
            let id = format!("little_big_redstone:{component}");
            assert!(tag.contains(&id), "{id} is in the logic_components tag");
        }
    }

    /// A comparator beside the chip reads the strength the chip emits on the
    /// face that touches it: the analog hooks answer from the same per-face
    /// power cache `block_signal` does. The scene mirrors
    /// `/lbr circuit 0 64 0 battery east 9` + `output east 0 weak`.
    #[test]
    fn a_comparator_reads_the_chip_emitted_power_on_the_touching_face() {
        let mut circuit = Circuit::with_battery(Face::East, Battery::new(9));
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("the battery has an output port on east");
        let live = circuit.evaluate([0; FACE_COUNT]);
        let power = power_of_compound(&circuit_compound(&circuit, &live));
        assert_eq!(analog_strength(&power, Face::East), 9);
        assert_eq!(analog_strength(&power, Face::West), 0);
        let cleared = power_of_compound(&circuit_compound(&Circuit::new(), &Live::dark()));
        assert_eq!(analog_strength(&cleared, Face::East), 0);
    }

    /// A note is saved in the circuit compound under upstream's `sticky_notes`
    /// list and read back with its colour, text, text colour and editability.
    #[test]
    fn a_note_round_trips_in_the_saved_circuit() {
        let mut circuit = Circuit::with_battery(Face::East, Battery::new(9));
        circuit
            .add_note(1, 2, NoteColor::Red, "hello board")
            .expect("a board position");
        let compound = circuit_compound(&circuit, &Live::dark());
        assert_eq!(circuit_from_nbt(&compound), circuit);
        match field(&compound, "sticky_notes") {
            Some(Tag::List(notes)) => assert_eq!(notes.len(), 1),
            _ => panic!("expected a sticky_notes list"),
        }
    }

    /// A tampered note entry is skipped, not half-loaded: an unknown colour or a
    /// negative position is dropped and the rest of the board survives.
    #[test]
    fn an_unknown_note_colour_is_skipped_when_loading() {
        let mut circuit = Circuit::new();
        circuit
            .add_note(1, 2, NoteColor::Red, "kept")
            .expect("a board position");
        let mut compound = circuit_compound(&circuit, &Live::dark());
        let mut notes = match field(&compound, "sticky_notes") {
            Some(Tag::List(notes)) => notes.clone(),
            _ => panic!("expected a sticky_notes list"),
        };
        let mut off_board = Compound::new();
        off_board.insert("slot".into(), Tag::Int(4));
        off_board.insert("x".into(), Tag::Int(-1));
        off_board.insert("y".into(), Tag::Int(0));
        off_board.insert("color".into(), Tag::String("red".into()));
        off_board.insert("note".into(), Tag::String("off the board".into()));
        notes.push(Tag::Compound(off_board));
        let mut teal = Compound::new();
        teal.insert("slot".into(), Tag::Int(5));
        teal.insert("x".into(), Tag::Int(0));
        teal.insert("y".into(), Tag::Int(0));
        teal.insert("color".into(), Tag::String("teal".into()));
        teal.insert("note".into(), Tag::String("unknown colour".into()));
        notes.push(Tag::Compound(teal));
        compound.insert("sticky_notes".into(), Tag::List(notes));
        assert_eq!(circuit_from_nbt(&compound).notes(), circuit.notes());
    }

    /// The typed `note add` / `note remove` forms, and a colour the sixteen do
    /// not name.
    #[test]
    fn the_typed_note_commands_save_and_remove() {
        let pos = argument("pos", CommandArgumentValue::BlockPos([0, 64, 0]));
        let x = argument("x", CommandArgumentValue::Integer(1));
        let y = argument("y", CommandArgumentValue::Integer(2));
        let red = argument("color", CommandArgumentValue::String("red".to_owned()));
        let text = argument(
            "text",
            CommandArgumentValue::String("hello board".to_owned()),
        );
        match action(
            &words(&["lbr", "circuit", "note", "add"]),
            &[pos, x, y, red, text],
        ) {
            Ok(Action::AddNote {
                pos,
                x,
                y,
                color,
                text,
            }) => {
                assert_eq!(pos, [0, 64, 0]);
                assert_eq!(x, 1);
                assert_eq!(y, 2);
                assert_eq!(color, NoteColor::Red);
                assert_eq!(text, "hello board");
            }
            _ => panic!("expected the note add action"),
        }
        let pos = argument("pos", CommandArgumentValue::BlockPos([0, 64, 0]));
        let slot = argument("slot", CommandArgumentValue::Integer(3));
        match action(&words(&["lbr", "circuit", "note", "remove"]), &[pos, slot]) {
            Ok(Action::RemoveNote { pos, slot }) => {
                assert_eq!(pos, [0, 64, 0]);
                assert_eq!(slot, 3);
            }
            _ => panic!("expected the note remove action"),
        }
        let pos = argument("pos", CommandArgumentValue::BlockPos([0, 64, 0]));
        let x = argument("x", CommandArgumentValue::Integer(1));
        let y = argument("y", CommandArgumentValue::Integer(2));
        let teal = argument("color", CommandArgumentValue::String("teal".to_owned()));
        let text = argument("text", CommandArgumentValue::String("x".to_owned()));
        assert_eq!(
            action(
                &words(&["lbr", "circuit", "note", "add"]),
                &[pos, x, y, teal, text]
            ),
            Err(CommandError::UnknownNoteColor("teal".to_owned()))
        );
    }
}
