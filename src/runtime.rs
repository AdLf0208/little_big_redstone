// Little Big Redstone — the pure microchip model.
//
// Ported from **Little Big Redstone 1.9.13-1.21.1** (`Swedz/Little-Big-Redstone`,
// MIT). This file is the standalone crate library (`cargo test` runs it without
// the game) and is also injected into the game as `crate::game::little_big_redstone`
// by `mixins/little_big_redstone/horizon-mixin.toml`.
//
// Everything here is a rewrite of the *behaviour* read from the mod's public
// guide pages shipped in its jar (`assets/little_big_redstone/guides/...`) and
// from its MIT source at commit `f08bd39c` — never a translation of its code.
// The numbers and rules are recorded in `FINDINGS.md`.
//
// No game types: faces, ports, components, wires, the analog gate table and the
// command surface are plain Rust.

use std::collections::BTreeMap;
use std::fmt;

/// How many faces a microchip has, matching vanilla `Direction`'s ordinals.
pub const FACE_COUNT: usize = 6;

/// A microchip's face, in vanilla `Direction` order (down, up, north, south,
/// west, east) so a face index is the world direction's ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    /// Every face, in ordinal order.
    pub const ALL: [Face; FACE_COUNT] = [
        Face::Down,
        Face::Up,
        Face::North,
        Face::South,
        Face::West,
        Face::East,
    ];

    /// The face's vanilla ordinal, usable as an index into the per-face arrays.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The face on the other side of the block.
    #[must_use]
    pub const fn opposite(self) -> Face {
        match self {
            Face::Down => Face::Up,
            Face::Up => Face::Down,
            Face::North => Face::South,
            Face::South => Face::North,
            Face::West => Face::East,
            Face::East => Face::West,
        }
    }

    /// The lower-case name the guide and the command use (`logic/io.md`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Face::Down => "down",
            Face::Up => "up",
            Face::North => "north",
            Face::South => "south",
            Face::West => "west",
            Face::East => "east",
        }
    }

    /// Parse a face name; case-sensitive, as the guide spells them.
    #[must_use]
    pub fn parse(text: &str) -> Option<Face> {
        Face::ALL.into_iter().find(|face| face.name() == text)
    }

    /// The face a hit normal points out of, as a block hit reports it
    /// (`BlockHitResult.getDirection`): `[0, 1, 0]` is up, `[0, 0, -1]` north.
    /// Anything that is not one of the six unit axis vectors names no face.
    #[must_use]
    pub fn from_normal(normal: [i32; 3]) -> Option<Face> {
        match normal {
            [0, -1, 0] => Some(Face::Down),
            [0, 1, 0] => Some(Face::Up),
            [0, 0, -1] => Some(Face::North),
            [0, 0, 1] => Some(Face::South),
            [-1, 0, 0] => Some(Face::West),
            [1, 0, 0] => Some(Face::East),
            _ => None,
        }
    }
}

/// `LogicComparisonMode`: how an input port compares the signal it receives with
/// its configured strength (`logic/io.md`, `LogicComparisonMode.java`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    LessThanOrEqual,
    Equal,
    GreaterThanOrEqual,
}

impl Comparison {
    /// `LogicComparisonMode.test`, over whatever the caller compares (a
    /// signal strength, a container's fullness).
    #[must_use]
    pub fn test<T: PartialOrd>(self, input: T, setting: T) -> bool {
        match self {
            Comparison::LessThanOrEqual => input <= setting,
            Comparison::Equal => input == setting,
            Comparison::GreaterThanOrEqual => input >= setting,
        }
    }
}

/// `LogicPowerOutputType`: whether an output port weakly or strongly powers the
/// block on its face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerType {
    Weak,
    Strong,
}

/// An I/O port's configuration (`LogicIOConfig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoConfig {
    /// Input mode reads the face; output mode drives it.
    pub input: bool,
    /// The microchip face this port is on.
    pub face: Face,
    /// The signal strength the port compares against (input) or emits (output).
    pub signal_strength: u8,
    /// How an input compares the incoming signal.
    pub comparison: Comparison,
    /// How an output powers its face.
    pub power_type: PowerType,
}

impl Default for IoConfig {
    /// `LogicIOConfig.DEFAULT`: input, north, strength 1, "at least", weak.
    fn default() -> Self {
        Self {
            input: true,
            face: Face::North,
            signal_strength: 1,
            comparison: Comparison::GreaterThanOrEqual,
            power_type: PowerType::Weak,
        }
    }
}

impl IoConfig {
    /// The number of input ports this port has.
    #[must_use]
    pub const fn input_ports(self) -> u8 {
        if self.input { 0 } else { 1 }
    }
}

/// The six gates the jar's logic library ships (`LBRLogicTypes`: AND, OR, XOR,
/// NAND, NOR, NOT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateKind {
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Not,
}

impl GateKind {
    /// Every gate, in the guide's own order (`logic/and_gate.md`,
    /// `logic/not_gate.md`, `logic/nand_gate.md`, `logic/or_gate.md`,
    /// `logic/nor_gate.md`, `logic/xor_gate.md`).
    pub const ALL: [GateKind; 6] = [
        GateKind::And,
        GateKind::Or,
        GateKind::Xor,
        GateKind::Nand,
        GateKind::Nor,
        GateKind::Not,
    ];

    /// The fewest inputs a multi-input gate takes
    /// (`MultiLogicGateConfig.inputPortsAllowed()`).
    pub const MIN_INPUTS: u8 = 2;
    /// The most inputs a multi-input gate takes.
    pub const MAX_INPUTS: u8 = 10;

    /// The command word (`/lbr circuit <pos> <gate> …`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            GateKind::And => "and",
            GateKind::Or => "or",
            GateKind::Xor => "xor",
            GateKind::Nand => "nand",
            GateKind::Nor => "nor",
            GateKind::Not => "not",
        }
    }

    /// The component `type` upstream's codec stores (`LogicType`'s id).
    #[must_use]
    pub const fn type_name(self) -> &'static str {
        match self {
            GateKind::And => "and_gate",
            GateKind::Or => "or_gate",
            GateKind::Xor => "xor_gate",
            GateKind::Nand => "nand_gate",
            GateKind::Nor => "nor_gate",
            GateKind::Not => "not_gate",
        }
    }

    /// The gate's own logic component item (`LogicComponentType.item()`), the
    /// id its `type_name` names under the mod's namespace.
    #[must_use]
    pub const fn item(self) -> &'static str {
        match self {
            GateKind::And => "little_big_redstone:and_gate",
            GateKind::Or => "little_big_redstone:or_gate",
            GateKind::Xor => "little_big_redstone:xor_gate",
            GateKind::Nand => "little_big_redstone:nand_gate",
            GateKind::Nor => "little_big_redstone:nor_gate",
            GateKind::Not => "little_big_redstone:not_gate",
        }
    }

    /// The upper-case name the readout uses.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            GateKind::And => "AND",
            GateKind::Or => "OR",
            GateKind::Xor => "XOR",
            GateKind::Nand => "NAND",
            GateKind::Nor => "NOR",
            GateKind::Not => "NOT",
        }
    }

    /// The article a refusal sentence needs ("an AND gate", "a NOT gate").
    #[must_use]
    const fn article(self) -> &'static str {
        match self {
            GateKind::And | GateKind::Or | GateKind::Xor => "an",
            GateKind::Nand | GateKind::Nor | GateKind::Not => "a",
        }
    }

    /// The input counts the gate accepts: `2..=10` for the multi-input gates
    /// (`MultiLogicGateConfig`), exactly one for NOT (`NOTGate`).
    #[must_use]
    pub const fn input_range(self) -> (u8, u8) {
        match self {
            GateKind::Not => (1, 1),
            GateKind::And | GateKind::Or | GateKind::Xor | GateKind::Nand | GateKind::Nor => {
                (Self::MIN_INPUTS, Self::MAX_INPUTS)
            }
        }
    }

    /// Parse a command word; the stored type (`and_gate`) is **not** a command
    /// word, and a partial or upper-case word is refused.
    #[must_use]
    pub fn parse(text: &str) -> Option<GateKind> {
        GateKind::ALL.into_iter().find(|kind| kind.name() == text)
    }

    /// Parse the component `type` a saved compound stores.
    #[must_use]
    pub fn from_type(text: &str) -> Option<GateKind> {
        GateKind::ALL
            .into_iter()
            .find(|kind| kind.type_name() == text)
    }
}

/// A gate's configuration (`MultiLogicGateConfig`, plus `NOTGate`, which takes
/// exactly one port and saves no config). `inputs` is always inside the gate's
/// own [`GateKind::input_range`], so constructing a [`Gate`] is the validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Which gate it is.
    pub kind: GateKind,
    /// How many input ports it has.
    pub inputs: u8,
}

impl Gate {
    /// A gate clamped into its kind's range, as upstream's constructor does.
    #[must_use]
    pub const fn new(kind: GateKind, inputs: u8) -> Self {
        let (min, max) = kind.input_range();
        Self {
            kind,
            inputs: if inputs < min {
                min
            } else if inputs > max {
                max
            } else {
                inputs
            },
        }
    }

    /// Whether `count` is a legal input count for this gate (unclamped: used by
    /// the command surface to refuse a shape instead of silently clamping it).
    #[must_use]
    pub const fn accepts(self, count: u8) -> bool {
        let (min, max) = self.kind.input_range();
        count >= min && count <= max
    }

    /// `LogicComponent.inputPorts`.
    #[must_use]
    pub const fn input_ports(self) -> u8 {
        self.inputs
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::new(GateKind::And, GateKind::MIN_INPUTS)
    }
}

/// The pulse throttler's configuration (`PulseThrottlerConfig`): how many ticks
/// its output pulse lasts, and the strength it emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseThrottler {
    /// The pulse length in ticks (`outputDuration`); `0` passes the input
    /// through instead of pulsing.
    pub duration: u32,
    /// The emitted strength (`signalStrength`): `0` passes the stored input
    /// strength, otherwise the pulse is a constant value.
    pub signal_strength: u8,
}

impl PulseThrottler {
    /// The jar's defaults: a one-tick pulse at the input's own strength.
    pub const DEFAULT: Self = Self {
        duration: 1,
        signal_strength: 0,
    };
}

impl Default for PulseThrottler {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// How a sequencer's counter moves (`LogicSequencerMode`): the guide's weak,
/// strong and counter modes (`logic/sequencer.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequencerMode {
    /// Count up to the delay and keep counting after the input is gone: a
    /// delayed signal.
    Weak,
    /// Count up while the input is on and down while it is off.
    Strong,
    /// Count up on the input only; the reset port (or an auto reset) is the
    /// only way down.
    Counter,
}

impl SequencerMode {
    /// Every mode, in the guide's order.
    pub const ALL: [SequencerMode; 3] = [
        SequencerMode::Weak,
        SequencerMode::Strong,
        SequencerMode::Counter,
    ];

    /// The command word and the codec's lowercase enum name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SequencerMode::Weak => "weak",
            SequencerMode::Strong => "strong",
            SequencerMode::Counter => "counter",
        }
    }

    /// Parse a mode word; an unknown word is refused.
    #[must_use]
    pub fn parse(text: &str) -> Option<SequencerMode> {
        SequencerMode::ALL
            .into_iter()
            .find(|mode| mode.name() == text)
    }
}

/// The sequencer's configuration (`LogicSequencerConfig`): its mode, the delay
/// the counter counts to, and whether it auto-resets or takes a second (reset)
/// input port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sequencer {
    /// How the counter moves.
    pub mode: SequencerMode,
    /// The counter's target (`outputDelay`): the output turns ON when the
    /// counter reaches it.
    pub delay: u32,
    /// Whether reaching the delay resets the counter to 0 (one ON tick) or
    /// holds it at the delay.
    pub auto_reset: bool,
    /// Whether a second input port resets the counter while it is on.
    pub reset_port: bool,
}

impl Sequencer {
    /// `LogicSequencerConfig.DEFAULT`: weak mode, a 20-tick delay, no auto
    /// reset and no reset port.
    pub const DEFAULT: Self = Self {
        mode: SequencerMode::Weak,
        delay: 20,
        auto_reset: false,
        reset_port: false,
    };

    /// The UI's delay range (`LogicSequencerConfigMenuProvider`'s slider).
    pub const MIN_DELAY: u32 = 1;
    /// The UI's longest delay: 60 seconds of ticks.
    pub const MAX_DELAY: u32 = 1200;
}

impl Default for Sequencer {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The battery's configuration (`LogicBatteryConfig`): the strength it emits.
/// It has no input ports and one output port (`logic/battery.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// The emitted strength (`signalStrength`): the output always equals it
    /// (`LogicBattery.outputInternal`), inside the codec's `0..=15`.
    pub signal_strength: u8,
}

impl Battery {
    /// `LogicBatteryConfig.DEFAULT`: strength 1.
    pub const DEFAULT: Self = Self { signal_strength: 1 };
    /// The codec's and the menu slider's lowest strength: a dark battery.
    pub const MIN_STRENGTH: u8 = 0;
    /// The codec's and the menu slider's highest strength.
    pub const MAX_STRENGTH: u8 = 15;

    /// A battery clamped into the configured range, so a tampered file or a
    /// stale caller cannot emit more than the game accepts.
    #[must_use]
    pub const fn new(signal_strength: u8) -> Self {
        Self {
            signal_strength: if signal_strength > Self::MAX_STRENGTH {
                Self::MAX_STRENGTH
            } else {
                signal_strength
            },
        }
    }
}

impl Default for Battery {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A calculator's mode (`LogicCalculatorMode`): whether its inputs are added or
/// subtracted, in port order (`logic/calculator.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalculatorMode {
    /// Sum every input.
    Addition,
    /// Subtract every input after the first.
    Subtraction,
}

impl CalculatorMode {
    /// Every mode, in the jar's enum order.
    pub const ALL: [CalculatorMode; 2] = [CalculatorMode::Addition, CalculatorMode::Subtraction];

    /// The command word and the codec's lowercase enum name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            CalculatorMode::Addition => "addition",
            CalculatorMode::Subtraction => "subtraction",
        }
    }

    /// Parse a mode word; an unknown word is refused.
    #[must_use]
    pub fn parse(text: &str) -> Option<CalculatorMode> {
        CalculatorMode::ALL
            .into_iter()
            .find(|mode| mode.name() == text)
    }
}

/// The calculator's configuration (`LogicCalculatorConfig`): its mode and how
/// many input ports it takes (2..=10, one output port).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calculator {
    /// Whether the inputs are added or subtracted.
    pub mode: CalculatorMode,
    /// How many input ports it has (`LogicCalculatorConfig.inputs`).
    pub inputs: u8,
}

impl Calculator {
    /// `LogicCalculatorConfig.DEFAULT`: addition over 2 inputs.
    pub const DEFAULT: Self = Self {
        mode: CalculatorMode::Addition,
        inputs: 2,
    };
    /// `LogicCalculatorConfig.inputPortsAllowed()`'s lowest.
    pub const MIN_INPUTS: u8 = 2;
    /// `LogicCalculatorConfig.inputPortsAllowed()`'s highest.
    pub const MAX_INPUTS: u8 = 10;

    /// A calculator clamped into the codec's range, as upstream's constructor
    /// does.
    #[must_use]
    pub const fn new(mode: CalculatorMode, inputs: u8) -> Self {
        Self {
            mode,
            inputs: if inputs < Self::MIN_INPUTS {
                Self::MIN_INPUTS
            } else if inputs > Self::MAX_INPUTS {
                Self::MAX_INPUTS
            } else {
                inputs
            },
        }
    }

    /// Whether `count` is a legal input count (unclamped: the command surface
    /// refuses a shape instead of silently clamping it).
    #[must_use]
    pub const fn accepts(self, count: u8) -> bool {
        count >= Self::MIN_INPUTS && count <= Self::MAX_INPUTS
    }

    /// `LogicComponent.inputPorts`.
    #[must_use]
    pub const fn input_ports(self) -> u8 {
        self.inputs
    }
}

impl Default for Calculator {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A comparator's accumulation mode (`LogicAccumulationMode`): whether every B
/// input must match the comparison against A, or just one of them
/// (`logic/comparator.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccumulationMode {
    /// Every B input must match (`ALL`).
    All,
    /// One matching B input is enough (`ANY`).
    Any,
}

impl AccumulationMode {
    /// Every mode, in the jar's enum order.
    pub const ALL: [AccumulationMode; 2] = [AccumulationMode::All, AccumulationMode::Any];

    /// The command word and the codec's lowercase enum name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            AccumulationMode::All => "all",
            AccumulationMode::Any => "any",
        }
    }

    /// Parse a mode word; an unknown word is refused.
    #[must_use]
    pub fn parse(text: &str) -> Option<AccumulationMode> {
        AccumulationMode::ALL
            .into_iter()
            .find(|mode| mode.name() == text)
    }
}

/// The comparator's configuration (`LogicComparatorConfig`): the B inputs are
/// compared against A, which is a constant strength or - when
/// [`Comparator::signal_strength`] is 0, "pass" - the first input port. It has
/// 1..=10 B input ports plus A when it passes, and exactly one output port
/// (`logic/comparator.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comparator {
    /// Whether every B input or one of them must match.
    pub mode: AccumulationMode,
    /// The constant A, 0..=15; 0 makes A the first input port.
    pub signal_strength: u8,
    /// How each B input is compared against A.
    pub comparison: Comparison,
    /// What an ON output emits instead of A, 0..=15 (0 passes A).
    pub output_override: u8,
    /// How many B inputs it has (`LogicComparatorConfig.inputs`, 1..=10).
    pub inputs: u8,
}

impl Comparator {
    /// `LogicComparatorConfig.DEFAULT`: all mode, A passed in, equal to, no
    /// override, one B input.
    pub const DEFAULT: Self = Self {
        mode: AccumulationMode::All,
        signal_strength: 0,
        comparison: Comparison::Equal,
        output_override: 0,
        inputs: 1,
    };
    /// `LogicComparatorConfig`'s `inputs` codec range's lowest.
    pub const MIN_INPUTS: u8 = 1;
    /// The highest.
    pub const MAX_INPUTS: u8 = 10;

    /// A comparator with `inputs` B ports clamped into the codec's range.
    #[must_use]
    pub const fn new(inputs: u8) -> Self {
        Self {
            mode: AccumulationMode::All,
            signal_strength: 0,
            comparison: Comparison::Equal,
            output_override: 0,
            inputs: if inputs < Self::MIN_INPUTS {
                Self::MIN_INPUTS
            } else if inputs > Self::MAX_INPUTS {
                Self::MAX_INPUTS
            } else {
                inputs
            },
        }
    }

    /// Whether `count` B inputs is a legal count (unclamped: the command
    /// surface refuses a shape instead of silently clamping it).
    #[must_use]
    pub const fn accepts(self, count: u8) -> bool {
        count >= Self::MIN_INPUTS && count <= Self::MAX_INPUTS
    }

    /// `LogicComparatorConfig.inputPorts`: the B inputs, plus A when it is
    /// passed in.
    #[must_use]
    pub const fn input_ports(self) -> u8 {
        self.inputs + if self.signal_strength == 0 { 1 } else { 0 }
    }
}

impl Default for Comparator {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A selector's mode (`LogicSelectorMode`): counter steps the ON output with its
/// two inputs, setter picks the output of an ON input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorMode {
    /// Two inputs step the selected output up or down, wrapping.
    Counter,
    /// One input per output; an ON input selects its own output.
    Setter,
}

impl SelectorMode {
    /// The mode's lowercase name, as the codec and the command write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SelectorMode::Counter => "counter",
            SelectorMode::Setter => "setter",
        }
    }

    /// The mode a token names, if it names one.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "counter" => Some(SelectorMode::Counter),
            "setter" => Some(SelectorMode::Setter),
            _ => None,
        }
    }
}

/// The selector's configuration (`LogicSelectorConfig`): 2..=10 output ports
/// with exactly one ON at a time. Counter mode has two inputs (down and up),
/// setter mode one input per output (`logic/selector.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selector {
    /// Counter or setter.
    pub mode: SelectorMode,
    /// How many output ports it has (`outputs`, 2..=10).
    pub outputs: u8,
    /// Whether the ON output emits the stored signal (`pass_signal`) or its
    /// 1-based index.
    pub pass_signal: bool,
}

impl Selector {
    /// `LogicSelectorConfig.DEFAULT`: counter mode, two outputs, passing.
    pub const DEFAULT: Self = Self {
        mode: SelectorMode::Counter,
        outputs: 2,
        pass_signal: true,
    };
    /// The `outputs` codec range's lowest.
    pub const MIN_OUTPUTS: u8 = 2;
    /// The highest.
    pub const MAX_OUTPUTS: u8 = 10;

    /// A selector with `outputs` output ports, clamped into the codec's range.
    #[must_use]
    pub const fn new(outputs: u8) -> Self {
        Self {
            mode: SelectorMode::Counter,
            outputs: if outputs < Self::MIN_OUTPUTS {
                Self::MIN_OUTPUTS
            } else if outputs > Self::MAX_OUTPUTS {
                Self::MAX_OUTPUTS
            } else {
                outputs
            },
            pass_signal: true,
        }
    }

    /// Whether `count` outputs is a legal count (unclamped: the command surface
    /// refuses a shape instead of silently clamping it).
    #[must_use]
    pub const fn accepts(self, count: u8) -> bool {
        count >= Self::MIN_OUTPUTS && count <= Self::MAX_OUTPUTS
    }

    /// `LogicSelectorConfig.inputPorts`: two in counter mode, one per output in
    /// setter mode.
    #[must_use]
    pub const fn input_ports(self) -> u8 {
        match self.mode {
            SelectorMode::Counter => 2,
            SelectorMode::Setter => self.outputs,
        }
    }
}

impl Default for Selector {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The randomizer's configuration (`LogicRandomizerConfig`): 1..=10 output
/// ports and the chance that an ON input is routed to one of them this tick.
/// Exactly one output is ON at a time, when there is one
/// (`logic/randomizer.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Randomizer {
    /// How many output ports it has (`outputs`, 1..=10).
    pub outputs: u8,
    /// The chance, in percent (0..=100), that an ON input picks a port this
    /// tick. Upstream saves it as a `0.0..=1.0` float and edits it with a
    /// 1..=100 slider; the port keeps the slider's own granularity.
    pub chance: u8,
}

impl Randomizer {
    /// `LogicRandomizerConfig.DEFAULT`: one output, 100%.
    pub const DEFAULT: Self = Self {
        outputs: 1,
        chance: 100,
    };
    /// The `outputs` codec range's lowest.
    pub const MIN_OUTPUTS: u8 = 1;
    /// The highest.
    pub const MAX_OUTPUTS: u8 = 10;

    /// A randomizer with `outputs` output ports, clamped into the codec's
    /// range, at the jar's default chance.
    #[must_use]
    pub const fn new(outputs: u8) -> Self {
        Self {
            outputs: if outputs < Self::MIN_OUTPUTS {
                Self::MIN_OUTPUTS
            } else if outputs > Self::MAX_OUTPUTS {
                Self::MAX_OUTPUTS
            } else {
                outputs
            },
            chance: Self::DEFAULT.chance,
        }
    }

    /// Whether `count` outputs is a legal count (unclamped: the command surface
    /// refuses a shape instead of silently clamping it).
    #[must_use]
    pub const fn accepts(self, count: u8) -> bool {
        count >= Self::MIN_OUTPUTS && count <= Self::MAX_OUTPUTS
    }

    /// The chance as the `0.0..=1.0` fraction upstream's codec stores.
    #[must_use]
    pub fn chance_fraction(self) -> f32 {
        f32::from(self.chance) / 100.0
    }
}

impl Default for Randomizer {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The randomizer's draw source, a xorshift32. Upstream draws from one shared
/// `RandomSource`; the port keeps a small state per component so the rule is
/// pure and unit-testable, and the game advances it every tick. The state is
/// not saved (upstream's is not either): a reload re-seeds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rolls {
    state: u32,
}

impl Rolls {
    /// A draw source from `seed`; zero is replaced (xorshift stays zero).
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    /// The current state, for saving it beside the circuit.
    #[must_use]
    pub const fn state(self) -> u32 {
        self.state
    }

    /// The next 32 bits, advancing the state.
    pub fn next_u32(&mut self) -> u32 {
        let mut state = self.state;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.state = state;
        state
    }

    /// The next float in `[0.0, 1.0)`, as `RandomSource.nextFloat` is.
    pub fn next_float(&mut self) -> f32 {
        // 24 bits is a float's mantissa: every value is exact and below 1.0.
        (self.next_u32() >> 8) as f32 / 16_777_216.0_f32
    }
}

impl Default for Rolls {
    fn default() -> Self {
        Self::new(1)
    }
}

/// A reader's mode (`LogicReaderMode`): what it reads from the block beside the
/// microchip. The port ships the item and comparator modes; the fluid and
/// energy modes read capabilities this slice does not carry (recorded gap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderMode {
    /// The container's fullness (`LogicReaderMode.ITEM`).
    Item,
    /// The block's comparator output (`LogicReaderMode.COMPARATOR`).
    Comparator,
}

impl ReaderMode {
    /// Every mode this slice ships.
    pub const ALL: [ReaderMode; 2] = [ReaderMode::Item, ReaderMode::Comparator];

    /// The command word and the codec's lowercase enum name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            ReaderMode::Item => "item",
            ReaderMode::Comparator => "comparator",
        }
    }

    /// Parse a mode word; an unknown word is refused.
    #[must_use]
    pub fn parse(text: &str) -> Option<ReaderMode> {
        ReaderMode::ALL.into_iter().find(|mode| mode.name() == text)
    }
}

/// What a reader compares a container's fullness against
/// (`LogicReaderThreshold`): a percentage of the slots ("50%") or a plain
/// number of items ("64"). The percentage is kept in hundredths of a percent
/// (5000 = 50%), the jar's two-decimal text box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillThreshold {
    /// A share of the container's slots, 0..=10_000 (hundredths of a percent).
    Percentage(u16),
    /// A count of items.
    Number(u64),
}

impl FillThreshold {
    /// `LogicReaderThreshold.DEFAULT`: "50%".
    pub const DEFAULT: Self = Self::Percentage(5_000);
    /// The percentage's top: 100%.
    pub const MAX_PERCENTAGE: u16 = 10_000;

    /// Parse the text the jar's threshold box accepts: a trailing `%` makes a
    /// percentage (clamped to 100%), otherwise a whole number.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(percent) = text.strip_suffix('%') {
            let value: f64 = percent.parse().ok()?;
            if !value.is_finite() {
                return None;
            }
            let hundredths = (value * 100.0).round();
            Some(FillThreshold::Percentage(
                hundredths.clamp(0.0, f64::from(Self::MAX_PERCENTAGE)) as u16,
            ))
        } else {
            text.parse::<u64>().ok().map(FillThreshold::Number)
        }
    }

    /// The saved form: `"50%"` or `"64"`.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            FillThreshold::Percentage(hundredths) => {
                if hundredths % 100 == 0 {
                    format!("{}%", hundredths / 100)
                } else {
                    format!("{}.{:02}%", hundredths / 100, hundredths % 100)
                }
            }
            FillThreshold::Number(count) => count.to_string(),
        }
    }
}

/// The reader's configuration (`LogicReaderConfig`): what it reads, from which
/// face, and the threshold it compares against. It has no input ports and one
/// output port (`logic/reader.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reader {
    /// What the block beside the microchip is read as.
    pub mode: ReaderMode,
    /// The face whose neighbour is read.
    pub direction: Face,
    /// The fullness a container is compared against (item mode).
    pub fill_threshold: FillThreshold,
    /// The signal a comparator output is compared against, 1..=15.
    pub signal_threshold: u8,
    /// How the read value is compared with the threshold.
    pub comparison: Comparison,
}

impl Reader {
    /// `LogicReaderConfig.DEFAULT`: item mode, north, 50%, signal 1, at least.
    pub const DEFAULT: Self = Self {
        mode: ReaderMode::Item,
        direction: Face::North,
        fill_threshold: FillThreshold::DEFAULT,
        signal_threshold: 1,
        comparison: Comparison::GreaterThanOrEqual,
    };
    /// The lowest signal threshold the jar's slider takes.
    pub const MIN_SIGNAL: u8 = 1;
    /// The highest signal threshold.
    pub const MAX_SIGNAL: u8 = 15;
}

impl Default for Reader {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A tag's mode (`LogicTagMode`): a sensor reads the tag bus, an emitter sends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagMode {
    /// No input ports, one output port: yields the strongest ON emitter's
    /// signal once at least `threshold` emitters with its label are ON
    /// (`LogicTagConfig.input` true, the jar's SENSOR).
    Sensor,
    /// One input port, no output ports: sends its input on its label while it
    /// is above zero (the jar's EMITTER).
    Emitter,
}

impl TagMode {
    /// The readout's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            TagMode::Sensor => "sensor",
            TagMode::Emitter => "emitter",
        }
    }
}

/// A tag's configuration (`LogicTagConfig`): its mode, the label it sends and
/// reads on, how many ON emitters a sensor needs, and whether a sensor sees
/// every player's emitters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagConfig {
    /// Sensor or emitter.
    pub mode: TagMode,
    /// The label; case-sensitive, `[a-zA-Z0-9_/]*`, at most [`TagConfig::MAX_LABEL`]
    /// characters, and empty matches only empty (`LogicTagLabel`).
    pub label: String,
    /// How many ON emitters a sensor must see, 1..=100 (`Codec.intRange(1, 100)`);
    /// an emitter ignores it.
    pub threshold: u8,
    /// Whether a sensor sees emitters placed by anyone (`LogicTagConfig.global`).
    /// This port tracks no placer, so every chip is global already (recorded
    /// deviation) and the field only round-trips.
    pub global: bool,
}

impl TagConfig {
    /// `LogicTagConfig.DEFAULT`: a sensor, an empty label, threshold 1.
    pub const DEFAULT: Self = Self {
        mode: TagMode::Sensor,
        label: String::new(),
        threshold: 1,
        global: false,
    };
    /// The lowest threshold the jar's codec takes.
    pub const MIN_THRESHOLD: u8 = 1;
    /// The highest threshold.
    pub const MAX_THRESHOLD: u8 = 100;
    /// `LogicTagLabel.MAX_LENGTH`.
    pub const MAX_LABEL: usize = 24;

    /// `LogicTagConfig.inputPorts`: none for a sensor, one for an emitter.
    #[must_use]
    pub const fn input_ports(&self) -> u8 {
        match self.mode {
            TagMode::Sensor => 0,
            TagMode::Emitter => 1,
        }
    }

    /// `LogicTagConfig.outputPorts`: one for a sensor, none for an emitter.
    #[must_use]
    pub const fn output_ports(&self) -> u8 {
        match self.mode {
            TagMode::Sensor => 1,
            TagMode::Emitter => 0,
        }
    }

    /// Whether `label` is the jar's `[a-zA-Z0-9_/]*`, at most 24 characters
    /// (`LogicTagLabel.PATTERN` and its constructor's length check).
    #[must_use]
    pub fn valid_label(label: &str) -> bool {
        label.len() <= Self::MAX_LABEL
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'/')
    }
}

impl Default for TagConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What sensors see of the tag bus at one evaluation: each label's ON emitter
/// signals.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TagReads {
    signals: BTreeMap<String, Vec<u8>>,
}

impl TagReads {
    /// A sensor's output: the strongest ON emitter signal when at least
    /// `threshold` emitters carry the label, else 0
    /// (`MicrochipTagSection.getSignal`: the count gates, the maximum is the value).
    #[must_use]
    pub fn sense(&self, label: &str, threshold: u8) -> u8 {
        let Some(signals) = self.signals.get(label) else {
            return 0;
        };
        if signals.len() < usize::from(threshold.max(1)) {
            return 0;
        }
        signals.iter().copied().max().unwrap_or(0)
    }
}

/// The tag bus: what each chip currently emits, by label (upstream's
/// `MicrochipTagSystem`). `Ticket` identifies one emitting chip; the glue keys
/// it by level and position, a unit test by a plain number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagTable<Ticket> {
    /// label -> (chip, signal), one entry per emitting chip.
    sections: BTreeMap<String, Vec<(Ticket, u8)>>,
    /// What each chip emitted last tick, so a label it stopped is removed
    /// (`LogicTagAwareness.started` / `stopped`).
    chips: Vec<(Ticket, BTreeMap<String, u8>)>,
}

impl<Ticket> TagTable<Ticket> {
    /// An empty bus.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            sections: BTreeMap::new(),
            chips: Vec::new(),
        }
    }
}

impl<Ticket> Default for TagTable<Ticket> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<Ticket: Clone + PartialEq> TagTable<Ticket> {
    /// One chip's emission this tick: a label it no longer emits is removed, an
    /// ON one replaces that chip's signal (`LogicTagAwareness.postTick`).
    pub fn publish(&mut self, chip: Ticket, emitted: &BTreeMap<String, u8>) {
        let previous = self
            .chips
            .iter()
            .position(|(ticket, _)| *ticket == chip)
            .map(|index| self.chips.remove(index).1)
            .unwrap_or_default();
        for label in previous.keys() {
            if emitted.contains_key(label) {
                continue;
            }
            if let Some(section) = self.sections.get_mut(label) {
                section.retain(|(ticket, _)| *ticket != chip);
                if section.is_empty() {
                    self.sections.remove(label);
                }
            }
        }
        for (label, signal) in emitted {
            if *signal == 0 {
                continue;
            }
            let section = self.sections.entry(label.clone()).or_default();
            match section.iter_mut().find(|(ticket, _)| *ticket == chip) {
                Some((_, stored)) => *stored = *signal,
                None => section.push((chip.clone(), *signal)),
            }
        }
        if !emitted.is_empty() {
            self.chips.push((chip, emitted.clone()));
        }
    }

    /// Forget a chip: its circuit was cleared or its block is gone.
    pub fn forget(&mut self, chip: Ticket) {
        self.publish(chip, &BTreeMap::new());
    }

    /// What a sensor sees right now: every label's ON signals.
    #[must_use]
    pub fn reads(&self) -> TagReads {
        TagReads {
            signals: self
                .sections
                .iter()
                .map(|(label, section)| {
                    (
                        label.clone(),
                        section
                            .iter()
                            .map(|(_, signal)| *signal)
                            .collect::<Vec<u8>>(),
                    )
                })
                .collect(),
        }
    }

    /// The chips emitting right now.
    pub fn chips(&self) -> impl Iterator<Item = &Ticket> {
        self.chips.iter().map(|(ticket, _)| ticket)
    }

    /// Whether the bus holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty() && self.chips.is_empty()
    }
}

/// What a component is. The slice implements the I/O port, the six gates, the
/// RS NOR latch, the T flip-flop, the pulse throttler, the sequencer, the
/// battery, the reader and the tag; the rest of the component library is a
/// recorded gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentKind {
    Io(IoConfig),
    Gate(Gate),
    Latch,
    TFlipFlop,
    PulseThrottler(PulseThrottler),
    Sequencer(Sequencer),
    Battery(Battery),
    Reader(Reader),
    Tag(TagConfig),
    Calculator(Calculator),
    Comparator(Comparator),
    Selector(Selector),
    Randomizer(Randomizer),
}

impl ComponentKind {
    /// `LogicComponent.inputPorts`.
    #[must_use]
    pub const fn input_ports(&self) -> u8 {
        match self {
            ComponentKind::Io(config) => config.input_ports(),
            ComponentKind::Gate(gate) => gate.input_ports(),
            // `RSNORLatchConfig.inputPorts`: set and reset.
            ComponentKind::Latch => 2,
            // `TFlipFlopConfig.inputPorts`: one.
            ComponentKind::TFlipFlop => 1,
            // `PulseThrottlerConfig.inputPorts`: one.
            ComponentKind::PulseThrottler(_) => 1,
            // `LogicSequencerConfig.inputPorts`: the input, and the reset when
            // the reset port is enabled (1..2).
            ComponentKind::Sequencer(config) => {
                if config.reset_port {
                    2
                } else {
                    1
                }
            }
            // `LogicBatteryConfig.inputPorts`: none - its output is the
            // configured strength alone.
            ComponentKind::Battery(_) => 0,
            // `LogicReaderConfig.inputPorts`: none - it reads the block beside
            // the microchip, not the circuit.
            ComponentKind::Reader(_) => 0,
            // `LogicTagConfig.inputPorts`: none for a sensor, one for an emitter.
            ComponentKind::Tag(config) => config.input_ports(),
            // `LogicCalculatorConfig.inputPorts`: the configured 2..=10.
            ComponentKind::Calculator(config) => config.input_ports(),
            // `LogicComparatorConfig.inputPorts`: the B inputs, plus A when it
            // is passed in.
            ComponentKind::Comparator(config) => config.input_ports(),
            // `LogicSelectorConfig.inputPorts`: two in counter mode, one per
            // output in setter mode.
            ComponentKind::Selector(config) => config.input_ports(),
            // `LogicRandomizerConfig.inputPorts`: exactly one.
            ComponentKind::Randomizer(_) => 1,
        }
    }

    /// The item this component is made from (`LogicComponentType.item()`): the
    /// jar's own logic component item, one per kind. A floppy disk's install
    /// charges one of these per component on the board it carries
    /// (`FloppyDiskInstaller.gatherNeededItems`).
    #[must_use]
    pub fn item(&self) -> &'static str {
        match self {
            ComponentKind::Io(_) => "little_big_redstone:io",
            ComponentKind::Gate(gate) => gate.kind.item(),
            ComponentKind::Latch => "little_big_redstone:rs_nor_latch",
            ComponentKind::TFlipFlop => "little_big_redstone:t_flip_flop",
            ComponentKind::PulseThrottler(_) => "little_big_redstone:pulse_throttler",
            ComponentKind::Sequencer(_) => "little_big_redstone:sequencer",
            ComponentKind::Battery(_) => "little_big_redstone:battery",
            ComponentKind::Reader(_) => "little_big_redstone:reader",
            ComponentKind::Tag(_) => "little_big_redstone:tag",
            ComponentKind::Calculator(_) => "little_big_redstone:calculator",
            ComponentKind::Comparator(_) => "little_big_redstone:comparator",
            ComponentKind::Selector(_) => "little_big_redstone:selector",
            ComponentKind::Randomizer(_) => "little_big_redstone:randomizer",
        }
    }
}

/// One component on the board, with the output it last produced. Upstream stores
/// that output in the component's NBT (`LogicGate.mapCodec`'s `output` field), so
/// it is part of the saved state, not a scratch value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    /// The board slot the component occupies (`LogicEntry.slot`).
    pub slot: i32,
    /// What the component is.
    pub kind: ComponentKind,
    /// The signal it last produced on each of its output ports (0 when off).
    pub output: u8,
    /// The T flip-flop's, pulse throttler's and sequencer's remembered input
    /// level, their rising-edge memory (`last_input` in all three codecs);
    /// always false for other kinds.
    pub last_input: bool,
    /// The pulse throttler's tick counter inside its window, or the sequencer's
    /// counter (`processed_ticks` in both codecs); 0 for other kinds.
    pub processed_ticks: u32,
    /// The pulse throttler's latched input strength or the sequencer's last ON
    /// input strength (`stored_signal` and `last_input` in their codecs); 0 for
    /// other kinds.
    pub stored_signal: u8,
    /// The selector's ON output port or the randomizer's last chosen port
    /// (`selected` and `outputIndex` in their codecs), 0-based; `u8::MAX` when
    /// the randomizer drew no port. 0 for other kinds.
    pub selected: u8,
    /// The randomizer's draw source, advanced each tick it runs. Upstream
    /// draws from one shared `RandomSource`; this state is per component and
    /// not saved ([`Rolls`]).
    pub rolls: Rolls,
}

impl Component {
    /// A component with no state yet.
    #[must_use]
    pub const fn new(slot: i32, kind: ComponentKind) -> Self {
        Self {
            slot,
            kind,
            output: 0,
            last_input: false,
            processed_ticks: 0,
            stored_signal: 0,
            selected: 0,
            rolls: Rolls::new(0x5EED_0000 ^ slot as u32),
        }
    }
}

/// One end of a wire: a component slot and one of its ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Port {
    /// The component's board slot.
    pub slot: i32,
    /// The port's index on that component.
    pub index: u8,
}

/// A wire from an output port to an input port (`Wire`). Wires carry a signal
/// with no loss, as the guide's scenes assume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wire {
    /// The port the signal comes from.
    pub output: Port,
    /// The port it goes to.
    pub input: Port,
}

/// What one evaluation saw and produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Live {
    /// The signal arriving at each face, by [`Face::index`].
    pub inputs: [u8; FACE_COUNT],
    /// The signal each face emits, by [`Face::index`].
    pub power: [u8; FACE_COUNT],
    /// Whether each face is live (an input seeing power, or an output emitting),
    /// which is the block's six face properties upstream.
    pub active: [bool; FACE_COUNT],
}

impl Live {
    /// Nothing arriving, nothing emitted.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            inputs: [0; FACE_COUNT],
            power: [0; FACE_COUNT],
            active: [false; FACE_COUNT],
        }
    }
}

impl Default for Live {
    fn default() -> Self {
        Self::dark()
    }
}

/// What one face of a microchip draws over its block texture: the redstone-face
/// overlay of the faces that carry a port (`MicrochipBakedModel`'s second
/// element, drawn on the sides `MicrochipModelData` names and textured by the
/// block state's face property).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceMark {
    /// No port on this face: nothing is drawn over the block's own texture.
    None,
    /// A port with no signal: the dark mark.
    Off,
    /// A port with power: the red mark.
    On,
}

/// The mark on each face: a face carrying a port is marked, the red mark while
/// the face is live and the dark one otherwise (`MicrochipBakedModel.getQuads`
/// chooses the on or off overlay by the block state's face property, and draws
/// it on the sides `RedstoneAwareness.getSides` names).
#[must_use]
pub fn face_marks(ports: [bool; FACE_COUNT], active: [bool; FACE_COUNT]) -> [FaceMark; FACE_COUNT] {
    std::array::from_fn(|index| match (ports[index], active[index]) {
        (false, _) => FaceMark::None,
        (true, false) => FaceMark::Off,
        (true, true) => FaceMark::On,
    })
}

/// The face overlay the crouch highlight draws, by [`Face::index`]: the jar's
/// own texture per direction (`MicrochipOverlayRenderer` draws
/// `LBRClientRenderTypes.microchipOverlay(hitResult.getDirection())`), whose
/// colour names the face - white up, yellow down, green north, blue south,
/// orange west, red east.
pub const HIGHLIGHT_OVERLAYS: [&str; FACE_COUNT] = [
    "little_big_redstone:block/microchip/overlay_down",
    "little_big_redstone:block/microchip/overlay_up",
    "little_big_redstone:block/microchip/overlay_north",
    "little_big_redstone:block/microchip/overlay_south",
    "little_big_redstone:block/microchip/overlay_west",
    "little_big_redstone:block/microchip/overlay_east",
];

/// One face's crouch-highlight overlay.
#[must_use]
pub fn highlight_overlay(face: Face) -> &'static str {
    HIGHLIGHT_OVERLAYS[face.index()]
}

/// What the crouch highlight draws: the targeted face's own overlay while the
/// player crouches, nothing otherwise (`MicrochipOverlayRenderer`: the local
/// player `isCrouching()` and the crosshair is on a microchip, then it draws
/// the overlay of the hit direction).
#[must_use]
pub fn crouch_highlight(crouching: bool, target: Option<Face>) -> Option<&'static str> {
    if !crouching {
        return None;
    }
    target.map(highlight_overlay)
}

/// One slot of the container beside the microchip: how many of an item it
/// holds and the most it could hold of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotFill {
    /// How many the slot holds.
    pub count: u32,
    /// The slot's limit for that item.
    pub max_stack: u32,
}

/// What the container beside the microchip holds, slot by slot, as the reader
/// counts it (`LogicReader.processTickInternal`'s handler walk).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContainerRead {
    /// Every slot the side reaches, empty ones included.
    pub slots: Vec<SlotFill>,
}

impl ContainerRead {
    /// `totalItems`: the sum of every slot's count.
    #[must_use]
    pub fn total_items(&self) -> u64 {
        self.slots.iter().map(|slot| u64::from(slot.count)).sum()
    }

    /// `filledSlots`: the sum of each non-empty slot's share of its maximum.
    #[must_use]
    pub fn filled_slots(&self) -> f64 {
        self.slots
            .iter()
            .filter(|slot| slot.count > 0 && slot.max_stack > 0)
            .map(|slot| f64::from(slot.count) / f64::from(slot.max_stack))
            .sum()
    }

    /// The share of the container's slots that is filled, 0.0..=1.0.
    #[must_use]
    pub fn fill_fraction(&self) -> f64 {
        if self.slots.is_empty() {
            0.0
        } else {
            self.filled_slots() / self.slots.len() as f64
        }
    }

    /// The comparator signal a container this full emits
    /// (`AbstractContainerMenu.getRedstoneSignalFromContainer`): the filled
    /// share scaled to 14, plus one when it holds anything.
    #[must_use]
    pub fn comparator_signal(&self) -> u8 {
        let slots = self.slots.len().max(1) as f64;
        let signal = (self.filled_slots() / slots * 14.0).floor() as u32
            + u32::from(self.slots.iter().any(|slot| slot.count > 0));
        u8::try_from(signal.min(15)).unwrap_or(15)
    }
}

/// The world reads a circuit's components can ask for: the container beside the
/// microchip, when there is one (the reader's capability awareness), and the tag
/// bus (the tag's awareness).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldReads {
    /// The container at each face's neighbour, read once per evaluation.
    pub containers: [Option<ContainerRead>; FACE_COUNT],
    /// The tag bus at this evaluation.
    pub tags: TagReads,
}

impl Default for WorldReads {
    fn default() -> Self {
        Self {
            containers: std::array::from_fn(|_| None),
            tags: TagReads::default(),
        }
    }
}

/// One of vanilla's sixteen dye colours, as a sticky note's own or its text's.
///
/// Upstream's `DyeColor` is the same enum: the note's colour picks the item the
/// note is made of (`<colour>_sticky_note`) and the default colour of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteColor {
    White,
    Orange,
    Magenta,
    LightBlue,
    Yellow,
    Lime,
    Pink,
    Gray,
    LightGray,
    Cyan,
    Purple,
    Blue,
    Brown,
    Green,
    Red,
    Black,
}

impl NoteColor {
    /// Every colour, in `DyeColor` order.
    pub const ALL: [Self; 16] = [
        Self::White,
        Self::Orange,
        Self::Magenta,
        Self::LightBlue,
        Self::Yellow,
        Self::Lime,
        Self::Pink,
        Self::Gray,
        Self::LightGray,
        Self::Cyan,
        Self::Purple,
        Self::Blue,
        Self::Brown,
        Self::Green,
        Self::Red,
        Self::Black,
    ];

    /// The colour's id, as the game and the saved compound name it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Orange => "orange",
            Self::Magenta => "magenta",
            Self::LightBlue => "light_blue",
            Self::Yellow => "yellow",
            Self::Lime => "lime",
            Self::Pink => "pink",
            Self::Gray => "gray",
            Self::LightGray => "light_gray",
            Self::Cyan => "cyan",
            Self::Purple => "purple",
            Self::Blue => "blue",
            Self::Brown => "brown",
            Self::Green => "green",
            Self::Red => "red",
            Self::Black => "black",
        }
    }

    /// A colour by its name (`white`, `light_blue`, ...), the saved compound's form.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.name() == text)
    }

    /// The colour whose sticky note item is `id` (`NoteColor::item`'s inverse):
    /// what a note item put on the board is made of.
    #[must_use]
    pub fn from_item(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|color| color.item() == id)
    }

    /// The colour a note's text takes when none is chosen
    /// (`StickyNoteItem.getDefaultTextColor`): white on gray and black, black
    /// on every other colour.
    #[must_use]
    pub const fn default_text_color(self) -> Self {
        match self {
            Self::Gray | Self::Black => Self::White,
            _ => Self::Black,
        }
    }

    /// The colour item a note of this colour is made of:
    /// `little_big_redstone:<colour>_sticky_note`.
    #[must_use]
    pub const fn item(self) -> &'static str {
        match self {
            Self::White => "little_big_redstone:white_sticky_note",
            Self::Orange => "little_big_redstone:orange_sticky_note",
            Self::Magenta => "little_big_redstone:magenta_sticky_note",
            Self::LightBlue => "little_big_redstone:light_blue_sticky_note",
            Self::Yellow => "little_big_redstone:yellow_sticky_note",
            Self::Lime => "little_big_redstone:lime_sticky_note",
            Self::Pink => "little_big_redstone:pink_sticky_note",
            Self::Gray => "little_big_redstone:gray_sticky_note",
            Self::LightGray => "little_big_redstone:light_gray_sticky_note",
            Self::Cyan => "little_big_redstone:cyan_sticky_note",
            Self::Purple => "little_big_redstone:purple_sticky_note",
            Self::Blue => "little_big_redstone:blue_sticky_note",
            Self::Brown => "little_big_redstone:brown_sticky_note",
            Self::Green => "little_big_redstone:green_sticky_note",
            Self::Red => "little_big_redstone:red_sticky_note",
            Self::Black => "little_big_redstone:black_sticky_note",
        }
    }
}

/// The note slots the note-board menu exposes: a 9x6 grid, the largest
/// vanilla-standard container layout. Upstream has no note slots at all - its
/// board is a pixel canvas edited in a GUI - so the port's menu substitutes a
/// fixed set of note slots, and this is also the board's note capacity.
pub const NOTE_BOARD_SLOTS: usize = 54;

/// The board cell a note-board slot stands for: a 9-wide grid of 16-unit cells
/// inside the chip's 480x256 board, so a note placed in a menu slot lands on a
/// free part of the board.
#[must_use]
pub fn note_board_cell(slot: usize) -> (i32, i32) {
    let slot = i32::try_from(slot).unwrap_or(i32::MAX);
    (16 * (slot % 9), 16 * (slot / 9))
}

/// The note-board menu's rows: the board's note slots as a 9-wide grid, the
/// chest-menu shape a native `open_menu` takes (1 to 6 rows).
pub const NOTE_BOARD_ROWS: u8 = 6;

/// What the note-board menu's cursor holds, as a click on one of its slots cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorHold {
    /// Nothing.
    Empty,
    /// A sticky note of one of the sixteen colours.
    Note,
    /// Any other item.
    Other,
}

/// What a click on one of the note-board menu's slots does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteClick {
    /// The cursor holds a sticky note and the slot is free: the note is pinned there.
    Place,
    /// The cursor is empty and the slot holds a note: the note goes back to the cursor.
    Take,
    /// Nothing moves.
    Refuse,
}

/// The rule for a click on a note-board slot: a note on the cursor fills a free
/// slot, an empty cursor empties a taken one, and anything else moves nothing
/// (`MicrochipWidget`'s place/remove, as the port's menu slots express it: no
/// swap and no merge, since a note is one item in one slot).
#[must_use]
pub fn note_click(cursor: CursorHold, slot_occupied: bool) -> NoteClick {
    match (cursor, slot_occupied) {
        (CursorHold::Note, false) => NoteClick::Place,
        (CursorHold::Empty, true) => NoteClick::Take,
        _ => NoteClick::Refuse,
    }
}

/// The note-board menu's title: the microchip block's own name, as upstream's
/// `MicrochipBlockEntity.getDisplayName` is the block's description id
/// (`block.little_big_redstone.red_microchip` reads "Red Microchip").
#[must_use]
pub fn microchip_title(block_id: &str) -> String {
    let name = block_id.rsplit(':').next().unwrap_or(block_id);
    let mut title = String::with_capacity(name.len());
    for word in name.split('_') {
        if !title.is_empty() && !word.is_empty() {
            title.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            title.push(first.to_ascii_uppercase());
            title.push_str(chars.as_str());
        }
    }
    title
}

/// One sticky note on a microchip's board (`StickyNoteEntry`): text pinned at a
/// board position, in a colour, with a text colour and whether it may still be
/// edited. Notes are board decoration: they take no part in the redstone
/// evaluation, and they are saved beside the components and the wires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyNote {
    /// The note's slot on the board; unique per board, the lowest free one.
    pub slot: i32,
    /// The board position, in board cells.
    pub x: i32,
    /// The board position, in board cells.
    pub y: i32,
    /// The note's own colour (the item it is made of).
    pub color: NoteColor,
    /// The text on the note.
    pub text: String,
    /// The colour the text is drawn in.
    pub text_color: NoteColor,
    /// Whether the note may still be edited (the jar's seal recipe clears it).
    pub editable: bool,
}

impl StickyNote {
    /// A note in `color` at `x,y` carrying `text`, with the colour's default
    /// text colour, still editable.
    #[must_use]
    pub fn new(slot: i32, x: i32, y: i32, color: NoteColor, text: impl Into<String>) -> Self {
        Self {
            slot,
            x,
            y,
            color,
            text: text.into(),
            text_color: color.default_text_color(),
            editable: true,
        }
    }

    /// The status readout line: the slot, colour, position, the text colour
    /// when it differs from the colour's default, the text, and whether the
    /// note is sealed.
    #[must_use]
    pub fn line(&self) -> String {
        let mut line = format!(
            "lbr: note {}: {} at {},{}",
            self.slot,
            self.color.name(),
            self.x,
            self.y
        );
        if self.text_color != self.color.default_text_color() {
            line.push_str(&format!(" (text {})", self.text_color.name()));
        }
        line.push_str(&format!(": {}", self.text));
        if !self.editable {
            line.push_str(" (sealed)");
        }
        line
    }
}

/// A microchip's circuit: components, the wires between them, and the board's
/// sticky notes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Circuit {
    components: Vec<Component>,
    wires: Vec<Wire>,
    notes: Vec<StickyNote>,
}

impl Circuit {
    /// An empty board.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The guide's gate scenes (`logic/and_gate.md`, `logic/or_gate.md`,
    /// `logic/xor_gate.md`, `logic/nand_gate.md`, `logic/nor_gate.md`,
    /// `logic/not_gate.md`): one input port per input face, the gate, one output
    /// port, wired input ports → the gate's ports in order, gate → output.
    ///
    /// # Errors
    /// [`CommandError::WrongInputCount`] when `inputs` is outside the gate's own
    /// range, and [`CommandError::DuplicateFace`] when a face is named twice — a
    /// face may carry one port only (`logic/io.md`).
    pub fn with_gate(gate: GateKind, inputs: &[Face], output: Face) -> Result<Self, CommandError> {
        let configured = check_layout(gate, inputs, output)?;
        let count = configured.inputs;
        let mut circuit = Self::new();
        for (slot, face) in inputs.iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face: *face,
                    ..IoConfig::default()
                }),
            ));
        }
        let gate_slot = i32::from(count);
        circuit.push_component(Component::new(gate_slot, ComponentKind::Gate(configured)));
        let output_slot = gate_slot + 1;
        circuit.push_component(Component::new(
            output_slot,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        for (slot, port) in (0..count).enumerate() {
            circuit.push_wire(Wire {
                output: Port {
                    slot: slot as i32,
                    index: 0,
                },
                input: Port {
                    slot: gate_slot,
                    index: port,
                },
            });
        }
        circuit.push_wire(Wire {
            output: Port {
                slot: gate_slot,
                index: 0,
            },
            input: Port {
                slot: output_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// The RS NOR latch scene (`logic/rs_nor_latch.md`): a set input port, a
    /// reset input port, the latch and one output port, wired set -> the
    /// latch's port 0, reset -> port 1, the latch -> the output.
    ///
    /// # Errors
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_latch(set: Face, reset: Face, output: Face) -> Result<Self, CommandError> {
        check_faces(&[set, reset, output])?;
        let mut circuit = Self::new();
        for (slot, face) in [set, reset].into_iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face,
                    ..IoConfig::default()
                }),
            ));
        }
        circuit.push_component(Component::new(2, ComponentKind::Latch));
        circuit.push_component(Component::new(
            3,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        for index in 0..2u8 {
            circuit.push_wire(Wire {
                output: Port {
                    slot: i32::from(index),
                    index: 0,
                },
                input: Port { slot: 2, index },
            });
        }
        circuit.push_wire(Wire {
            output: Port { slot: 2, index: 0 },
            input: Port { slot: 3, index: 0 },
        });
        Ok(circuit)
    }

    /// The T flip-flop scene (`logic/t_flip_flop.md`): one input port, the
    /// flip-flop and one output port, wired input -> its port 0, flip-flop ->
    /// the output.
    ///
    /// # Errors
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_t_flip_flop(input: Face, output: Face) -> Result<Self, CommandError> {
        check_faces(&[input, output])?;
        let mut circuit = Self::new();
        circuit.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: input,
                ..IoConfig::default()
            }),
        ));
        circuit.push_component(Component::new(1, ComponentKind::TFlipFlop));
        circuit.push_component(Component::new(
            2,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port { slot: 1, index: 0 },
        });
        circuit.push_wire(Wire {
            output: Port { slot: 1, index: 0 },
            input: Port { slot: 2, index: 0 },
        });
        Ok(circuit)
    }

    /// The pulse throttler scene (`logic/pulse_throttler.md`): one input port,
    /// the throttler and one output port, wired input -> its port 0, throttler
    /// -> the output.
    ///
    /// # Errors
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_pulse_throttler(
        input: Face,
        output: Face,
        throttler: PulseThrottler,
    ) -> Result<Self, CommandError> {
        check_faces(&[input, output])?;
        let mut circuit = Self::new();
        circuit.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: input,
                ..IoConfig::default()
            }),
        ));
        circuit.push_component(Component::new(1, ComponentKind::PulseThrottler(throttler)));
        circuit.push_component(Component::new(
            2,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port { slot: 1, index: 0 },
        });
        circuit.push_wire(Wire {
            output: Port { slot: 1, index: 0 },
            input: Port { slot: 2, index: 0 },
        });
        Ok(circuit)
    }

    /// The sequencer scene (`logic/sequencer.md`): the input port, optionally a
    /// reset input port, the sequencer and one output port, wired input -> its
    /// port 0, reset -> port 1 and sequencer -> the output. The config's
    /// `reset_port` follows the reset face (it is the second port's reason).
    ///
    /// # Errors
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_sequencer(
        input: Face,
        reset: Option<Face>,
        output: Face,
        mut config: Sequencer,
    ) -> Result<Self, CommandError> {
        let mut faces = vec![input, output];
        if let Some(reset) = reset {
            faces.push(reset);
        }
        check_faces(&faces)?;
        config.reset_port = reset.is_some();
        let mut circuit = Self::new();
        circuit.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: input,
                ..IoConfig::default()
            }),
        ));
        let sequencer_slot = if let Some(reset) = reset {
            circuit.push_component(Component::new(
                1,
                ComponentKind::Io(IoConfig {
                    face: reset,
                    ..IoConfig::default()
                }),
            ));
            2
        } else {
            1
        };
        circuit.push_component(Component::new(
            sequencer_slot,
            ComponentKind::Sequencer(config),
        ));
        let output_slot = sequencer_slot + 1;
        circuit.push_component(Component::new(
            output_slot,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port {
                slot: sequencer_slot,
                index: 0,
            },
        });
        if reset.is_some() {
            circuit.push_wire(Wire {
                output: Port { slot: 1, index: 0 },
                input: Port {
                    slot: sequencer_slot,
                    index: 1,
                },
            });
        }
        circuit.push_wire(Wire {
            output: Port {
                slot: sequencer_slot,
                index: 0,
            },
            input: Port {
                slot: output_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// The battery scene (`logic/battery.md`): the battery and one output port
    /// on `output`, wired battery -> the port. It has no input port
    /// (`LogicBatteryConfig.inputPorts` is 0..0).
    #[must_use]
    pub fn with_battery(output: Face, battery: Battery) -> Self {
        let mut circuit = Self::new();
        circuit.push_component(Component::new(0, ComponentKind::Battery(battery)));
        circuit.push_component(Component::new(
            1,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port { slot: 1, index: 0 },
        });
        circuit
    }

    /// The reader scene (`logic/reader.md`): the reader and one output port on
    /// `output`, wired reader -> the port. It has no input port
    /// (`LogicReaderConfig.inputPorts` is 0..0); `direction` is the face whose
    /// neighbour it reads.
    ///
    /// # Errors
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_reader(
        direction: Face,
        output: Face,
        mut reader: Reader,
    ) -> Result<Self, CommandError> {
        check_faces(&[direction, output])?;
        reader.direction = direction;
        let mut circuit = Self::new();
        circuit.push_component(Component::new(0, ComponentKind::Reader(reader)));
        circuit.push_component(Component::new(
            1,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port { slot: 1, index: 0 },
        });
        Ok(circuit)
    }

    /// The tag scene (`logic/tag.md`): one input port and one emitter per
    /// emitter face, one sensor and one output port on the sensor face, wired
    /// input ports -> emitters, sensor -> output. A sensor has no input port and
    /// an emitter no output port (`LogicTagConfig.inputPorts`/`outputPorts`).
    ///
    /// # Errors
    /// [`CommandError::BadLabel`] for a label the jar's pattern refuses,
    /// [`CommandError::WrongArity`] without an emitter face,
    /// [`CommandError::DuplicateFace`] when a face is named twice, and
    /// [`CommandError::BadTagThreshold`] outside 1..=100.
    pub fn with_tag(
        label: &str,
        emitters: &[Face],
        sensor: Face,
        threshold: u8,
    ) -> Result<Self, CommandError> {
        let label = check_label(label)?;
        if emitters.is_empty() {
            return Err(CommandError::WrongArity);
        }
        let mut faces = emitters.to_vec();
        faces.push(sensor);
        check_faces(&faces)?;
        if !(TagConfig::MIN_THRESHOLD..=TagConfig::MAX_THRESHOLD).contains(&threshold) {
            return Err(CommandError::BadTagThreshold(threshold.to_string()));
        }
        let mut circuit = Self::new();
        for (slot, face) in emitters.iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face: *face,
                    ..IoConfig::default()
                }),
            ));
        }
        let first_tag = i32::try_from(emitters.len()).map_err(|_| CommandError::WrongArity)?;
        for index in 0..emitters.len() {
            circuit.push_component(Component::new(
                first_tag + index as i32,
                ComponentKind::Tag(TagConfig {
                    mode: TagMode::Emitter,
                    label: label.clone(),
                    ..TagConfig::DEFAULT
                }),
            ));
        }
        let sensor_slot =
            first_tag + i32::try_from(emitters.len()).map_err(|_| CommandError::WrongArity)?;
        circuit.push_component(Component::new(
            sensor_slot,
            ComponentKind::Tag(TagConfig {
                mode: TagMode::Sensor,
                label,
                threshold,
                ..TagConfig::DEFAULT
            }),
        ));
        let output_slot = sensor_slot + 1;
        circuit.push_component(Component::new(
            output_slot,
            ComponentKind::Io(IoConfig {
                input: false,
                face: sensor,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        for index in 0..emitters.len() {
            circuit.push_wire(Wire {
                output: Port {
                    slot: index as i32,
                    index: 0,
                },
                input: Port {
                    slot: first_tag + index as i32,
                    index: 0,
                },
            });
        }
        circuit.push_wire(Wire {
            output: Port {
                slot: sensor_slot,
                index: 0,
            },
            input: Port {
                slot: output_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// The calculator scene (`logic/calculator.md`): one input port per input
    /// face, the calculator and one output port on `output`, wired input ports
    /// -> the calculator's ports in order, calculator -> output.
    ///
    /// # Errors
    /// [`CommandError::WrongCalculatorInputs`] outside `2..=10` inputs and
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_calculator(
        inputs: &[Face],
        output: Face,
        mode: CalculatorMode,
    ) -> Result<Self, CommandError> {
        let count = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
        let calculator = Calculator::new(mode, count);
        if !calculator.accepts(count) {
            return Err(CommandError::WrongCalculatorInputs(count));
        }
        let mut faces = inputs.to_vec();
        faces.push(output);
        check_faces(&faces)?;
        let mut circuit = Self::new();
        for (slot, face) in inputs.iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face: *face,
                    ..IoConfig::default()
                }),
            ));
        }
        let calculator_slot = i32::from(count);
        circuit.push_component(Component::new(
            calculator_slot,
            ComponentKind::Calculator(calculator),
        ));
        let output_slot = calculator_slot + 1;
        circuit.push_component(Component::new(
            output_slot,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        for (slot, port) in (0..count).enumerate() {
            circuit.push_wire(Wire {
                output: Port {
                    slot: slot as i32,
                    index: 0,
                },
                input: Port {
                    slot: calculator_slot,
                    index: port,
                },
            });
        }
        circuit.push_wire(Wire {
            output: Port {
                slot: calculator_slot,
                index: 0,
            },
            input: Port {
                slot: output_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// The comparator scene (`logic/comparator.md`): one input port per input
    /// face, the comparator and one output port on `output`, wired input ports
    /// -> the comparator's ports in order, comparator -> output. `inputs` are
    /// the faces in port order: A first when the strength is 0 (A is passed
    /// in), then B.
    ///
    /// # Errors
    /// [`CommandError::WrongComparatorInputs`] outside 1..=10 B inputs and
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_comparator(
        inputs: &[Face],
        output: Face,
        mut comparator: Comparator,
    ) -> Result<Self, CommandError> {
        let count = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
        let b_count = count.saturating_sub(u8::from(comparator.signal_strength == 0));
        if !comparator.accepts(b_count) {
            return Err(CommandError::WrongComparatorInputs(b_count));
        }
        comparator.inputs = b_count;
        let mut faces = inputs.to_vec();
        faces.push(output);
        check_faces(&faces)?;
        let mut circuit = Self::new();
        for (slot, face) in inputs.iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face: *face,
                    ..IoConfig::default()
                }),
            ));
        }
        let comparator_slot = i32::from(count);
        circuit.push_component(Component::new(
            comparator_slot,
            ComponentKind::Comparator(comparator),
        ));
        let output_slot = comparator_slot + 1;
        circuit.push_component(Component::new(
            output_slot,
            ComponentKind::Io(IoConfig {
                input: false,
                face: output,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        for (slot, port) in (0..count).enumerate() {
            circuit.push_wire(Wire {
                output: Port {
                    slot: slot as i32,
                    index: 0,
                },
                input: Port {
                    slot: comparator_slot,
                    index: port,
                },
            });
        }
        circuit.push_wire(Wire {
            output: Port {
                slot: comparator_slot,
                index: 0,
            },
            input: Port {
                slot: output_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// The selector scene (`logic/selector.md`): one input port per input face,
    /// the selector and one output port per output face, wired input ports ->
    /// the selector's ports in order and each selector output port -> its own
    /// output port. The first output starts selected.
    ///
    /// # Errors
    /// [`CommandError::WrongSelectorOutputs`] outside 2..=10 outputs,
    /// [`CommandError::WrongSelectorInputs`] when the face list does not carry
    /// the mode's input count, and [`CommandError::DuplicateFace`] when a face
    /// is named twice.
    pub fn with_selector(
        inputs: &[Face],
        outputs: &[Face],
        mut selector: Selector,
    ) -> Result<Self, CommandError> {
        let output_count = u8::try_from(outputs.len()).unwrap_or(u8::MAX);
        if !selector.accepts(output_count) {
            return Err(CommandError::WrongSelectorOutputs(output_count.to_string()));
        }
        selector.outputs = output_count;
        let input_count = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
        if input_count != selector.input_ports() {
            return Err(CommandError::WrongSelectorInputs {
                mode: selector.mode,
                got: input_count,
            });
        }
        let mut faces = inputs.to_vec();
        faces.extend_from_slice(outputs);
        check_faces(&faces)?;
        let mut circuit = Self::new();
        for (slot, face) in inputs.iter().enumerate() {
            circuit.push_component(Component::new(
                slot as i32,
                ComponentKind::Io(IoConfig {
                    face: *face,
                    ..IoConfig::default()
                }),
            ));
        }
        let selector_slot = i32::from(input_count);
        circuit.push_component(Component::new(
            selector_slot,
            ComponentKind::Selector(selector),
        ));
        for (port, face) in outputs.iter().enumerate() {
            let slot = selector_slot + 1 + port as i32;
            circuit.push_component(Component::new(
                slot,
                ComponentKind::Io(IoConfig {
                    input: false,
                    face: *face,
                    signal_strength: 15,
                    ..IoConfig::default()
                }),
            ));
            circuit.push_wire(Wire {
                output: Port {
                    slot: selector_slot,
                    index: u8::try_from(port).unwrap_or(u8::MAX),
                },
                input: Port { slot, index: 0 },
            });
        }
        for (slot, port) in (0..input_count).enumerate() {
            circuit.push_wire(Wire {
                output: Port {
                    slot: slot as i32,
                    index: 0,
                },
                input: Port {
                    slot: selector_slot,
                    index: port,
                },
            });
        }
        Ok(circuit)
    }

    /// The randomizer scene (`logic/randomizer.md`): one input port, the
    /// randomizer and one output port per output face, wired input -> the
    /// randomizer and each randomizer output port -> its own output port.
    ///
    /// # Errors
    /// [`CommandError::WrongRandomizerOutputs`] outside 1..=10 outputs and
    /// [`CommandError::DuplicateFace`] when a face is named twice.
    pub fn with_randomizer(
        input: Face,
        outputs: &[Face],
        mut randomizer: Randomizer,
    ) -> Result<Self, CommandError> {
        let output_count = u8::try_from(outputs.len()).unwrap_or(u8::MAX);
        if !randomizer.accepts(output_count) {
            return Err(CommandError::WrongRandomizerOutputs(
                output_count.to_string(),
            ));
        }
        randomizer.outputs = output_count;
        let mut faces = vec![input];
        faces.extend_from_slice(outputs);
        check_faces(&faces)?;
        let mut circuit = Self::new();
        circuit.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: input,
                ..IoConfig::default()
            }),
        ));
        let randomizer_slot = 1;
        let mut component = Component::new(randomizer_slot, ComponentKind::Randomizer(randomizer));
        // Upstream starts with `outputIndex = -1`: nothing drawn yet.
        component.selected = u8::MAX;
        circuit.push_component(component);
        for (port, face) in outputs.iter().enumerate() {
            let slot = randomizer_slot + 1 + port as i32;
            circuit.push_component(Component::new(
                slot,
                ComponentKind::Io(IoConfig {
                    input: false,
                    face: *face,
                    signal_strength: 15,
                    ..IoConfig::default()
                }),
            ));
            circuit.push_wire(Wire {
                output: Port {
                    slot: randomizer_slot,
                    index: u8::try_from(port).unwrap_or(u8::MAX),
                },
                input: Port { slot, index: 0 },
            });
        }
        circuit.push_wire(Wire {
            output: Port { slot: 0, index: 0 },
            input: Port {
                slot: randomizer_slot,
                index: 0,
            },
        });
        Ok(circuit)
    }

    /// Retarget the output port on `face`: the strength it emits (`0` passes the
    /// gate's own value through) and whether it powers weakly or strongly
    /// (`LogicIO.processTickInternal`). Upstream sets this in the port's config
    /// panel; the command surface sets it here.
    ///
    /// # Errors
    /// [`CommandError::NoPort`] when `face` carries no output port.
    pub fn set_output_port(
        &mut self,
        face: Face,
        strength: u8,
        power_type: PowerType,
    ) -> Result<(), CommandError> {
        let Some(component) = self.components.iter_mut().find(|component| {
            matches!(&component.kind, ComponentKind::Io(config) if !config.input && config.face == face)
        }) else {
            return Err(CommandError::NoPort(face));
        };
        if let ComponentKind::Io(config) = &mut component.kind {
            config.signal_strength = strength.min(15);
            config.power_type = power_type;
        }
        Ok(())
    }

    /// The board's components, in storage order.
    #[must_use]
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The board's wires, in storage order.
    #[must_use]
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    /// The board's sticky notes, in storage order.
    #[must_use]
    pub fn notes(&self) -> &[StickyNote] {
        &self.notes
    }

    /// The note-board menu's slots, one per board slot: the note saved there,
    /// or none. Upstream's board GUI draws one widget per note; the menu lists
    /// the same notes by slot, so a note's board slot is its menu slot.
    #[must_use]
    pub fn note_board_slots(&self) -> Vec<Option<&StickyNote>> {
        let mut slots: Vec<Option<&StickyNote>> = vec![None; NOTE_BOARD_SLOTS];
        for note in &self.notes {
            if let Ok(index) = usize::try_from(note.slot)
                && index < NOTE_BOARD_SLOTS
            {
                slots[index] = Some(note);
            }
        }
        slots
    }

    /// Add a note at `x,y`, taking the lowest free slot and returning it
    /// (`MicrochipStickyNotes.add`).
    ///
    /// # Errors
    /// [`CommandError::NoteOutsideBoard`] when the position is negative, and
    /// [`CommandError::NoteBoardFull`] when every note-board slot is taken.
    pub fn add_note(
        &mut self,
        x: i32,
        y: i32,
        color: NoteColor,
        text: &str,
    ) -> Result<i32, CommandError> {
        if x < 0 || y < 0 {
            return Err(CommandError::NoteOutsideBoard { x, y });
        }
        if self.notes.len() >= NOTE_BOARD_SLOTS {
            return Err(CommandError::NoteBoardFull);
        }
        let mut slot = 0;
        while self.has_note_slot(slot) {
            slot += 1;
        }
        self.notes.push(StickyNote::new(slot, x, y, color, text));
        Ok(slot)
    }

    /// The note in `slot`, if the board holds one.
    #[must_use]
    pub fn note_at(&self, slot: i32) -> Option<&StickyNote> {
        self.notes.iter().find(|note| note.slot == slot)
    }

    /// Put a note in exactly `slot`, replacing the one there (the board GUI's
    /// slot write; `MicrochipStickyNotes`' container keyed by slot). Returns
    /// whether the board changed.
    pub fn place_note(
        &mut self,
        slot: usize,
        x: i32,
        y: i32,
        color: NoteColor,
        text: &str,
    ) -> bool {
        if slot >= NOTE_BOARD_SLOTS {
            return false;
        }
        let Ok(slot) = i32::try_from(slot) else {
            return false;
        };
        let next = StickyNote::new(slot, x, y, color, text);
        match self.notes.iter_mut().find(|note| note.slot == slot) {
            Some(note) => {
                if *note == next {
                    return false;
                }
                *note = next;
                true
            }
            None => {
                self.notes.push(next);
                true
            }
        }
    }

    /// Whether a note already holds `slot` (a loader drops a duplicate).
    #[must_use]
    pub fn has_note_slot(&self, slot: i32) -> bool {
        self.notes.iter().any(|note| note.slot == slot)
    }

    /// Remove the note in `slot`.
    ///
    /// # Errors
    /// [`CommandError::NoNote`] when the board holds no note in that slot.
    pub fn remove_note(&mut self, slot: i32) -> Result<(), CommandError> {
        match self.notes.iter().position(|note| note.slot == slot) {
            Some(index) => {
                self.notes.remove(index);
                Ok(())
            }
            None => Err(CommandError::NoNote(slot)),
        }
    }

    /// Replace the board's notes: a component edit keeps them (upstream's notes
    /// are a separate container, edited independently) and a loader restores them.
    pub fn replace_notes(&mut self, notes: Vec<StickyNote>) {
        self.notes = notes;
    }

    /// Add a note read from a saved compound (a loader builds a board this way).
    pub fn push_note(&mut self, note: StickyNote) {
        self.notes.push(note);
    }

    /// The items a chip holding this board needs: one logic component item per
    /// component, one sticky note item per note and one redstone bit per wire
    /// (`FloppyDiskInstaller.asItems`), merged per id and sorted by id.
    #[must_use]
    pub fn component_cost(&self) -> Vec<ItemCost> {
        let mut cost = Vec::new();
        for component in &self.components {
            add_cost(&mut cost, component.kind.item(), 1);
        }
        for note in &self.notes {
            add_cost(&mut cost, note.color.item(), 1);
        }
        let wires = u32::try_from(self.wires.len()).unwrap_or(u32::MAX);
        add_cost(&mut cost, "little_big_redstone:redstone_bit", wires);
        cost.sort();
        cost
    }

    /// Whether the board holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.notes.is_empty()
    }

    /// Add a component (a loader builds a board this way).
    pub fn push_component(&mut self, component: Component) {
        self.components.push(component);
    }

    /// Add a wire (a loader builds a board this way).
    pub fn push_wire(&mut self, wire: Wire) {
        self.wires.push(wire);
    }

    /// The order the components tick in: every component after the ones feeding
    /// it, ties broken by slot. Components in a feedback loop come last, in slot
    /// order (upstream's BFS traversal orders a cycle differently; the slice
    /// builds acyclic circuits — recorded as a deviation).
    #[must_use]
    pub fn order(&self) -> Vec<usize> {
        let mut indegree = vec![0usize; self.components.len()];
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for wire in &self.wires {
            let (Some(source), Some(target)) = (
                self.index_of(wire.output.slot),
                self.index_of(wire.input.slot),
            ) else {
                continue;
            };
            if source == target || edges.contains(&(source, target)) {
                continue;
            }
            edges.push((source, target));
            indegree[target] += 1;
        }
        let mut order: Vec<usize> = Vec::with_capacity(self.components.len());
        let mut ready: Vec<usize> = (0..self.components.len())
            .filter(|index| indegree[*index] == 0)
            .collect();
        while !ready.is_empty() {
            ready.sort_by_key(|index| self.components[*index].slot);
            let index = ready.remove(0);
            order.push(index);
            for (source, target) in &edges {
                if *source == index {
                    indegree[*target] -= 1;
                    if indegree[*target] == 0 {
                        ready.push(*target);
                    }
                }
            }
        }
        if order.len() < self.components.len() {
            let mut rest: Vec<usize> = (0..self.components.len())
                .filter(|index| !order.contains(index))
                .collect();
            rest.sort_by_key(|index| self.components[*index].slot);
            order.extend(rest);
        }
        order
    }

    /// The faces carrying both an input and an output port. Both ports are inert
    /// there (`logic/io.md`: "neither port will work").
    #[must_use]
    pub fn io_conflicts(&self) -> Vec<Face> {
        Face::ALL
            .into_iter()
            .filter(|face| {
                let mut input = false;
                let mut output = false;
                for component in &self.components {
                    if let ComponentKind::Io(config) = &component.kind
                        && config.face == *face
                    {
                        if config.input {
                            input = true;
                        } else {
                            output = true;
                        }
                    }
                }
                input && output
            })
            .collect()
    }

    /// Evaluate one tick: every component reads its wired inputs in dependency
    /// order and produces its output; then each face's emitted power and
    /// liveness is derived. `inputs` is the signal arriving at each face from the
    /// block beside it.
    pub fn evaluate(&mut self, inputs: [u8; FACE_COUNT]) -> Live {
        self.evaluate_with(inputs, &WorldReads::default())
    }

    /// Evaluate one tick with the world's reads: a reader sees the container
    /// beside it (`world`), every other component sees only its wired inputs.
    pub fn evaluate_with(&mut self, inputs: [u8; FACE_COUNT], world: &WorldReads) -> Live {
        for index in self.order() {
            let component = self.components[index].clone();
            let wired = self.port_inputs(&component);
            let next = match component.kind {
                ComponentKind::Io(config) => {
                    if self.io_conflicts().contains(&config.face) {
                        // An invalid pair does not process (`processTick` checks
                        // `isConfigValid`); it keeps its last output.
                        component.output
                    } else if config.input {
                        io_input(&config, inputs[config.face.index()])
                    } else {
                        wired.first().copied().unwrap_or(0)
                    }
                }
                ComponentKind::Gate(gate) => evaluate_gate(&gate, &wired),
                ComponentKind::Latch => latch_output(
                    wired.first().copied().unwrap_or(0),
                    wired.get(1).copied().unwrap_or(0),
                    component.output,
                ),
                ComponentKind::TFlipFlop => {
                    let (output, last_input) = t_flip_flop(
                        wired.first().copied().unwrap_or(0),
                        component.last_input,
                        component.output,
                    );
                    self.components[index].last_input = last_input;
                    output
                }
                ComponentKind::PulseThrottler(config) => {
                    let (output, last_input, processed_ticks, stored_signal) = pulse_throttler(
                        wired.first().copied().unwrap_or(0),
                        component.last_input,
                        component.processed_ticks,
                        component.stored_signal,
                        config,
                    );
                    let throttler = &mut self.components[index];
                    throttler.last_input = last_input;
                    throttler.processed_ticks = processed_ticks;
                    throttler.stored_signal = stored_signal;
                    output
                }
                ComponentKind::Sequencer(config) => {
                    let (output, processed_ticks, last_signal) = sequencer(
                        wired.first().copied().unwrap_or(0),
                        wired.get(1).copied().unwrap_or(0),
                        component.processed_ticks,
                        component.stored_signal,
                        config,
                    );
                    let sequencer = &mut self.components[index];
                    sequencer.processed_ticks = processed_ticks;
                    sequencer.stored_signal = last_signal;
                    output
                }
                ComponentKind::Battery(battery) => battery_output(battery),
                ComponentKind::Reader(reader) => reader_output(
                    reader,
                    world.containers[reader.direction.index()].as_ref(),
                    inputs[reader.direction.index()],
                ),
                ComponentKind::Tag(config) => {
                    tag_output(&config, wired.first().copied().unwrap_or(0), &world.tags)
                }
                ComponentKind::Calculator(config) => calculator_output(config, &wired),
                ComponentKind::Comparator(config) => comparator_output(config, &wired),
                ComponentKind::Selector(config) => {
                    let (output, selected) =
                        selector_tick(config, &wired, component.selected, component.output);
                    self.components[index].selected = selected;
                    output
                }
                ComponentKind::Randomizer(config) => {
                    let mut rolls = component.rolls;
                    let (output, selected) =
                        randomizer_tick(config, wired.first().copied().unwrap_or(0), &mut rolls);
                    let randomizer = &mut self.components[index];
                    randomizer.rolls = rolls;
                    randomizer.selected = selected;
                    output
                }
            };
            self.components[index].output = next;
        }
        let mut live = Live {
            inputs,
            ..Live::dark()
        };
        for face in Face::ALL {
            let Some((component, config)) = self.face_owner(face) else {
                continue;
            };
            if config.input {
                live.active[face.index()] = inputs[face.index()] > 0;
            } else {
                let power = io_emitted(&config, component.output);
                live.power[face.index()] = power;
                live.active[face.index()] = power > 0;
            }
        }
        live
    }

    /// The signal each face emits, from the last evaluation.
    #[must_use]
    pub fn power(&self) -> [u8; FACE_COUNT] {
        let mut power = [0u8; FACE_COUNT];
        for face in Face::ALL {
            if let Some((component, config)) = self.face_owner(face)
                && !config.input
            {
                power[face.index()] = io_emitted(&config, component.output);
            }
        }
        power
    }

    /// The faces carrying a usable port, by [`Face::index`]
    /// (`RedstoneAwareness.getSides`: an input side or an output side; a face
    /// with an input and an output is inert and not a side).
    #[must_use]
    pub fn port_faces(&self) -> [bool; FACE_COUNT] {
        let mut faces = [false; FACE_COUNT];
        for face in Face::ALL {
            faces[face.index()] = self.face_owner(face).is_some();
        }
        faces
    }

    /// The debugger's board readout: one line per component, in board order,
    /// naming it and showing the live signal at each of its input ports and what
    /// it emits on its output.
    ///
    /// `LogicDebugger` has no ports and no behaviour of its own (its config is a
    /// unit codec and its output is always 0); upstream it is a board-view tool,
    /// so this readout is its function where the board GUI is absent.
    #[must_use]
    pub fn debug_lines(&self, live: &Live) -> Vec<String> {
        let mut components: Vec<&Component> = self.components.iter().collect();
        components.sort_by_key(|component| component.slot);
        components
            .into_iter()
            .map(|component| {
                let (name, face_input) = match &component.kind {
                    ComponentKind::Io(config) => {
                        let mode = if config.input { "input" } else { "output" };
                        let face = config.face.name();
                        let face_input = config.input.then_some(live.inputs[config.face.index()]);
                        (format!("I/O {mode} on {face}"), face_input)
                    }
                    ComponentKind::Gate(gate) => (format!("{} gate", gate.kind.label()), None),
                    ComponentKind::Latch => ("RS NOR latch".to_owned(), None),
                    ComponentKind::TFlipFlop => ("T flip-flop".to_owned(), None),
                    ComponentKind::PulseThrottler(_) => ("pulse throttler".to_owned(), None),
                    ComponentKind::Sequencer(_) => ("sequencer".to_owned(), None),
                    ComponentKind::Battery(_) => ("battery".to_owned(), None),
                    ComponentKind::Reader(config) => {
                        let direction = config.direction.name();
                        (format!("reader reading {direction}"), None)
                    }
                    ComponentKind::Tag(config) => (
                        format!("tag {} (label {})", config.mode.name(), config.label),
                        None,
                    ),
                    ComponentKind::Calculator(_) => ("calculator".to_owned(), None),
                    ComponentKind::Comparator(_) => ("comparator".to_owned(), None),
                    ComponentKind::Selector(_) => ("selector".to_owned(), None),
                    ComponentKind::Randomizer(_) => ("randomizer".to_owned(), None),
                };
                let mut details = Vec::new();
                if let Some(value) = face_input {
                    details.push(format!("face in {value}"));
                }
                // An input port has no input ports of its own (its live input is
                // the face signal above), so the wired list is what feeds it.
                let wired = self.port_inputs(component);
                if !wired.is_empty() {
                    let values: Vec<String> = wired.iter().map(u8::to_string).collect();
                    details.push(format!("in {}", values.join(", ")));
                }
                details.push(format!("out {}", component.output));
                format!("slot {}: {name}: {}", component.slot, details.join(", "))
            })
            .collect()
    }

    /// The tags this circuit's ON emitters send, by label: the last ON emitter
    /// for a label wins, as upstream's awareness keeps one entry per label
    /// (`LogicTagAwareness.emit`), read in the circuit's evaluation order.
    #[must_use]
    pub fn tag_emissions(&self) -> BTreeMap<String, u8> {
        let mut emitted = BTreeMap::new();
        for index in self.order() {
            let component = &self.components[index];
            if let ComponentKind::Tag(config) = &component.kind
                && config.mode == TagMode::Emitter
                && component.output > 0
            {
                emitted.insert(config.label.clone(), component.output);
            }
        }
        emitted
    }

    /// The component index and configuration of the first port (by slot) on
    /// `face`, if the face is not conflicted. Upstream's `load` registers one
    /// port per face and skips the rest.
    fn face_owner(&self, face: Face) -> Option<(Component, IoConfig)> {
        if self.io_conflicts().contains(&face) {
            return None;
        }
        self.components
            .iter()
            .filter(|component| {
                matches!(&component.kind, ComponentKind::Io(config) if config.face == face)
            })
            .min_by_key(|component| component.slot)
            .and_then(|component| match &component.kind {
                ComponentKind::Io(config) => Some((component.clone(), *config)),
                ComponentKind::Gate(_)
                | ComponentKind::Latch
                | ComponentKind::TFlipFlop
                | ComponentKind::PulseThrottler(_)
                | ComponentKind::Sequencer(_)
                | ComponentKind::Battery(_)
                | ComponentKind::Reader(_)
                | ComponentKind::Tag(_)
                | ComponentKind::Calculator(_)
                | ComponentKind::Comparator(_)
                | ComponentKind::Selector(_)
                | ComponentKind::Randomizer(_) => None,
            })
    }

    /// The signal each of the component's input ports receives: the first wire
    /// into the port whose source is above zero, else zero (`Microchip.tickLogic`).
    fn port_inputs(&self, component: &Component) -> Vec<u8> {
        let mut wires: Vec<&Wire> = self.wires.iter().collect();
        wires.sort();
        (0..component.kind.input_ports())
            .map(|index| {
                let port = Port {
                    slot: component.slot,
                    index,
                };
                wires
                    .iter()
                    .filter(|wire| wire.input == port)
                    .find_map(|wire| {
                        let signal = self.output_of(wire.output);
                        (signal > 0).then_some(signal)
                    })
                    .unwrap_or(0)
            })
            .collect()
    }

    /// The stored output of the component at `port`, zero when there is none.
    fn output_of(&self, port: Port) -> u8 {
        self.components
            .iter()
            .find(|component| component.slot == port.slot)
            .map_or(0, |component| match &component.kind {
                // The selector emits a different value on each output port.
                ComponentKind::Selector(selector) => {
                    selector_output(*selector, component.selected, component.output, port.index)
                }
                // The randomizer emits only on the port it drew.
                ComponentKind::Randomizer(_) => {
                    randomizer_output(component.selected, component.output, port.index)
                }
                _ => component.output,
            })
    }

    fn index_of(&self, slot: i32) -> Option<usize> {
        self.components
            .iter()
            .position(|component| component.slot == slot)
    }
}

/// A gate's output for its inputs, by the gate's own rule in the jar's guide and
/// source. `inputs` must be exactly the gate's configured port count; a board
/// that disagrees is inert (upstream always calls `processInputs` with the
/// configured count).
///
/// * AND (`ANDGate.processInputs`): zero if any input is zero, else the greatest.
/// * OR (`ORGate.processInputs`): the greatest input.
/// * XOR (`XORGate.processInputs`): the greatest input when an odd number are on.
/// * NOT (`NOTGate.processInputs`): `1` when its input is 0, else `0`.
/// * NAND (`NANDGate.processInputs`): `1` when any input is 0, else `0`.
/// * NOR (`NORGate.processInputs`): `0` when any input is on, else `1`.
#[must_use]
pub fn evaluate_gate(gate: &Gate, inputs: &[u8]) -> u8 {
    if inputs.len() != usize::from(gate.inputs) {
        return 0;
    }
    match gate.kind {
        GateKind::And => {
            let mut greatest = 0;
            for input in inputs {
                if *input == 0 {
                    return 0;
                }
                if *input > greatest {
                    greatest = *input;
                }
            }
            greatest
        }
        GateKind::Or => inputs.iter().copied().max().unwrap_or(0),
        GateKind::Xor => {
            let on = inputs.iter().filter(|input| **input > 0).count();
            if on % 2 == 0 {
                0
            } else {
                inputs.iter().copied().max().unwrap_or(0)
            }
        }
        GateKind::Nand => u8::from(inputs.contains(&0)),
        GateKind::Nor => u8::from(!inputs.iter().any(|input| *input > 0)),
        GateKind::Not => u8::from(inputs.first() == Some(&0)),
    }
}

/// The RS NOR latch's output for its two inputs and the state it held: a reset
/// (`reset > 0`) clears it, a set (`set > 0`) stores the set input's own strength
/// (the guide: "an output signal value equal to the input signal value that set
/// it to ON"), and with both off the latch keeps what it held. Both inputs on is
/// a reset (`RSNORLatch.processTickInternal`, guide `logic/rs_nor_latch.md`).
#[must_use]
pub fn latch_output(set: u8, reset: u8, held: u8) -> u8 {
    if reset > 0 {
        0
    } else if set > 0 {
        set
    } else {
        held
    }
}

/// The T flip-flop's next output and edge memory for its one input and the
/// state it held: a rising edge (`input > 0` after an off input) toggles. An ON
/// output turns off; an OFF output stores the input's own strength (the guide:
/// "an output signal value equal to the input signal value that set it to ON").
/// Every other tick holds the output. The memory is the input's level after
/// this tick, so a held input never retriggers
/// (`TFlipFlop.processTickInternal`, guide `logic/t_flip_flop.md`).
#[must_use]
pub fn t_flip_flop(input: u8, last_input: bool, held: u8) -> (u8, bool) {
    let rising = !last_input && input > 0;
    let output = if rising {
        if held > 0 { 0 } else { input }
    } else {
        held
    };
    (output, input > 0)
}

/// The pulse throttler's next output and its saved state for its one input and
/// the state it held: a rising edge starts a pulse of exactly `duration` ticks;
/// after it, the output is off even while the input stays on, and a new rising
/// edge starts a new pulse. With `duration = 0` the input passes through. The
/// pulse carries the input's stored strength unless a fixed one is configured
/// (`PulseThrottler.processTickInternal`, guide `logic/pulse_throttler.md`).
///
/// Returns the output, the input's level after this tick, the tick counter and
/// the stored strength.
#[must_use]
pub fn pulse_throttler(
    input: u8,
    last_input: bool,
    processed_ticks: u32,
    stored_signal: u8,
    config: PulseThrottler,
) -> (u8, bool, u32, u8) {
    let mut processed = processed_ticks;
    let mut stored = stored_signal;
    let mut on = false;
    if config.duration > 0 {
        if processed >= config.duration {
            processed = 0;
            on = false;
        } else if processed > 0 {
            processed += 1;
            on = true;
        } else if !last_input && input > 0 {
            stored = input;
            processed += 1;
            on = true;
        }
    } else {
        on = input > 0;
        stored = input;
    }
    let output = if on {
        if config.signal_strength == 0 {
            stored
        } else {
            config.signal_strength
        }
    } else {
        0
    };
    if output == 0 {
        stored = 0;
    }
    (output, input > 0, processed, stored)
}

/// The sequencer's next output and its saved state for its input, its reset
/// input and the state it held: the counter counts to `delay`, and the output is
/// ON exactly while the counter has reached it, carrying the strength of the
/// last ON input (`LogicSequencer.processTickInternal`, guide
/// `logic/sequencer.md`).
///
/// * At or past the delay: the output is ON and the counter goes to 0 when
///   `auto_reset` is set, else stays at the delay.
/// * A reset input clears the counter; otherwise an ON input stores its
///   strength and counts up.
/// * With the input gone, weak mode keeps counting up, strong counts down and
///   counter holds.
///
/// Returns the output, the counter and the last ON input strength.
#[must_use]
pub fn sequencer(
    input: u8,
    reset: u8,
    processed_ticks: u32,
    last_input: u8,
    config: Sequencer,
) -> (u8, u32, u8) {
    let mut processed = processed_ticks;
    let mut last = last_input;
    let mut output_state = false;
    if processed >= config.delay {
        processed = if config.auto_reset { 0 } else { config.delay };
        output_state = true;
    }
    if config.reset_port && reset > 0 {
        processed = 0;
    } else if input > 0 {
        last = input;
        processed += 1;
    } else if processed > 0 {
        match config.mode {
            SequencerMode::Weak => processed += 1,
            SequencerMode::Strong => processed -= 1,
            SequencerMode::Counter => {}
        }
    }
    let output = if output_state { last } else { 0 };
    (output, processed, last)
}

/// The battery's output: its configured strength every tick, with no input
/// (`LogicBattery.outputInternal`; guide `logic/battery.md`: "The output signal
/// strength will always be equal to the configured signal strength value").
#[must_use]
pub fn battery_output(battery: Battery) -> u8 {
    battery.signal_strength
}

/// The reader's output for its config, the container beside it and the weak
/// signal on the face it reads (`LogicReader.processTickInternal`): comparator
/// mode yields the read analog signal when it meets the comparison, else 0;
/// item mode yields 1 when the container's fullness meets the fill threshold,
/// else 0.
#[must_use]
pub fn reader_output(reader: Reader, container: Option<&ContainerRead>, signal: u8) -> u8 {
    match reader.mode {
        ReaderMode::Comparator => {
            // Upstream reads the neighbour's `getAnalogOutputSignal`; a
            // container's is computed from its slots here, and the pin exposes
            // no analog-output read for other blocks, so their weak signal is
            // the fallback (recorded deviation).
            let read = match container {
                Some(container) => container.comparator_signal(),
                None => signal,
            };
            if reader.comparison.test(read, reader.signal_threshold) {
                read
            } else {
                0
            }
        }
        ReaderMode::Item => {
            let matched = match reader.fill_threshold {
                FillThreshold::Percentage(hundredths) => {
                    let share = f64::from(hundredths) / 100.0 / 100.0;
                    let fill = container.map_or(0.0, ContainerRead::fill_fraction);
                    reader.comparison.test(fill, share)
                }
                FillThreshold::Number(count) => {
                    let total = container.map_or(0, ContainerRead::total_items);
                    reader.comparison.test(total, count)
                }
            };
            u8::from(matched)
        }
    }
}

/// A tag's output for its config, its wired input and the bus it sees
/// (`LogicTag.processTickInternal`): a sensor yields what it senses on its label
/// (it has no input port), an emitter yields its input, which the glue sends on
/// its label while it is above zero.
#[must_use]
pub fn tag_output(config: &TagConfig, input: u8, tags: &TagReads) -> u8 {
    match config.mode {
        TagMode::Sensor => tags.sense(&config.label, config.threshold),
        TagMode::Emitter => input,
    }
}

/// The calculator's output for its wired inputs
/// (`LogicCalculator.processTickInternal`): the first input, every following
/// one added or subtracted by the mode, clamped to `0..=15` (the guide: "The
/// signal will not exceed the range of 0 to 15", and a result below zero is
/// off). `inputs` must be exactly the calculator's configured port count; a
/// board that disagrees is inert, like a gate's.
#[must_use]
pub fn calculator_output(calculator: Calculator, inputs: &[u8]) -> u8 {
    if inputs.len() != usize::from(calculator.inputs) {
        return 0;
    }
    let Some((first, rest)) = inputs.split_first() else {
        return 0;
    };
    let mut total = i32::from(*first);
    for input in rest {
        match calculator.mode {
            CalculatorMode::Addition => total += i32::from(*input),
            CalculatorMode::Subtraction => total -= i32::from(*input),
        }
    }
    u8::try_from(total.clamp(0, 15)).unwrap_or(15)
}

/// The comparator's output for its wired inputs
/// (`LogicComparator.processTickInternal`): each B input is compared with A
/// (the first port when A is passed in, otherwise the configured constant),
/// every B or one of them matching by the mode, and an ON output emits A (or
/// the override) - never the matching B's value: the guide says the output is
/// "the value being compared against". `inputs` must be exactly the
/// comparator's configured port count; a board that disagrees is inert, like a
/// gate's.
#[must_use]
pub fn comparator_output(comparator: Comparator, inputs: &[u8]) -> u8 {
    if inputs.len() != usize::from(comparator.input_ports()) {
        return 0;
    }
    let passing = comparator.signal_strength == 0;
    let against = if passing {
        inputs.first().copied().unwrap_or(0)
    } else {
        comparator.signal_strength
    };
    let b_inputs = &inputs[if passing { 1 } else { 0 }..];
    let matches = match comparator.mode {
        AccumulationMode::All => b_inputs
            .iter()
            .all(|input| comparator.comparison.test(*input, against)),
        AccumulationMode::Any => b_inputs
            .iter()
            .any(|input| comparator.comparison.test(*input, against)),
    };
    if !matches {
        return 0;
    }
    if comparator.output_override > 0 {
        comparator.output_override
    } else {
        against
    }
}

/// One selector output port's signal (`LogicSelector.outputInternal`): only the
/// selected port is ON, emitting the stored signal when the selector passes it
/// or the port's 1-based index when it does not.
#[must_use]
pub fn selector_output(selector: Selector, selected: u8, output: u8, index: u8) -> u8 {
    if index != selected {
        return 0;
    }
    if selector.pass_signal {
        output
    } else {
        index.saturating_add(1)
    }
}

/// The selector's next state from its inputs (`LogicSelector.processTickInternal`):
/// counter mode steps the selection with its down/up inputs (wrapping) and
/// stores their greatest strength; setter mode takes the last ON input's port
/// and strength. Returns `(output, selected)`.
#[must_use]
pub fn selector_tick(selector: Selector, inputs: &[u8], selected: u8, output: u8) -> (u8, u8) {
    let mut selected = i32::from(selected);
    let mut output = output;
    let ports = i32::from(selector.outputs);
    match selector.mode {
        SelectorMode::Counter => {
            let decrement = inputs.first().copied().unwrap_or(0);
            let increment = inputs.get(1).copied().unwrap_or(0);
            if decrement > 0 {
                selected -= 1;
                if selected < 0 {
                    selected = ports - 1;
                }
            }
            if increment > 0 {
                selected += 1;
                if selected >= ports {
                    selected = 0;
                }
            }
            if decrement > 0 || increment > 0 {
                output = decrement.max(increment);
            }
        }
        SelectorMode::Setter => {
            // The jar's loop runs from the end, so the LAST ON input wins.
            for (index, signal) in inputs.iter().enumerate().rev() {
                if *signal > 0 {
                    selected = i32::try_from(index).unwrap_or(i32::MAX);
                    output = *signal;
                    break;
                }
            }
        }
    }
    (output, u8::try_from(selected).unwrap_or(0))
}

/// One randomizer output port's signal (`LogicRandomizer.outputInternal`):
/// only the port it drew emits, carrying the input's own strength.
#[must_use]
pub fn randomizer_output(selected: u8, output: u8, index: u8) -> u8 {
    if index == selected { output } else { 0 }
}

/// The randomizer's next state from its input
/// (`LogicRandomizer.processTickInternal`): an ON input passes the chance roll
/// and is routed to one of the output ports; otherwise nothing is selected.
/// Returns `(output, selected)`; `selected` is `u8::MAX` when no port is drawn.
pub fn randomizer_tick(config: Randomizer, input: u8, rolls: &mut Rolls) -> (u8, u8) {
    if input == 0 {
        return (0, u8::MAX);
    }
    // The jar draws the roll only when the input is ON (`&&` short-circuits).
    if rolls.next_float() < config.chance_fraction() {
        let outputs = u64::from(config.outputs.max(1));
        // The high bits, by multiply-shift: a xorshift's low bits have short
        // periods, which a `% outputs` on them inherits.
        let port = u8::try_from((u64::from(rolls.next_u32()) * outputs) >> 32).unwrap_or(0);
        (input, port)
    } else {
        (0, u8::MAX)
    }
}

/// An input port's output: the incoming signal when it meets the port's
/// comparison, otherwise zero (`LogicIO.processTickInternal`).
#[must_use]
pub fn io_input(config: &IoConfig, signal: u8) -> u8 {
    if config.comparison.test(signal, config.signal_strength) {
        signal
    } else {
        0
    }
}

/// The power an output port puts on its face: nothing when it is off, the
/// configured strength when one is set, otherwise the signal it passes through
/// (`LogicIO.processTickInternal`).
#[must_use]
pub fn io_emitted(config: &IoConfig, output: u8) -> u8 {
    if config.input || output == 0 {
        return 0;
    }
    if config.signal_strength == 0 {
        output
    } else {
        config.signal_strength
    }
}

/// A saved board carried on an item: the program a logic array or a floppy
/// disk hands from one microchip to another.
///
/// Upstream the logic array is a 28-slot container of logic components and
/// redstone bits, opened in a GUI, and the **floppy disk** is the item that
/// stores a microchip's program and installs it on another microchip
/// (`FloppyDiskItem` + `FloppyDiskInstaller`). This port has no board GUI, so
/// both items carry one whole saved board instead (the documented subset):
/// `save` copies a chip's circuit in, `install` hands it back for another chip.
/// A floppy disk's install also charges the board's [`Circuit::component_cost`]
/// ([`install_plan`]); a logic array's does not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedBoard {
    board: Option<Circuit>,
}

impl SavedBoard {
    /// A board nothing was ever saved to: installing it changes nothing.
    #[must_use]
    pub fn new() -> Self {
        Self { board: None }
    }

    /// Store a copy of `circuit`: what the chip holds now, not a link to it.
    pub fn save(&mut self, circuit: &Circuit) {
        self.board = Some(circuit.clone());
    }

    /// The saved board, for a readout; `None` when nothing was ever saved.
    #[must_use]
    pub fn saved(&self) -> Option<&Circuit> {
        self.board.as_ref()
    }

    /// Whether nothing was ever saved.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.board.is_none()
    }

    /// The board to install on a microchip: a copy of the saved one. `None`
    /// only when the board was never written; a saved empty board installs as
    /// an empty board (upstream's floppy disk loads an empty program too).
    #[must_use]
    pub fn install(&self) -> Option<Circuit> {
        self.board.clone()
    }
}

/// One item a board's install needs: its id and how many.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemCost {
    /// The item id, as the game knows it.
    pub item: String,
    /// How many of it.
    pub count: u32,
}

impl ItemCost {
    /// One line: `count` of `item`.
    #[must_use]
    pub fn new(item: &str, count: u32) -> Self {
        Self {
            item: item.to_owned(),
            count,
        }
    }

    /// The item's id without its namespace, for a chat readout.
    #[must_use]
    pub fn short_name(&self) -> &str {
        self.item
            .strip_prefix("little_big_redstone:")
            .unwrap_or(&self.item)
    }
}

/// Add `count` of `item` to a cost list, merging with an entry that is already
/// there.
fn add_cost(lines: &mut Vec<ItemCost>, item: &str, count: u32) {
    if count == 0 {
        return;
    }
    match lines.iter_mut().find(|line| line.item == item) {
        Some(line) => line.count += count,
        None => lines.push(ItemCost::new(item, count)),
    }
}

/// How many of `item` a list holds (duplicate lines summed).
fn available(lines: &[ItemCost], item: &str) -> u32 {
    lines
        .iter()
        .filter(|line| line.item == item)
        .map(|line| line.count)
        .sum()
}

/// What installing a saved board would take and what it lacks, item by item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstallPlan {
    /// Taken from the target chip's own board (the install replaces it).
    pub from_target: Vec<ItemCost>,
    /// Taken from the player's inventory.
    pub from_player: Vec<ItemCost>,
    /// The target board's items the install does not take, returned to the
    /// player (`FloppyDiskItem.dropAll`).
    pub returned: Vec<ItemCost>,
    /// What neither source holds: a non-empty list refuses the install.
    pub missing: Vec<ItemCost>,
}

impl InstallPlan {
    /// Whether the install can go ahead.
    #[must_use]
    pub fn is_satisfied(&self) -> bool {
        self.missing.is_empty()
    }
}

/// Plan an install of a board costing `cost` onto a chip whose board costs
/// `target` while the player holds `player`, the rule `FloppyDiskInstaller.consumeItems`
/// applies: the chip's own contents are taken first, then the player's
/// inventory, and what the chip held but the install did not take is returned.
#[must_use]
pub fn install_plan(cost: &[ItemCost], target: &[ItemCost], player: &[ItemCost]) -> InstallPlan {
    let mut plan = InstallPlan::default();
    for line in cost {
        let mut needed = line.count;
        let from_target = available(target, &line.item).min(needed);
        if from_target > 0 {
            plan.from_target
                .push(ItemCost::new(&line.item, from_target));
            needed -= from_target;
        }
        let from_player = available(player, &line.item).min(needed);
        if from_player > 0 {
            plan.from_player
                .push(ItemCost::new(&line.item, from_player));
            needed -= from_player;
        }
        if needed > 0 {
            plan.missing.push(ItemCost::new(&line.item, needed));
        }
    }
    let mut taken: Vec<ItemCost> = plan.from_target.clone();
    for line in target {
        let mut left = line.count;
        if let Some(share) = taken.iter_mut().find(|share| share.item == line.item) {
            let used = share.count.min(left);
            share.count -= used;
            left -= used;
        }
        if left > 0 {
            add_cost(&mut plan.returned, &line.item, left);
        }
    }
    plan.returned.sort();
    plan
}

/// A command the port's configuration surface accepts. Upstream edits a circuit
/// through the microchip's GUI; this port offers the same operations on the
/// command line (a documented deviation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Print the usage.
    Help,
    /// Build a gate scene on the microchip at `pos`.
    Configure {
        pos: [i32; 3],
        gate: GateKind,
        inputs: Vec<Face>,
        output: Face,
    },
    /// Build the RS NOR latch scene on the microchip at `pos`.
    ConfigureLatch {
        pos: [i32; 3],
        set: Face,
        reset: Face,
        output: Face,
    },
    /// Build the T flip-flop scene on the microchip at `pos`.
    ConfigureTFlipFlop {
        pos: [i32; 3],
        input: Face,
        output: Face,
    },
    /// Build the pulse throttler scene on the microchip at `pos`.
    ConfigurePulseThrottler {
        pos: [i32; 3],
        input: Face,
        output: Face,
        throttler: PulseThrottler,
    },
    /// Build the sequencer scene on the microchip at `pos`.
    ConfigureSequencer {
        pos: [i32; 3],
        input: Face,
        output: Face,
        reset: Option<Face>,
        sequencer: Sequencer,
    },
    /// Build the battery scene on the microchip at `pos`.
    ConfigureBattery {
        pos: [i32; 3],
        output: Face,
        battery: Battery,
    },
    /// Build the reader scene on the microchip at `pos`.
    ConfigureReader {
        pos: [i32; 3],
        direction: Face,
        output: Face,
        reader: Reader,
    },
    /// Build the tag scene on the microchip at `pos`.
    ConfigureTag {
        pos: [i32; 3],
        label: String,
        emitters: Vec<Face>,
        sensor: Face,
        threshold: u8,
    },
    /// Build the calculator scene on the microchip at `pos`.
    ConfigureCalculator {
        pos: [i32; 3],
        inputs: Vec<Face>,
        output: Face,
        calculator: Calculator,
    },
    /// Build the comparator scene on the microchip at `pos`.
    ConfigureComparator {
        pos: [i32; 3],
        inputs: Vec<Face>,
        output: Face,
        comparator: Comparator,
    },
    /// Build the selector scene on the microchip at `pos`.
    ConfigureSelector {
        pos: [i32; 3],
        inputs: Vec<Face>,
        outputs: Vec<Face>,
        selector: Selector,
    },
    /// Build the randomizer scene on the microchip at `pos`.
    ConfigureRandomizer {
        pos: [i32; 3],
        input: Face,
        outputs: Vec<Face>,
        randomizer: Randomizer,
    },
    /// Retarget the output port on `face`.
    SetOutput {
        pos: [i32; 3],
        face: Face,
        strength: u8,
        power_type: PowerType,
    },
    /// Report the microchip at `pos` and its last live state.
    Status { pos: [i32; 3] },
    /// Read out every component's live inputs and output on the microchip at `pos`
    /// (the debugger's board view, which has no ports of its own).
    Debug { pos: [i32; 3] },
    /// Empty the microchip at `pos`.
    Clear { pos: [i32; 3] },
    /// Pin a sticky note at a board position on the microchip at `pos`.
    AddNote {
        pos: [i32; 3],
        x: i32,
        y: i32,
        color: NoteColor,
        text: String,
    },
    /// Take the sticky note in `slot` off the microchip at `pos`.
    RemoveNote { pos: [i32; 3], slot: i32 },
    /// A command that is not this mod's.
    Unknown,
}

/// Why a command line was refused. Every variant carries what the player typed,
/// so the reply names the offending token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// Too few or too many arguments.
    WrongArity,
    /// A coordinate that is not an integer.
    BadCoordinate(String),
    /// A face name outside `down|up|north|south|west|east`.
    UnknownFace(String),
    /// The same face named twice.
    DuplicateFace(Face),
    /// An action the slice does not implement.
    UnknownAction(String),
    /// An input count the gate cannot take.
    WrongInputCount { gate: GateKind, got: u8 },
    /// A signal strength outside `0..=15`.
    BadStrength(String),
    /// A pulse duration that is not a tick count.
    BadDuration(String),
    /// A sequencer mode outside `weak|strong|counter`.
    UnknownMode(String),
    /// An auto-reset switch outside `on|off`.
    UnknownSwitch(String),
    /// A power type outside `weak|strong`.
    UnknownPowerType(String),
    /// A reader mode outside the ones this slice ships.
    UnknownReaderMode(String),
    /// A reader threshold that is neither a percentage, a count nor 1..15.
    BadThreshold(String),
    /// A comparison outside `<=|==|>=`.
    UnknownComparison(String),
    /// A tag label the jar's `[a-zA-Z0-9_/]*` pattern (or its 24-character limit) refuses.
    BadLabel(String),
    /// A tag sensor threshold outside `1..=100`.
    BadTagThreshold(String),
    /// A calculator input count outside `2..=10`.
    WrongCalculatorInputs(u8),
    /// A comparator B input count outside `1..=10`.
    WrongComparatorInputs(u8),
    /// A selector input count that does not match its mode and output count.
    WrongSelectorInputs { mode: SelectorMode, got: u8 },
    /// A selector output count outside `2..=10`, naming the token.
    WrongSelectorOutputs(String),
    /// A selector mode outside `counter|setter`.
    UnknownSelectorMode(String),
    /// A selector pass mode outside `pass|index`.
    UnknownPassMode(String),
    /// A randomizer output count outside `1..=10`, naming the token.
    WrongRandomizerOutputs(String),
    /// A randomizer chance outside `0..=100` percent.
    BadChance(String),
    /// An accumulation mode outside `all|any`.
    UnknownAccumulationMode(String),
    /// No output port on the face the command retargets.
    NoPort(Face),
    /// A sticky note colour outside the sixteen.
    UnknownNoteColor(String),
    /// A sticky note position outside the board.
    NoteOutsideBoard { x: i32, y: i32 },
    /// No sticky note in that slot.
    NoNote(i32),
    /// The board already holds as many notes as its menu shows.
    NoteBoardFull,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::WrongArity => write!(formatter, "wrong number of arguments"),
            CommandError::BadCoordinate(token) => write!(formatter, "{token} is not a coordinate"),
            CommandError::UnknownFace(token) => write!(
                formatter,
                "{token} is not a face (down, up, north, south, west, east)"
            ),
            CommandError::DuplicateFace(face) => {
                write!(formatter, "{} is named twice", face.name())
            }
            CommandError::UnknownAction(token) => write!(formatter, "{token} is not an action"),
            CommandError::UnknownNoteColor(token) => {
                write!(formatter, "{token} is not a note colour")
            }
            CommandError::NoteOutsideBoard { x, y } => {
                write!(
                    formatter,
                    "a note cannot sit at {x},{y}: the board starts at 0,0"
                )
            }
            CommandError::NoNote(slot) => {
                write!(formatter, "there is no note in slot {slot}")
            }
            CommandError::NoteBoardFull => write!(
                formatter,
                "the note board is full ({} notes)",
                NOTE_BOARD_SLOTS
            ),
            CommandError::WrongInputCount { gate, got } => {
                let (min, max) = gate.input_range();
                if min == max {
                    write!(
                        formatter,
                        "{} {} gate takes exactly {min} input, not {got}",
                        gate.article(),
                        gate.name()
                    )
                } else {
                    write!(
                        formatter,
                        "{} {} gate takes {min} to {max} inputs, not {got}",
                        gate.article(),
                        gate.name()
                    )
                }
            }
            CommandError::BadStrength(strength) => {
                write!(formatter, "{strength} is not a signal strength (0 to 15)")
            }
            CommandError::BadDuration(ticks) => {
                write!(formatter, "{ticks} is not a tick count")
            }
            CommandError::UnknownMode(token) => {
                write!(
                    formatter,
                    "{token} is not a sequencer mode (weak, strong, counter)"
                )
            }
            CommandError::UnknownSwitch(token) => {
                write!(formatter, "{token} is not on or off")
            }
            CommandError::UnknownPowerType(token) => {
                write!(formatter, "{token} is not a power type (weak, strong)")
            }
            CommandError::UnknownReaderMode(token) => {
                write!(formatter, "{token} is not a reader mode (item, comparator)")
            }
            CommandError::BadThreshold(token) => {
                write!(
                    formatter,
                    "{token} is not a threshold (a percentage like 50%, a count, or 1 to 15)"
                )
            }
            CommandError::UnknownComparison(token) => {
                write!(formatter, "{token} is not a comparison (<=, ==, >=)")
            }
            CommandError::BadLabel(token) => write!(
                formatter,
                "{token} is not a tag label (letters, digits, _ and /, at most 24)"
            ),
            CommandError::BadTagThreshold(token) => {
                write!(formatter, "{token} is not a tag threshold (1 to 100)")
            }
            CommandError::WrongCalculatorInputs(got) => {
                write!(
                    formatter,
                    "a calculator takes {} to {} inputs, not {got}",
                    Calculator::MIN_INPUTS,
                    Calculator::MAX_INPUTS
                )
            }
            CommandError::WrongComparatorInputs(got) => {
                write!(
                    formatter,
                    "a comparator takes {} to {} inputs, not {got}",
                    Comparator::MIN_INPUTS,
                    Comparator::MAX_INPUTS
                )
            }
            CommandError::UnknownAccumulationMode(token) => {
                write!(formatter, "{token} is not an accumulation mode (all, any)")
            }
            CommandError::WrongSelectorInputs { mode, got } => match mode {
                SelectorMode::Counter => {
                    write!(
                        formatter,
                        "a counter selector takes exactly 2 inputs, not {got}"
                    )
                }
                SelectorMode::Setter => {
                    write!(
                        formatter,
                        "a setter selector takes one input per output, not {got}"
                    )
                }
            },
            CommandError::WrongSelectorOutputs(token) => {
                write!(
                    formatter,
                    "a selector takes {} to {} outputs, not {token}",
                    Selector::MIN_OUTPUTS,
                    Selector::MAX_OUTPUTS
                )
            }
            CommandError::UnknownSelectorMode(token) => {
                write!(
                    formatter,
                    "{token} is not a selector mode (counter, setter)"
                )
            }
            CommandError::UnknownPassMode(token) => {
                write!(formatter, "{token} is not a pass mode (pass, index)")
            }
            CommandError::WrongRandomizerOutputs(token) => {
                write!(
                    formatter,
                    "a randomizer takes {} to {} outputs, not {token}",
                    Randomizer::MIN_OUTPUTS,
                    Randomizer::MAX_OUTPUTS
                )
            }
            CommandError::BadChance(token) => {
                write!(formatter, "{token} is not a chance (0 to 100 percent)")
            }
            CommandError::NoPort(face) => {
                write!(formatter, "there is no output port on {}", face.name())
            }
        }
    }
}

impl std::error::Error for CommandError {}

/// The command root and its alias.
const ROOTS: [&str; 2] = ["lbr", "little_big_redstone"];

/// Parse a command line (with or without its leading slash).
///
/// # Errors
/// A [`CommandError`] naming what was wrong, for the reply.
pub fn parse_command(line: &str) -> Result<Command, CommandError> {
    let line = line.trim();
    let line = line.strip_prefix('/').unwrap_or(line);
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let Some(root) = tokens.first() else {
        return Err(CommandError::WrongArity);
    };
    if !ROOTS.contains(root) {
        return Ok(Command::Unknown);
    }
    let Some(verb) = tokens.get(1) else {
        return Err(CommandError::WrongArity);
    };
    match *verb {
        "help" => {
            if tokens.len() == 2 {
                Ok(Command::Help)
            } else {
                Err(CommandError::WrongArity)
            }
        }
        "circuit" => {
            if tokens.len() < 5 {
                return Err(CommandError::WrongArity);
            }
            let pos = [
                parse_coordinate(tokens[2])?,
                parse_coordinate(tokens[3])?,
                parse_coordinate(tokens[4])?,
            ];
            let Some(action) = tokens.get(5) else {
                return Err(CommandError::WrongArity);
            };
            match *action {
                "status" => {
                    if tokens.len() == 6 {
                        Ok(Command::Status { pos })
                    } else {
                        Err(CommandError::WrongArity)
                    }
                }
                "clear" => {
                    if tokens.len() == 6 {
                        Ok(Command::Clear { pos })
                    } else {
                        Err(CommandError::WrongArity)
                    }
                }
                "debug" => {
                    if tokens.len() == 6 {
                        Ok(Command::Debug { pos })
                    } else {
                        Err(CommandError::WrongArity)
                    }
                }
                "output" => {
                    if tokens.len() != 9 {
                        return Err(CommandError::WrongArity);
                    }
                    let face = parse_face(tokens[6])?;
                    let strength = parse_strength(tokens[7])?;
                    let power_type = parse_power_type(tokens[8])?;
                    Ok(Command::SetOutput {
                        pos,
                        face,
                        strength,
                        power_type,
                    })
                }
                "latch" => {
                    let faces = tokens[6..]
                        .iter()
                        .map(|token| parse_face(token))
                        .collect::<Result<Vec<Face>, CommandError>>()?;
                    let [set, reset, output] = faces.as_slice() else {
                        return Err(CommandError::WrongArity);
                    };
                    check_faces(&[*set, *reset, *output])?;
                    Ok(Command::ConfigureLatch {
                        pos,
                        set: *set,
                        reset: *reset,
                        output: *output,
                    })
                }
                "tff" => {
                    let faces = tokens[6..]
                        .iter()
                        .map(|token| parse_face(token))
                        .collect::<Result<Vec<Face>, CommandError>>()?;
                    let [input, output] = faces.as_slice() else {
                        return Err(CommandError::WrongArity);
                    };
                    check_faces(&[*input, *output])?;
                    Ok(Command::ConfigureTFlipFlop {
                        pos,
                        input: *input,
                        output: *output,
                    })
                }
                "throttle" => {
                    let (input, output, throttler) = parse_throttler_tokens(&tokens[6..])?;
                    Ok(Command::ConfigurePulseThrottler {
                        pos,
                        input,
                        output,
                        throttler,
                    })
                }
                "sequencer" => {
                    let (input, output, reset, sequencer) = parse_sequencer_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureSequencer {
                        pos,
                        input,
                        output,
                        reset,
                        sequencer,
                    })
                }
                "battery" => {
                    let (output, battery) = parse_battery_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureBattery {
                        pos,
                        output,
                        battery,
                    })
                }
                "reader" => {
                    let (direction, output, reader) = parse_reader_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureReader {
                        pos,
                        direction,
                        output,
                        reader,
                    })
                }
                "tag" => {
                    let (label, emitters, sensor, threshold) = parse_tag_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureTag {
                        pos,
                        label,
                        emitters,
                        sensor,
                        threshold,
                    })
                }
                "calculator" => {
                    let (inputs, output, calculator) = parse_calculator_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureCalculator {
                        pos,
                        inputs,
                        output,
                        calculator,
                    })
                }
                "comparator" => {
                    let (inputs, output, comparator) = parse_comparator_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureComparator {
                        pos,
                        inputs,
                        output,
                        comparator,
                    })
                }
                "selector" => {
                    let (inputs, outputs, selector) = parse_selector_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureSelector {
                        pos,
                        inputs,
                        outputs,
                        selector,
                    })
                }
                "randomizer" => {
                    let (input, outputs, randomizer) = parse_randomizer_tokens(&tokens[6..])?;
                    Ok(Command::ConfigureRandomizer {
                        pos,
                        input,
                        outputs,
                        randomizer,
                    })
                }
                other => {
                    let Some(gate) = GateKind::parse(other) else {
                        return Err(CommandError::UnknownAction(other.to_owned()));
                    };
                    let faces = tokens[6..]
                        .iter()
                        .map(|token| parse_face(token))
                        .collect::<Result<Vec<Face>, CommandError>>()?;
                    if faces.len() < 2 {
                        return Err(CommandError::WrongArity);
                    }
                    let (output, inputs) = faces.split_last().ok_or(CommandError::WrongArity)?;
                    check_layout(gate, inputs, *output)?;
                    Ok(Command::Configure {
                        pos,
                        gate,
                        inputs: inputs.to_vec(),
                        output: *output,
                    })
                }
            }
        }
        _ => Err(CommandError::UnknownAction((*verb).to_owned())),
    }
}

fn parse_coordinate(token: &str) -> Result<i32, CommandError> {
    token
        .parse::<i32>()
        .map_err(|_| CommandError::BadCoordinate(token.to_owned()))
}

fn parse_face(token: &str) -> Result<Face, CommandError> {
    Face::parse(token).ok_or_else(|| CommandError::UnknownFace(token.to_owned()))
}

fn parse_strength(token: &str) -> Result<u8, CommandError> {
    token
        .parse::<i32>()
        .ok()
        .and_then(|value| u8::try_from(value).ok())
        .filter(|strength| *strength <= 15)
        .ok_or_else(|| CommandError::BadStrength(token.to_owned()))
}

fn parse_duration(token: &str) -> Result<u32, CommandError> {
    token
        .parse::<u32>()
        .map_err(|_| CommandError::BadDuration(token.to_owned()))
}

/// Parse the pulse throttler's tokens after its command word: `<input>
/// <output> [duration] [strength]`. The settings default to the jar's own
/// (`PulseThrottlerConfig.DEFAULT`: 1 tick, pass the input's strength).
///
/// # Errors
/// [`CommandError::WrongArity`] when the port list is short or there are too
/// many settings, [`CommandError::UnknownFace`], [`CommandError::DuplicateFace`],
/// [`CommandError::BadDuration`] or [`CommandError::BadStrength`].
pub fn parse_throttler_tokens(
    tokens: &[&str],
) -> Result<(Face, Face, PulseThrottler), CommandError> {
    let (faces, settings) = tokens.split_at(tokens.len().min(2));
    let [input, output] = faces else {
        return Err(CommandError::WrongArity);
    };
    if settings.len() > 2 {
        return Err(CommandError::WrongArity);
    }
    let input = parse_face(input)?;
    let output = parse_face(output)?;
    check_faces(&[input, output])?;
    let duration = match settings.first() {
        Some(token) => parse_duration(token)?,
        None => PulseThrottler::DEFAULT.duration,
    };
    let signal_strength = match settings.get(1) {
        Some(token) => parse_strength(token)?,
        None => PulseThrottler::DEFAULT.signal_strength,
    };
    Ok((
        input,
        output,
        PulseThrottler {
            duration,
            signal_strength,
        },
    ))
}

/// Parse the sequencer's tokens after its command word: `<input> <output>
/// [delay] [weak|strong|counter] [on|off] [reset-face]`. The settings default to
/// the jar's own (`LogicSequencerConfig.DEFAULT`: 20 ticks, weak, no auto reset,
/// no reset port); a reset face enables the second input port.
///
/// # Errors
/// [`CommandError::WrongArity`] when the port list is short or there are too
/// many settings, [`CommandError::UnknownFace`], [`CommandError::DuplicateFace`],
/// [`CommandError::BadDuration`], [`CommandError::UnknownMode`] or
/// [`CommandError::UnknownSwitch`].
pub fn parse_sequencer_tokens(
    tokens: &[&str],
) -> Result<(Face, Face, Option<Face>, Sequencer), CommandError> {
    let (faces, settings) = tokens.split_at(tokens.len().min(2));
    let [input, output] = faces else {
        return Err(CommandError::WrongArity);
    };
    if settings.len() > 4 {
        return Err(CommandError::WrongArity);
    }
    let input = parse_face(input)?;
    let output = parse_face(output)?;
    let delay = match settings.first() {
        Some(token) => parse_duration(token)?,
        None => Sequencer::DEFAULT.delay,
    };
    let mode = match settings.get(1) {
        Some(token) => SequencerMode::parse(token)
            .ok_or_else(|| CommandError::UnknownMode((*token).to_owned()))?,
        None => Sequencer::DEFAULT.mode,
    };
    let auto_reset = match settings.get(2) {
        Some(&"on") => true,
        Some(&"off") => false,
        Some(token) => return Err(CommandError::UnknownSwitch((*token).to_owned())),
        None => Sequencer::DEFAULT.auto_reset,
    };
    let reset = match settings.get(3) {
        Some(token) => Some(parse_face(token)?),
        None => None,
    };
    let mut faces = vec![input, output];
    if let Some(reset) = reset {
        faces.push(reset);
    }
    check_faces(&faces)?;
    Ok((
        input,
        output,
        reset,
        Sequencer {
            mode,
            delay,
            auto_reset,
            reset_port: reset.is_some(),
        },
    ))
}

/// Parse the battery's tokens after its command word: `<output> [strength]`.
/// The strength defaults to the jar's own (`LogicBatteryConfig.DEFAULT`: 1).
///
/// # Errors
/// [`CommandError::WrongArity`] when the output face is missing or there is
/// more than one setting, [`CommandError::UnknownFace`] for an unknown face
/// and [`CommandError::BadStrength`] outside `0..=15`.
pub fn parse_battery_tokens(tokens: &[&str]) -> Result<(Face, Battery), CommandError> {
    let (faces, settings) = tokens.split_at(tokens.len().min(1));
    let [output] = faces else {
        return Err(CommandError::WrongArity);
    };
    if settings.len() > 1 {
        return Err(CommandError::WrongArity);
    }
    let output = parse_face(output)?;
    let signal_strength = match settings.first() {
        Some(token) => parse_strength(token)?,
        None => Battery::DEFAULT.signal_strength,
    };
    Ok((output, Battery::new(signal_strength)))
}

/// Parse the reader's tokens after its command word: `<direction> <output>
/// [mode] [threshold] [comparison]`. The settings default to the jar's own
/// (`LogicReaderConfig.DEFAULT`: item mode, 50%, signal 1, at least); a
/// comparator threshold is 1..=15.
///
/// # Errors
/// [`CommandError::WrongArity`] when the faces are missing or there are too
/// many settings, [`CommandError::UnknownFace`], [`CommandError::DuplicateFace`],
/// [`CommandError::UnknownReaderMode`], [`CommandError::BadThreshold`] or
/// [`CommandError::UnknownComparison`].
pub fn parse_reader_tokens(tokens: &[&str]) -> Result<(Face, Face, Reader), CommandError> {
    let (faces, settings) = tokens.split_at(tokens.len().min(2));
    let [direction, output] = faces else {
        return Err(CommandError::WrongArity);
    };
    if settings.len() > 3 {
        return Err(CommandError::WrongArity);
    }
    let direction = parse_face(direction)?;
    let output = parse_face(output)?;
    check_faces(&[direction, output])?;
    let mut reader = Reader {
        direction,
        ..Reader::DEFAULT
    };
    if let Some(token) = settings.first() {
        reader.mode = ReaderMode::parse(token)
            .ok_or_else(|| CommandError::UnknownReaderMode((*token).to_owned()))?;
    }
    if let Some(token) = settings.get(1) {
        match reader.mode {
            ReaderMode::Comparator => {
                let threshold = parse_strength(token)?;
                if !(Reader::MIN_SIGNAL..=Reader::MAX_SIGNAL).contains(&threshold) {
                    return Err(CommandError::BadThreshold((*token).to_owned()));
                }
                reader.signal_threshold = threshold;
            }
            ReaderMode::Item => {
                reader.fill_threshold = FillThreshold::parse(token)
                    .ok_or_else(|| CommandError::BadThreshold((*token).to_owned()))?;
            }
        }
    }
    if let Some(token) = settings.get(2) {
        reader.comparison = match *token {
            "<=" => Comparison::LessThanOrEqual,
            "==" => Comparison::Equal,
            ">=" => Comparison::GreaterThanOrEqual,
            other => return Err(CommandError::UnknownComparison(other.to_owned())),
        };
    }
    Ok((direction, output, reader))
}

fn parse_power_type(token: &str) -> Result<PowerType, CommandError> {
    match token {
        "weak" => Ok(PowerType::Weak),
        "strong" => Ok(PowerType::Strong),
        other => Err(CommandError::UnknownPowerType(other.to_owned())),
    }
}

/// Parse the tag's tokens after its command word: `<label> <emitter…>
/// <sensor> [threshold]`. The label is the jar's pattern (at most 24
/// characters), the last face is the sensor's output face, and the threshold
/// defaults to the jar's 1 (`LogicTagConfig.DEFAULT`).
///
/// # Errors
/// [`CommandError::WrongArity`] without a label or an emitter/sensor pair,
/// [`CommandError::BadLabel`], [`CommandError::UnknownFace`],
/// [`CommandError::DuplicateFace`] and [`CommandError::BadTagThreshold`]
/// outside 1..=100.
pub fn parse_tag_tokens(tokens: &[&str]) -> Result<(String, Vec<Face>, Face, u8), CommandError> {
    let Some((label, rest)) = tokens.split_first() else {
        return Err(CommandError::WrongArity);
    };
    let label = check_label(label)?;
    let (faces, threshold) = match rest.split_last() {
        Some((last, faces)) => match last.parse::<i32>() {
            Ok(value) => (faces, check_tag_threshold(value, last)?),
            Err(_) => (rest, TagConfig::DEFAULT.threshold),
        },
        None => (rest, TagConfig::DEFAULT.threshold),
    };
    let faces = faces
        .iter()
        .map(|token| parse_face(token))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    let Some((sensor, emitters)) = faces.split_last() else {
        return Err(CommandError::WrongArity);
    };
    if emitters.is_empty() {
        return Err(CommandError::WrongArity);
    }
    check_faces(&faces)?;
    Ok((label, emitters.to_vec(), *sensor, threshold))
}

/// Parse the calculator's tokens after its command word: `<input…> <output>
/// [addition|subtraction]`. The mode defaults to the jar's own
/// (`LogicCalculatorConfig.DEFAULT`: addition), and the input count must be the
/// codec's 2..=10.
///
/// # Errors
/// [`CommandError::WrongArity`] without an input and an output, the face
/// refusals ([`CommandError::UnknownFace`], [`CommandError::DuplicateFace`])
/// and [`CommandError::WrongCalculatorInputs`] outside `2..=10`.
pub fn parse_calculator_tokens(
    tokens: &[&str],
) -> Result<(Vec<Face>, Face, Calculator), CommandError> {
    let (faces, mode) = match tokens.split_last() {
        Some((last, rest)) => match CalculatorMode::parse(last) {
            Some(mode) => (rest, mode),
            None => (tokens, Calculator::DEFAULT.mode),
        },
        None => (tokens, Calculator::DEFAULT.mode),
    };
    if faces.len() < 2 {
        return Err(CommandError::WrongArity);
    }
    let faces = faces
        .iter()
        .map(|token| parse_face(token))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    check_faces(&faces)?;
    let (output, inputs) = faces.split_last().ok_or(CommandError::WrongArity)?;
    let count = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
    let calculator = Calculator::new(mode, count);
    if !calculator.accepts(count) {
        return Err(CommandError::WrongCalculatorInputs(count));
    }
    Ok((inputs.to_vec(), *output, calculator))
}

/// Parse the comparator's tokens after its command word: `<input…> <output>
/// [strength] [all|any] [<=|==|>=] [override]`. The settings default to the
/// jar's own (`LogicComparatorConfig.DEFAULT`: pass A in, all mode, equal to,
/// no override); with a strength of 0 the first input face is A, otherwise A
/// is the constant and every input face is B.
///
/// # Errors
/// [`CommandError::WrongArity`] without an input and an output or with too
/// many settings, the face refusals ([`CommandError::UnknownFace`],
/// [`CommandError::DuplicateFace`]), [`CommandError::BadStrength`] outside
/// `0..=15`, [`CommandError::UnknownAccumulationMode`],
/// [`CommandError::UnknownComparison`] and
/// [`CommandError::WrongComparatorInputs`] outside 1..=10 B inputs.
pub fn parse_comparator_tokens(
    tokens: &[&str],
) -> Result<(Vec<Face>, Face, Comparator), CommandError> {
    let split = tokens
        .iter()
        .position(|token| Face::parse(token).is_none())
        .unwrap_or(tokens.len());
    let (faces, settings) = tokens.split_at(split);
    if settings.len() > 4 {
        return Err(CommandError::WrongArity);
    }
    let faces = faces
        .iter()
        .map(|token| parse_face(token))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    if faces.len() < 2 {
        return Err(CommandError::WrongArity);
    }
    check_faces(&faces)?;
    let (output, inputs) = faces.split_last().ok_or(CommandError::WrongArity)?;
    let mut comparator = Comparator::DEFAULT;
    if let Some(token) = settings.first() {
        comparator.signal_strength = parse_strength(token)?;
    }
    if let Some(token) = settings.get(1) {
        comparator.mode = AccumulationMode::parse(token)
            .ok_or_else(|| CommandError::UnknownAccumulationMode((*token).to_owned()))?;
    }
    if let Some(token) = settings.get(2) {
        comparator.comparison = match *token {
            "<=" => Comparison::LessThanOrEqual,
            "==" => Comparison::Equal,
            ">=" => Comparison::GreaterThanOrEqual,
            other => return Err(CommandError::UnknownComparison(other.to_owned())),
        };
    }
    if let Some(token) = settings.get(3) {
        comparator.output_override = parse_strength(token)?;
    }
    let count = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
    let b_count = count.saturating_sub(u8::from(comparator.signal_strength == 0));
    if !comparator.accepts(b_count) {
        return Err(CommandError::WrongComparatorInputs(b_count));
    }
    comparator.inputs = b_count;
    Ok((inputs.to_vec(), *output, comparator))
}

/// Parse the selector's tokens after its command word: `<face...>
/// [counter|setter] [outputs] [pass|index]`. The faces are the input ports then
/// the output ports; the output count (default 2) decides where they split and
/// the mode (default counter) decides the input count.
///
/// # Errors
/// [`CommandError::WrongArity`] without enough faces or with too many settings,
/// the face refusals ([`CommandError::UnknownFace`],
/// [`CommandError::DuplicateFace`]), [`CommandError::UnknownSelectorMode`],
/// [`CommandError::WrongSelectorOutputs`], [`CommandError::UnknownPassMode`]
/// and [`CommandError::WrongSelectorInputs`].
pub fn parse_selector_tokens(
    tokens: &[&str],
) -> Result<(Vec<Face>, Vec<Face>, Selector), CommandError> {
    let split = tokens
        .iter()
        .position(|token| Face::parse(token).is_none())
        .unwrap_or(tokens.len());
    let (faces, settings) = tokens.split_at(split);
    if settings.len() > 3 {
        return Err(CommandError::WrongArity);
    }
    let faces = faces
        .iter()
        .map(|token| parse_face(token))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    let mut selector = Selector::DEFAULT;
    if let Some(token) = settings.first() {
        selector.mode = SelectorMode::parse(token)
            .ok_or_else(|| CommandError::UnknownSelectorMode((*token).to_owned()))?;
    }
    if let Some(token) = settings.get(1) {
        match token.parse::<u8>().ok() {
            Some(outputs) if selector.accepts(outputs) => selector.outputs = outputs,
            _ => return Err(CommandError::WrongSelectorOutputs((*token).to_owned())),
        }
    }
    if let Some(token) = settings.get(2) {
        selector.pass_signal = match *token {
            "pass" => true,
            "index" => false,
            other => return Err(CommandError::UnknownPassMode(other.to_owned())),
        };
    }
    let input_count = usize::from(selector.input_ports());
    if faces.len() != input_count + usize::from(selector.outputs) {
        return Err(CommandError::WrongSelectorInputs {
            mode: selector.mode,
            got: u8::try_from(faces.len().saturating_sub(usize::from(selector.outputs)))
                .unwrap_or(u8::MAX),
        });
    }
    check_faces(&faces)?;
    let (inputs, outputs) = faces.split_at(input_count);
    Ok((inputs.to_vec(), outputs.to_vec(), selector))
}

/// Parse the randomizer's tokens after its command word: `<input> <output…>
/// [chance]`. The faces are the input port then the output ports; the chance
/// (default 100) is a percentage and the output count is the faces'.
///
/// # Errors
/// [`CommandError::WrongArity`] without an input or with too many settings,
/// the face refusals ([`CommandError::UnknownFace`],
/// [`CommandError::DuplicateFace`]), [`CommandError::WrongRandomizerOutputs`]
/// and [`CommandError::BadChance`].
pub fn parse_randomizer_tokens(
    tokens: &[&str],
) -> Result<(Face, Vec<Face>, Randomizer), CommandError> {
    let split = tokens
        .iter()
        .position(|token| Face::parse(token).is_none())
        .unwrap_or(tokens.len());
    let (faces, settings) = tokens.split_at(split);
    if settings.len() > 1 {
        return Err(CommandError::WrongArity);
    }
    let faces = faces
        .iter()
        .map(|token| parse_face(token))
        .collect::<Result<Vec<Face>, CommandError>>()?;
    let Some((input, outputs)) = faces.split_first() else {
        return Err(CommandError::WrongArity);
    };
    check_faces(&faces)?;
    let mut randomizer = Randomizer::DEFAULT;
    if let Some(token) = settings.first() {
        randomizer.chance = token
            .parse::<u8>()
            .ok()
            .filter(|chance| *chance <= 100)
            .ok_or_else(|| CommandError::BadChance((*token).to_owned()))?;
    }
    let count = u8::try_from(outputs.len()).unwrap_or(u8::MAX);
    if !randomizer.accepts(count) {
        return Err(CommandError::WrongRandomizerOutputs(count.to_string()));
    }
    randomizer.outputs = count;
    Ok((*input, outputs.to_vec(), randomizer))
}

/// Check a tag label: the jar's `[a-zA-Z0-9_/]*`, at most
/// [`TagConfig::MAX_LABEL`] characters (`LogicTagLabel`).
///
/// # Errors
/// [`CommandError::BadLabel`], naming the token.
pub fn check_label(label: &str) -> Result<String, CommandError> {
    if TagConfig::valid_label(label) {
        Ok(label.to_owned())
    } else {
        Err(CommandError::BadLabel(label.to_owned()))
    }
}

/// Check a tag sensor threshold: the jar's `Codec.intRange(1, 100)`.
///
/// # Errors
/// [`CommandError::BadTagThreshold`], naming the token.
pub fn check_tag_threshold(value: i32, token: &str) -> Result<u8, CommandError> {
    u8::try_from(value)
        .ok()
        .filter(|threshold| {
            (TagConfig::MIN_THRESHOLD..=TagConfig::MAX_THRESHOLD).contains(threshold)
        })
        .ok_or_else(|| CommandError::BadTagThreshold(token.to_owned()))
}

/// Refuse a face named twice among the ports a command would place: a face
/// carries one port only (`logic/io.md`).
///
/// # Errors
/// [`CommandError::DuplicateFace`], naming the repeated face.
pub fn check_faces(faces: &[Face]) -> Result<(), CommandError> {
    let mut named: Vec<Face> = Vec::with_capacity(faces.len());
    for face in faces.iter().copied() {
        if named.contains(&face) {
            return Err(CommandError::DuplicateFace(face));
        }
        named.push(face);
    }
    Ok(())
}

/// Check a gate layout before it is built or stored: the input count is inside
/// the gate's own range and every face carries at most one port. Both the line
/// parser and the typed command path refuse with the same value.
///
/// # Errors
/// [`CommandError::WrongInputCount`] or [`CommandError::DuplicateFace`].
pub fn check_layout(gate: GateKind, inputs: &[Face], output: Face) -> Result<Gate, CommandError> {
    let wanted = u8::try_from(inputs.len()).unwrap_or(u8::MAX);
    let configured = Gate::new(gate, wanted);
    if !configured.accepts(wanted) {
        return Err(CommandError::WrongInputCount { gate, got: wanted });
    }
    let mut named: Vec<Face> = Vec::with_capacity(inputs.len() + 1);
    for face in inputs.iter().copied().chain(std::iter::once(output)) {
        if named.contains(&face) {
            return Err(CommandError::DuplicateFace(face));
        }
        named.push(face);
    }
    Ok(configured)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The jar's own truth table for the AND gate
    /// (`guides/little_big_redstone/guide/logic/and_gate.md`): 0,0 → 0;
    /// 0,1 → 0; 1,0 → 0; 1,1 → 1.
    #[test]
    fn and_gate_truth_table_matches_the_guide() {
        let rows = [(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 1, 1)];
        for (a, b, want) in rows {
            assert_eq!(
                and_output(&[a, b]),
                want,
                "AND({a},{b}) should be {want} (the jar's truth table)"
            );
        }
    }

    /// The guide's analog rule: "AND Gates will yield an output signal equal to
    /// the greatest input signal" — with every input on
    /// (`ANDGate.processInputs`: zero if any input is zero, else the maximum).
    #[test]
    fn and_gate_yields_the_greatest_input_when_all_are_on() {
        assert_eq!(and_output(&[15, 5]), 15);
        assert_eq!(and_output(&[5, 15]), 15);
        assert_eq!(and_output(&[1, 1]), 1);
        assert_eq!(and_output(&[15, 0]), 0);
        assert_eq!(and_output(&[0, 15]), 0);
    }

    /// `MultiLogicGateConfig.inputPortsAllowed()` is `2..=10` for the
    /// multi-input gates, and the constructor clamps into it; a NOT gate takes
    /// exactly one input.
    #[test]
    fn every_gate_clamps_its_input_count_to_its_own_range() {
        for kind in [
            GateKind::And,
            GateKind::Or,
            GateKind::Xor,
            GateKind::Nand,
            GateKind::Nor,
        ] {
            assert_eq!(Gate::new(kind, 0).inputs, 2, "{}", kind.name());
            assert_eq!(Gate::new(kind, 1).inputs, 2, "{}", kind.name());
            assert_eq!(Gate::new(kind, 2).inputs, 2, "{}", kind.name());
            assert_eq!(Gate::new(kind, 7).inputs, 7, "{}", kind.name());
            assert_eq!(Gate::new(kind, 10).inputs, 10, "{}", kind.name());
            assert_eq!(Gate::new(kind, 11).inputs, 10, "{}", kind.name());
            assert_eq!(Gate::new(kind, 200).inputs, 10, "{}", kind.name());
            assert!(Gate::new(kind, 4).accepts(4), "{}", kind.name());
            assert!(!Gate::new(kind, 4).accepts(1), "{}", kind.name());
            assert!(!Gate::new(kind, 4).accepts(11), "{}", kind.name());
        }
        assert_eq!(Gate::new(GateKind::Not, 0).inputs, 1);
        assert_eq!(Gate::new(GateKind::Not, 4).inputs, 1);
        assert!(Gate::new(GateKind::Not, 1).accepts(1));
        assert!(!Gate::new(GateKind::Not, 1).accepts(2));
        assert_eq!(Gate::default().kind, GateKind::And);
        assert_eq!(Gate::default().inputs, 2, "the default is the minimum");
    }

    /// The jar's OR truth table and its analog rule (`logic/or_gate.md`):
    /// "OR Gates will yield an output signal equal to the greatest input signal."
    #[test]
    fn or_gate_truth_table_and_analog_rule_match_the_guide() {
        for (a, b, want) in [(0, 0, 0), (0, 1, 1), (1, 0, 1), (1, 1, 1)] {
            assert_eq!(
                gate_output(GateKind::Or, &[a, b]),
                want,
                "OR({a},{b}) should be {want} (the jar's truth table)"
            );
        }
        assert_eq!(gate_output(GateKind::Or, &[15, 5]), 15);
        assert_eq!(gate_output(GateKind::Or, &[5, 15]), 15);
        assert_eq!(gate_output(GateKind::Or, &[5, 3, 0, 7]), 7);
        assert_eq!(gate_output(GateKind::Or, &[0, 0, 0, 0]), 0);
    }

    /// The jar's XOR truth table, its analog rule and its odd-parity rule
    /// (`logic/xor_gate.md`: "only has an ON output when an odd number of inputs
    /// are ON"), including the guide's own four-input scene.
    #[test]
    fn xor_gate_truth_table_and_odd_parity_match_the_guide() {
        for (a, b, want) in [(0, 0, 0), (0, 1, 1), (1, 0, 1), (1, 1, 0)] {
            assert_eq!(
                gate_output(GateKind::Xor, &[a, b]),
                want,
                "XOR({a},{b}) should be {want} (the jar's truth table)"
            );
        }
        assert_eq!(gate_output(GateKind::Xor, &[15, 0, 0, 0]), 15);
        assert_eq!(gate_output(GateKind::Xor, &[15, 15, 0, 0]), 0);
        assert_eq!(gate_output(GateKind::Xor, &[15, 15, 15, 0]), 15);
        assert_eq!(gate_output(GateKind::Xor, &[15, 15, 15, 15]), 0);
        assert_eq!(
            gate_output(GateKind::Xor, &[15, 5, 3]),
            15,
            "an odd set yields the greatest input"
        );
        assert_eq!(gate_output(GateKind::Xor, &[5, 3, 1]), 5);
        assert_eq!(gate_output(GateKind::Xor, &[5, 3]), 0);
    }

    /// `NOTGate.processInputs`: `inputs[0] == 0 ? 1 : 0` — boolean, so a 15
    /// input still yields exactly 1.
    #[test]
    fn not_gate_inverts_and_is_boolean() {
        assert_eq!(gate_output(GateKind::Not, &[0]), 1);
        assert_eq!(gate_output(GateKind::Not, &[1]), 0);
        assert_eq!(gate_output(GateKind::Not, &[15]), 0);
    }

    /// The jar's NAND truth table (`logic/nand_gate.md`) and its boolean rule
    /// (`NANDGate.processInputs`: 1 when any input is 0, else 0).
    #[test]
    fn nand_gate_truth_table_is_boolean() {
        for (a, b, want) in [(0, 0, 1), (0, 1, 1), (1, 0, 1), (1, 1, 0)] {
            assert_eq!(
                gate_output(GateKind::Nand, &[a, b]),
                want,
                "NAND({a},{b}) should be {want} (the jar's truth table)"
            );
        }
        assert_eq!(
            gate_output(GateKind::Nand, &[15, 15, 0]),
            1,
            "NAND yields 1, never the greatest input"
        );
        assert_eq!(gate_output(GateKind::Nand, &[15, 15, 15]), 0);
    }

    /// The jar's NOR truth table (`logic/nor_gate.md`) and its boolean rule
    /// (`NORGate.processInputs`: 0 when any input is on, else 1).
    #[test]
    fn nor_gate_truth_table_is_boolean() {
        for (a, b, want) in [(0, 0, 1), (0, 1, 0), (1, 0, 0), (1, 1, 0)] {
            assert_eq!(
                gate_output(GateKind::Nor, &[a, b]),
                want,
                "NOR({a},{b}) should be {want} (the jar's truth table)"
            );
        }
        assert_eq!(gate_output(GateKind::Nor, &[0, 0, 3]), 0);
        assert_eq!(gate_output(GateKind::Nor, &[0, 0, 0, 0]), 1);
    }

    /// A gate is handed exactly its configured port count by the evaluator; a
    /// board that disagrees stays inert instead of inventing an answer.
    #[test]
    fn a_gate_whose_inputs_do_not_match_its_configuration_is_dark() {
        let gate = Gate::new(GateKind::And, 3);
        assert_eq!(evaluate_gate(&gate, &[1, 1]), 0);
        let gate = Gate::new(GateKind::Not, 1);
        assert_eq!(evaluate_gate(&gate, &[]), 0);
        let gate = Gate::new(GateKind::Nor, 2);
        assert_eq!(
            evaluate_gate(&gate, &[]),
            0,
            "an empty input list is not a NOR(1)"
        );
    }

    /// Every gate has its command word, its stored component type and its
    /// readout label, and the two spellings are not interchangeable.
    #[test]
    fn every_gate_kind_has_its_command_word_and_stored_type() {
        for (kind, word, type_name, label) in [
            (GateKind::And, "and", "and_gate", "AND"),
            (GateKind::Or, "or", "or_gate", "OR"),
            (GateKind::Xor, "xor", "xor_gate", "XOR"),
            (GateKind::Nand, "nand", "nand_gate", "NAND"),
            (GateKind::Nor, "nor", "nor_gate", "NOR"),
            (GateKind::Not, "not", "not_gate", "NOT"),
        ] {
            assert_eq!(kind.name(), word);
            assert_eq!(kind.type_name(), type_name);
            assert_eq!(kind.label(), label);
            assert_eq!(GateKind::parse(word), Some(kind));
            assert_eq!(GateKind::from_type(type_name), Some(kind));
        }
        assert_eq!(GateKind::parse("Flip"), None);
        assert_eq!(GateKind::parse("OR"), None);
        assert_eq!(
            GateKind::parse("and_gate"),
            None,
            "the stored type is not a command word"
        );
        assert_eq!(GateKind::from_type("flip_gate"), None);
    }

    /// A circuit can be built from any of the six gates; the guide's four-input
    /// scenes become four input ports, the gate and the output.
    #[test]
    fn a_circuit_can_be_built_from_any_gate() {
        for kind in GateKind::ALL {
            let inputs: &[Face] = if kind == GateKind::Not {
                &[Face::North]
            } else {
                &[Face::North, Face::South]
            };
            let circuit = Circuit::with_gate(kind, inputs, Face::East)
                .expect("distinct inputs and one output");
            assert_eq!(
                circuit.components().len(),
                inputs.len() + 2,
                "input ports, the gate and the output port ({})",
                kind.name()
            );
            assert_eq!(
                circuit.wires().len(),
                inputs.len() + 1,
                "one wire per input and one to the output ({})",
                kind.name()
            );
            assert!(
                circuit.components().iter().any(|component| matches!(
                    &component.kind,
                    ComponentKind::Gate(gate) if gate.kind == kind
                )),
                "{} is on the board",
                kind.name()
            );
        }
        let circuit = Circuit::with_gate(
            GateKind::Or,
            &[Face::North, Face::South, Face::West, Face::Up],
            Face::East,
        )
        .expect("four inputs and an output");
        assert_eq!(circuit.components().len(), 6);
        assert_eq!(circuit.wires().len(), 5);
    }

    /// The layout refusals: a gate refuses an input count outside its range, and
    /// no face carries two ports.
    #[test]
    fn building_a_gate_refuses_a_count_or_face_it_cannot_use() {
        assert_eq!(
            Circuit::with_gate(GateKind::Not, &[Face::North, Face::South], Face::East),
            Err(CommandError::WrongInputCount {
                gate: GateKind::Not,
                got: 2,
            })
        );
        assert_eq!(
            Circuit::with_gate(GateKind::And, &[Face::North], Face::East),
            Err(CommandError::WrongInputCount {
                gate: GateKind::And,
                got: 1,
            })
        );
        assert_eq!(
            Circuit::with_gate(GateKind::Or, &[Face::North, Face::North], Face::East),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            Circuit::with_gate(GateKind::Or, &[Face::North, Face::South], Face::South),
            Err(CommandError::DuplicateFace(Face::South))
        );
    }

    /// The command surface names every gate and can retarget the output port, so
    /// a pass-through output exposes the gate's own analog value.
    #[test]
    fn the_command_parses_every_gate_and_the_output_port() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 or north south east"),
            Ok(Command::Configure {
                pos: [0, 64, 0],
                gate: GateKind::Or,
                inputs: vec![Face::North, Face::South],
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("/lbr circuit 1 2 3 not north east"),
            Ok(Command::Configure {
                pos: [1, 2, 3],
                gate: GateKind::Not,
                inputs: vec![Face::North],
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 xor north south west up east"),
            Ok(Command::Configure {
                pos: [0, 64, 0],
                gate: GateKind::Xor,
                inputs: vec![Face::North, Face::South, Face::West, Face::Up],
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output east 0 weak"),
            Ok(Command::SetOutput {
                pos: [0, 64, 0],
                face: Face::East,
                strength: 0,
                power_type: PowerType::Weak,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output east 9 strong"),
            Ok(Command::SetOutput {
                pos: [0, 64, 0],
                face: Face::East,
                strength: 9,
                power_type: PowerType::Strong,
            })
        );
    }

    /// The shape refusals the gate commands add, each naming what was wrong.
    #[test]
    fn the_command_refuses_a_gate_shape_it_cannot_build() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 not north south east"),
            Err(CommandError::WrongInputCount {
                gate: GateKind::Not,
                got: 2,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 or north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output east 16 weak"),
            Err(CommandError::BadStrength("16".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output east -1 weak"),
            Err(CommandError::BadStrength("-1".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output east 3 thin"),
            Err(CommandError::UnknownPowerType("thin".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 output sideways 3 weak"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
    }

    /// The refusal sentences a player reads, including the article and the
    /// range: `an AND gate takes 2 to 10 inputs, not 1`.
    #[test]
    fn the_gate_refusals_read_as_sentences() {
        assert_eq!(
            CommandError::WrongInputCount {
                gate: GateKind::And,
                got: 1,
            }
            .to_string(),
            "an and gate takes 2 to 10 inputs, not 1"
        );
        assert_eq!(
            CommandError::WrongInputCount {
                gate: GateKind::Not,
                got: 2,
            }
            .to_string(),
            "a not gate takes exactly 1 input, not 2"
        );
        assert_eq!(
            CommandError::NoPort(Face::West).to_string(),
            "there is no output port on west"
        );
        assert_eq!(
            CommandError::BadStrength("16".to_owned()).to_string(),
            "16 is not a signal strength (0 to 15)"
        );
    }

    /// Retargeting the output port: a pass-through (`strength = 0`) emits the
    /// gate's own value, a fixed strength emits that, and a face with no output
    /// port refuses.
    #[test]
    fn the_output_port_can_be_retargeted() {
        let mut circuit = Circuit::with_gate(GateKind::Or, &[Face::North, Face::South], Face::East)
            .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate(signals(&[(Face::North, 15), (Face::South, 5)]));
        assert_eq!(live.power[Face::East.index()], 15);
        let live = circuit.evaluate(signals(&[(Face::North, 5), (Face::South, 3)]));
        assert_eq!(
            live.power[Face::East.index()],
            5,
            "OR passes the greatest input through"
        );
        circuit
            .set_output_port(Face::East, 9, PowerType::Strong)
            .expect("east carries the output port");
        assert_eq!(
            circuit
                .evaluate(signals(&[(Face::North, 5), (Face::South, 3)]))
                .power[Face::East.index()],
            9,
            "a fixed strength replaces the passed value"
        );
        assert_eq!(
            circuit.set_output_port(Face::North, 0, PowerType::Weak),
            Err(CommandError::NoPort(Face::North)),
            "north is an input port"
        );
    }

    /// XOR's analog rule with a pass-through output: the greatest input when an
    /// odd number are on, nothing when the parity is even.
    #[test]
    fn a_passing_output_port_exposes_xor_parity() {
        let mut circuit = Circuit::with_gate(
            GateKind::Xor,
            &[Face::North, Face::South, Face::West],
            Face::East,
        )
        .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        assert_eq!(
            circuit
                .evaluate(signals(&[
                    (Face::North, 15),
                    (Face::South, 5),
                    (Face::West, 3)
                ]))
                .power[Face::East.index()],
            15,
            "three inputs are odd, so the greatest passes"
        );
        assert_eq!(
            circuit
                .evaluate(signals(&[(Face::North, 5), (Face::South, 3)]))
                .power[Face::East.index()],
            0,
            "two inputs are even, so XOR is dark"
        );
        // NAND and NOR are boolean whatever the input strengths.
        let mut nand = Circuit::with_gate(GateKind::Nand, &[Face::North, Face::South], Face::East)
            .expect("distinct faces");
        nand.set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        assert_eq!(
            nand.evaluate(signals(&[(Face::North, 15), (Face::South, 0)]))
                .power[Face::East.index()],
            1,
            "NAND emits 1, not 15"
        );
    }

    /// The guide's four-input scene (`and_gate.md`): every single input alone is
    /// dark, and all four together are on.
    #[test]
    fn and_gate_with_four_inputs_requires_all_four() {
        for only in 0..4 {
            let mut inputs = [0u8; 4];
            inputs[only] = 15;
            assert_eq!(and_output(&inputs), 0, "input {only} alone must stay dark");
        }
        assert_eq!(and_output(&[15, 15, 15, 15]), 15);
        assert_eq!(and_output(&[15, 15, 15, 0]), 0);
    }

    /// `LogicIO.processTickInternal`, input mode:
    /// `signalComparison.test(signal, signalStrength) ? signal : 0` — the port
    /// passes the incoming strength through, and only when it meets the
    /// comparison.
    #[test]
    fn io_input_port_passes_the_signal_when_it_meets_the_comparison() {
        let at_least_one = IoConfig {
            signal_strength: 1,
            ..IoConfig::default()
        };
        assert_eq!(io_input(&at_least_one, 0), 0);
        assert_eq!(io_input(&at_least_one, 1), 1);
        assert_eq!(io_input(&at_least_one, 15), 15);

        let exactly_five = IoConfig {
            signal_strength: 5,
            comparison: Comparison::Equal,
            ..IoConfig::default()
        };
        assert_eq!(io_input(&exactly_five, 4), 0);
        assert_eq!(io_input(&exactly_five, 5), 5);
        assert_eq!(io_input(&exactly_five, 6), 0);

        let at_most_five = IoConfig {
            signal_strength: 5,
            comparison: Comparison::LessThanOrEqual,
            ..IoConfig::default()
        };
        assert_eq!(io_input(&at_most_five, 4), 4);
        assert_eq!(io_input(&at_most_five, 5), 5);
        assert_eq!(io_input(&at_most_five, 6), 0);
        assert_eq!(
            io_input(&at_most_five, 0),
            0,
            "0 never passes (upstream: 0 is off)"
        );
    }

    /// `LogicIOConfig.DEFAULT`: input mode, north, strength 1, "at least", weak.
    #[test]
    fn io_config_defaults_match_upstream() {
        let config = IoConfig::default();
        assert!(config.input);
        assert_eq!(config.face, Face::North);
        assert_eq!(config.signal_strength, 1);
        assert_eq!(config.comparison, Comparison::GreaterThanOrEqual);
        assert_eq!(config.power_type, PowerType::Weak);
    }

    /// `LogicIO.processTickInternal`, output mode: the emitted strength is the
    /// configured one, `0` means "pass the input through", and an off output
    /// emits nothing.
    #[test]
    fn io_output_port_emits_its_configured_strength_or_passes_it() {
        let fixed = IoConfig {
            input: false,
            signal_strength: 15,
            ..IoConfig::default()
        };
        assert_eq!(io_emitted(&fixed, 5), 15);
        assert_eq!(io_emitted(&fixed, 0), 0);

        let pass = IoConfig {
            input: false,
            signal_strength: 0,
            ..IoConfig::default()
        };
        assert_eq!(io_emitted(&pass, 5), 5);
        assert_eq!(io_emitted(&pass, 0), 0);

        let input_port = IoConfig::default();
        assert_eq!(io_emitted(&input_port, 9), 0, "an input port emits nothing");
    }

    /// `LogicIOConfig.checkValid`: an input and an output port on the same face
    /// make both inert ("If I/O ports are placed ... one is an input and the
    /// other is an output on the same face - neither port will work",
    /// `logic/io.md`).
    #[test]
    fn an_input_and_an_output_port_on_one_face_are_inert() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("two distinct inputs and one output");
        // Add an output port on the north face, where input A already sits.
        circuit.push_component(Component::new(
            9,
            ComponentKind::Io(IoConfig {
                input: false,
                face: Face::North,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        let live = circuit.evaluate(signals(&[(Face::North, 15)]));
        assert_eq!(
            live.power[Face::North.index()],
            0,
            "the conflicting pair emits nothing"
        );
        assert!(
            !live.active[Face::North.index()],
            "and neither port reports the face live"
        );
        assert!(circuit.io_conflicts().contains(&Face::North));
    }

    /// Upstream `RedstoneAwareness.load` registers one port per face and skips
    /// the rest, so a second output port on a used face never drives it.
    #[test]
    fn the_first_port_on_a_face_owns_it() {
        let mut circuit = Circuit::new();
        circuit.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: Face::North,
                ..IoConfig::default()
            }),
        ));
        circuit.push_component(Component::new(
            3,
            ComponentKind::Io(IoConfig {
                input: false,
                face: Face::East,
                signal_strength: 15,
                ..IoConfig::default()
            }),
        ));
        circuit.push_component(Component::new(
            1,
            ComponentKind::Io(IoConfig {
                input: false,
                face: Face::East,
                signal_strength: 9,
                ..IoConfig::default()
            }),
        ));
        for slot in [1, 3] {
            circuit.push_wire(Wire {
                output: Port { slot: 0, index: 0 },
                input: Port { slot, index: 0 },
            });
        }
        // Slot 1 comes first, so its strength (9) is the one on the face.
        assert_eq!(
            circuit.evaluate(signals(&[(Face::North, 15)])).power[Face::East.index()],
            9
        );
    }

    /// A wire from an input port to the gate carries the face's signal; the
    /// gate's output reaches the output port on the east face.
    #[test]
    fn a_wire_carries_a_signal_from_a_face_to_the_output() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("distinct faces");
        let dark = circuit.evaluate([0; 6]);
        assert_eq!(dark.power[Face::East.index()], 0);
        assert_eq!(dark.active, [false; 6]);

        let one = circuit.evaluate(signals(&[(Face::North, 15)]));
        assert_eq!(one.power[Face::East.index()], 0, "one input is not enough");
        assert!(
            one.active[Face::North.index()],
            "the powered input face is live"
        );

        let both = circuit.evaluate(signals(&[(Face::North, 15), (Face::South, 15)]));
        assert_eq!(both.power[Face::East.index()], 15);
        assert!(both.active[Face::East.index()], "the output face is live");
        assert!(both.active[Face::North.index()] && both.active[Face::South.index()]);

        let analog = circuit.evaluate(signals(&[(Face::North, 15), (Face::South, 5)]));
        assert_eq!(
            analog.power[Face::East.index()],
            15,
            "greatest input, as the guide says"
        );
    }

    /// A face with no port is never reported live, whatever signal arrives there.
    #[test]
    fn a_face_without_a_port_is_never_live() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("distinct faces");
        let live = circuit.evaluate(signals(&[(Face::West, 15), (Face::East, 15)]));
        assert_eq!(live.active, [false; 6]);
        assert_eq!(live.power, [0; 6]);
    }

    /// Components tick in dependency order, not in storage order: an IO port
    /// feeding a gate must be evaluated before the gate reads it.
    #[test]
    fn evaluation_ticks_a_component_before_its_dependents() {
        // Same circuit, built backwards on purpose (gate before its ports).
        let mut circuit = Circuit::new();
        circuit.push_component(Component::new(
            9,
            ComponentKind::Io(IoConfig {
                input: false,
                face: Face::East,
                signal_strength: 0,
                ..IoConfig::default()
            }),
        ));
        circuit.push_component(Component::new(
            5,
            ComponentKind::Gate(Gate::new(GateKind::And, 2)),
        ));
        for (slot, face) in [(7, Face::North), (6, Face::South)] {
            circuit.push_component(Component::new(
                slot,
                ComponentKind::Io(IoConfig {
                    face,
                    ..IoConfig::default()
                }),
            ));
        }
        circuit.push_wire(Wire {
            output: Port { slot: 7, index: 0 },
            input: Port { slot: 5, index: 0 },
        });
        circuit.push_wire(Wire {
            output: Port { slot: 6, index: 0 },
            input: Port { slot: 5, index: 1 },
        });
        circuit.push_wire(Wire {
            output: Port { slot: 5, index: 0 },
            input: Port { slot: 9, index: 0 },
        });
        let expected: Vec<usize> = [6, 7, 5, 9]
            .into_iter()
            .map(|slot| slot_index(&circuit, slot))
            .collect();
        assert_eq!(circuit.order(), expected);
        let live = circuit.evaluate(signals(&[(Face::North, 15), (Face::South, 15)]));
        assert_eq!(live.power[Face::East.index()], 15);
    }

    /// Evaluating twice with the same inputs gives the same answer: the stored
    /// component outputs are a cache, not hidden state.
    #[test]
    fn evaluation_is_idempotent() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("distinct faces");
        let both = signals(&[(Face::North, 15), (Face::South, 15)]);
        let first = circuit.evaluate(both);
        let second = circuit.evaluate(both);
        assert_eq!(first, second);
        let off = circuit.evaluate([0; 6]);
        assert_eq!(off.power, [0; 6]);
    }

    /// The slice's circuit is exactly the guide's own AND scene: two input
    /// ports, the gate, one output port, three wires.
    #[test]
    fn the_slice_circuit_matches_the_guide_scene() {
        let circuit = Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("distinct faces");
        assert_eq!(circuit.components().len(), 4);
        assert_eq!(circuit.wires().len(), 3);
        let kinds: Vec<&str> = circuit
            .components()
            .iter()
            .map(|component| match &component.kind {
                ComponentKind::Io(_) => "io",
                ComponentKind::Gate(gate) => gate.kind.name(),
                ComponentKind::Latch => "latch",
                ComponentKind::TFlipFlop => "tff",
                ComponentKind::PulseThrottler(_) => "throttle",
                ComponentKind::Sequencer(_) => "sequencer",
                ComponentKind::Battery(_) => "battery",
                ComponentKind::Reader(_) => "reader",
                ComponentKind::Tag(_) => "tag",
                ComponentKind::Calculator(_) => "calculator",
                ComponentKind::Comparator(_) => "comparator",
                ComponentKind::Selector(_) => "selector",
                ComponentKind::Randomizer(_) => "randomizer",
            })
            .collect();
        assert_eq!(kinds, ["io", "io", "and", "io"]);
        assert!(!circuit.is_empty());
        assert!(Circuit::new().is_empty());
    }

    /// The command surface replaces upstream's circuit-board GUI: it configures
    /// the microchip at a position, or reports it.
    #[test]
    fn the_command_parses_the_slice_surface() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 and north south east"),
            Ok(Command::Configure {
                pos: [0, 64, 0],
                gate: GateKind::And,
                inputs: vec![Face::North, Face::South],
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("/lbr circuit -3 70 12 status"),
            Ok(Command::Status { pos: [-3, 70, 12] })
        );
        assert_eq!(
            parse_command("lbr circuit 1 2 3 clear"),
            Ok(Command::Clear { pos: [1, 2, 3] })
        );
        assert_eq!(parse_command("lbr help"), Ok(Command::Help));
        assert_eq!(
            parse_command("other circuit 0 64 0 status"),
            Ok(Command::Unknown)
        );
    }

    /// Every wrong input combination is refused with a message, not accepted.
    #[test]
    fn the_command_refuses_bad_input() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 and north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 and north south sideways"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 and north"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 and north south"),
            Err(CommandError::WrongInputCount {
                gate: GateKind::And,
                got: 1,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 flip north south east"),
            Err(CommandError::UnknownAction("flip".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit zero 64 0 status"),
            Err(CommandError::BadCoordinate("zero".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 status extra"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(parse_command("lbr"), Err(CommandError::WrongArity));
    }

    /// Every face name the guide lists is accepted, and only those.
    #[test]
    fn face_names_match_the_guide() {
        for (name, face) in [
            ("down", Face::Down),
            ("up", Face::Up),
            ("north", Face::North),
            ("south", Face::South),
            ("west", Face::West),
            ("east", Face::East),
        ] {
            assert_eq!(Face::parse(name), Some(face));
            assert_eq!(face.name(), name);
        }
        assert_eq!(Face::parse("Sideways"), None);
        assert_eq!(Face::parse(""), None);
        assert_eq!(Face::North.opposite(), Face::South);
        assert_eq!(Face::Up.opposite(), Face::Down);
        assert_eq!(Face::East.opposite(), Face::West);
    }

    /// `with_and_gate` refuses a layout whose faces collide, with the face named.
    #[test]
    fn a_circuit_cannot_put_two_ports_on_one_face() {
        assert_eq!(
            Circuit::with_gate(GateKind::And, &[Face::North, Face::North], Face::East),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::South),
            Err(CommandError::DuplicateFace(Face::South))
        );
    }

    /// A wire whose source output is zero leaves the input port at zero, and a
    /// second wire into one port only wins when the first carries nothing
    /// (`Microchip.tickLogic`: the first wire with a signal above zero).
    #[test]
    fn a_zero_signal_wire_does_not_block_a_later_one() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("distinct faces");
        // A third input port on the west face wired to the gate's port 0, after
        // the north port's wire. North is dark, so the west wire supplies it.
        circuit.push_component(Component::new(
            8,
            ComponentKind::Io(IoConfig {
                face: Face::West,
                ..IoConfig::default()
            }),
        ));
        circuit.push_wire(Wire {
            output: Port { slot: 8, index: 0 },
            input: Port { slot: 2, index: 0 },
        });
        let live = circuit.evaluate(signals(&[(Face::South, 15), (Face::West, 15)]));
        assert_eq!(
            live.power[Face::East.index()],
            15,
            "the west wire supplies the gate when north is dark"
        );
    }

    /// The guide's RS NOR truth table (`logic/rs_nor_latch.md`, read from a
    /// cleared latch): 0,0 -> 0; 0,1 -> 0; 1,0 -> 1; 1,1 -> 0.
    #[test]
    fn rs_nor_latch_truth_table_matches_the_guide() {
        for (set, reset, want) in [(0, 0, 0), (0, 1, 0), (1, 0, 1), (1, 1, 0)] {
            assert_eq!(
                latch_output(set, reset, 0),
                want,
                "latch(set {set}, reset {reset}) from off should be {want}"
            );
        }
    }

    /// It remembers: with both inputs off it keeps its state and its analog
    /// strength; a set stores the set input's value; a reset wins over a set.
    #[test]
    fn rs_nor_latch_holds_and_set_is_analog() {
        assert_eq!(latch_output(0, 0, 15), 15, "held on stays on");
        assert_eq!(latch_output(0, 0, 7), 7, "held analog stays 7");
        assert_eq!(latch_output(5, 0, 15), 5, "a set stores its own strength");
        assert_eq!(latch_output(0, 15, 15), 0, "a reset clears it");
        assert_eq!(latch_output(15, 15, 15), 0, "both inputs on is off");
    }

    /// The RS NOR latch on a real board: a set is stored across evaluations and
    /// a reset clears it (the board is evaluated with no input in between, so a
    /// combinational component would read 0).
    #[test]
    fn a_latch_circuit_remembers_across_evaluations() {
        let mut circuit =
            Circuit::with_latch(Face::North, Face::South, Face::East).expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let set = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(set.power[Face::East.index()], 5, "the set value is stored");
        let held = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(held.power[Face::East.index()], 5, "no input holds it");
        let reset = circuit.evaluate(signals(&[(Face::South, 15)]));
        assert_eq!(reset.power[Face::East.index()], 0, "a reset clears it");
        let held = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(
            held.power[Face::East.index()],
            0,
            "it holds the cleared state"
        );
    }

    /// `/lbr circuit <pos> latch <set> <reset> <output>` and its refusals.
    #[test]
    fn the_command_parses_the_latch() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 latch north south east"),
            Ok(Command::ConfigureLatch {
                pos: [0, 64, 0],
                set: Face::North,
                reset: Face::South,
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 latch north east"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 latch north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
    }

    /// The T flip-flop toggles on a rising edge only: an ON output turns off,
    /// an OFF output stores the input's own strength (the guide's analog note:
    /// "an output signal value equal to the input signal value that set it to
    /// ON"), and a held input never retriggers (`TFlipFlop.processTickInternal`).
    #[test]
    fn t_flip_flop_toggles_on_a_rising_edge_only() {
        assert_eq!(
            t_flip_flop(15, false, 0),
            (15, true),
            "the first ON input turns it on at 15"
        );
        assert_eq!(
            t_flip_flop(15, false, 15),
            (0, true),
            "a rising edge toggles an ON output off"
        );
        assert_eq!(
            t_flip_flop(15, true, 15),
            (15, true),
            "a held input does not retrigger (the memory is the level)"
        );
        assert_eq!(
            t_flip_flop(0, true, 15),
            (15, false),
            "with the input off it holds what it had"
        );
        assert_eq!(
            t_flip_flop(0, false, 15),
            (15, false),
            "held across ticks with no input"
        );
        assert_eq!(
            t_flip_flop(7, false, 0),
            (7, true),
            "the stored value is the input's own analog strength"
        );
        assert_eq!(
            t_flip_flop(5, true, 7),
            (7, true),
            "a weaker held input does not change the stored value"
        );
    }

    /// The T flip-flop on a real board: each rising edge toggles the output and
    /// the state is remembered between evaluations (the board is evaluated with
    /// no input in between, so a combinational component would read 0).
    #[test]
    fn a_t_flip_flop_circuit_toggles_across_evaluations() {
        let mut circuit =
            Circuit::with_t_flip_flop(Face::North, Face::East).expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let first = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(
            first.power[Face::East.index()],
            5,
            "the first edge stores 5"
        );
        let held = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(held.power[Face::East.index()], 5, "no input holds it");
        let second = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(
            second.power[Face::East.index()],
            0,
            "the second edge toggles it off"
        );
        let held = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(held.power[Face::East.index()], 0, "it holds the off state");
        let third = circuit.evaluate(signals(&[(Face::North, 9)]));
        assert_eq!(
            third.power[Face::East.index()],
            9,
            "a later edge stores its own strength"
        );
    }

    /// `/lbr circuit <pos> tff <input> <output>` and its refusals.
    #[test]
    fn the_command_parses_the_t_flip_flop() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tff north east"),
            Ok(Command::ConfigureTFlipFlop {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tff north"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tff north north"),
            Err(CommandError::DuplicateFace(Face::North))
        );
    }

    /// The pulse throttler's own window: a rising edge starts a pulse of exactly
    /// `duration` ticks, then it stops while the input stays on
    /// (`PulseThrottler.processTickInternal`, guide `logic/pulse_throttler.md`).
    #[test]
    fn pulse_throttler_runs_its_window_then_stops() {
        let config = PulseThrottler {
            duration: 3,
            signal_strength: 0,
        };
        let (output, last_input, processed, stored) = pulse_throttler(15, false, 0, 0, config);
        assert_eq!(
            (output, last_input, processed, stored),
            (15, true, 1, 15),
            "the rising edge starts the pulse"
        );
        let (output, last_input, processed, stored) =
            pulse_throttler(15, last_input, processed, stored, config);
        assert_eq!((output, processed), (15, 2), "second tick of the window");
        let (output, last_input, processed, stored) =
            pulse_throttler(15, last_input, processed, stored, config);
        assert_eq!((output, processed), (15, 3), "third tick of the window");
        let (output, last_input, processed, _) =
            pulse_throttler(15, last_input, processed, stored, config);
        assert_eq!(
            (output, processed),
            (0, 0),
            "the window ended after exactly 3 ticks, with the input still on"
        );
        let (output, _, _, _) = pulse_throttler(15, last_input, processed, 0, config);
        assert_eq!(output, 0, "a held input never retriggers");
    }

    /// A new rising edge restarts the pulse after the window, and the input's
    /// fall clears the edge memory.
    #[test]
    fn pulse_throttler_restarts_on_a_new_rising_edge() {
        let config = PulseThrottler {
            duration: 2,
            signal_strength: 0,
        };
        let (_, li, pr, st) = pulse_throttler(15, false, 0, 0, config);
        let (_, li, pr, st) = pulse_throttler(15, li, pr, st, config);
        let (out, li, pr, st) = pulse_throttler(15, li, pr, st, config);
        assert_eq!(out, 0, "the window ended");
        let (out, li, _, _) = pulse_throttler(0, li, pr, st, config);
        assert_eq!((out, li), (0, false), "the input fell");
        let (out, _, processed, _) = pulse_throttler(15, false, 0, 0, config);
        assert_eq!(
            (out, processed),
            (15, 1),
            "the new rising edge restarts the window"
        );
    }

    /// The pulse carries the input's stored analog strength, or the configured
    /// constant (`PulseThrottlerConfig.signalStrength`, guide: "equal to the
    /// input signal value by default... always be that constant value").
    #[test]
    fn pulse_throttler_outputs_the_stored_or_configured_strength() {
        let pass = PulseThrottler {
            duration: 10,
            signal_strength: 0,
        };
        let (out, ..) = pulse_throttler(7, false, 0, 0, pass);
        assert_eq!(out, 7, "no configured strength: the input's analog value");
        let constant = PulseThrottler {
            duration: 10,
            signal_strength: 9,
        };
        let (out, ..) = pulse_throttler(7, false, 0, 0, constant);
        assert_eq!(out, 9, "a configured strength is constant");
    }

    /// `duration = 0` passes the input through with no window at all.
    #[test]
    fn pulse_throttler_with_no_duration_passes_through() {
        let config = PulseThrottler {
            duration: 0,
            signal_strength: 0,
        };
        let (out, last_input, processed, _) = pulse_throttler(9, false, 0, 0, config);
        assert_eq!((out, processed), (9, 0), "duration 0: the input passes");
        let (out, _, _, _) = pulse_throttler(0, last_input, 0, 9, config);
        assert_eq!(out, 0, "and it follows the input down");
    }

    /// `/lbr circuit <pos> throttle <input> <output> [duration] [strength]` and
    /// its refusals.
    #[test]
    fn the_command_parses_the_throttle() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 throttle north east"),
            Ok(Command::ConfigurePulseThrottler {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
                throttler: PulseThrottler::DEFAULT,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 throttle north east 20 9"),
            Ok(Command::ConfigurePulseThrottler {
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
            parse_command("lbr circuit 0 64 0 throttle north east ten"),
            Err(CommandError::BadDuration("ten".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 throttle north east 5 16"),
            Err(CommandError::BadStrength("16".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 throttle north north"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 throttle north"),
            Err(CommandError::WrongArity)
        );
    }

    /// The pulse throttler on a real board: a held input starts one window and
    /// the output goes dark while the input stays on; the board remembers the
    /// counter between evaluations.
    #[test]
    fn a_pulse_throttler_circuit_runs_one_window_per_edge() {
        let mut circuit = Circuit::with_pulse_throttler(
            Face::North,
            Face::East,
            PulseThrottler {
                duration: 2,
                signal_strength: 0,
            },
        )
        .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let first = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(first.power[Face::East.index()], 5, "the edge starts it");
        let second = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(
            second.power[Face::East.index()],
            5,
            "the window's second tick"
        );
        let third = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(
            third.power[Face::East.index()],
            0,
            "the window ended while the input is still on"
        );
        let fourth = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(fourth.power[Face::East.index()], 0, "no retrigger");
        let _ = circuit.evaluate([0; FACE_COUNT]);
        let restarted = circuit.evaluate(signals(&[(Face::North, 5)]));
        assert_eq!(
            restarted.power[Face::East.index()],
            5,
            "a new edge restarts it"
        );
    }

    /// The sequencer's counter runs to the delay: a brief ON input starts it and
    /// it keeps counting with the input gone (weak mode), staying dark until the
    /// delay and turning ON once the counter has reached it.
    #[test]
    fn sequencer_weak_mode_counts_to_the_delay_after_a_brief_pulse() {
        let config = Sequencer {
            delay: 10,
            ..Sequencer::DEFAULT
        };
        let (out, mut processed, mut last) = sequencer(15, 0, 0, 0, config);
        assert_eq!((out, processed, last), (0, 1, 15), "the pulse starts it");
        for tick in 2..=10 {
            let (out, p, l) = sequencer(0, 0, processed, last, config);
            assert_eq!(out, 0, "still dark at tick {tick} (counter {p})");
            assert_eq!(p, tick, "weak mode keeps counting without the input");
            processed = p;
            last = l;
        }
        let (out, processed, last) = sequencer(0, 0, processed, last, config);
        assert_eq!(out, 15, "ON once the counter has reached the delay");
        assert!(processed > 10, "no auto reset: it stays at the delay");
        let (out, ..) = sequencer(0, 0, processed, last, config);
        assert_eq!(out, 15, "it holds ON while the input is gone");
    }

    /// Strong mode counts down while the input is gone: a half-filled counter
    /// returns to zero and never turns the output on.
    #[test]
    fn sequencer_strong_mode_counts_down_without_the_input() {
        let config = Sequencer {
            mode: SequencerMode::Strong,
            delay: 10,
            ..Sequencer::DEFAULT
        };
        let mut state = (0u8, 0u32, 0u8);
        for _ in 0..4 {
            state = sequencer(15, 0, state.1, state.2, config);
        }
        assert_eq!(state.1, 4, "four ticks of input");
        for _ in 0..4 {
            state = sequencer(0, 0, state.1, state.2, config);
            assert_eq!(state.0, 0, "never reaches the delay");
        }
        assert_eq!(state.1, 0, "the counter went back to zero");
    }

    /// Counter mode only counts up on the input: separate pulses accumulate and
    /// an absent input neither adds nor subtracts.
    #[test]
    fn sequencer_counter_mode_keeps_its_count_across_pulses() {
        let config = Sequencer {
            mode: SequencerMode::Counter,
            delay: 10,
            ..Sequencer::DEFAULT
        };
        let mut state = (0u8, 0u32, 0u8);
        for _ in 0..2 {
            state = sequencer(15, 0, state.1, state.2, config);
        }
        assert_eq!(state.1, 2, "two ticks of the first pulse");
        for _ in 0..3 {
            state = sequencer(0, 0, state.1, state.2, config);
        }
        assert_eq!(state.1, 2, "counter mode holds while the input is gone");
        for _ in 0..2 {
            state = sequencer(15, 0, state.1, state.2, config);
        }
        assert_eq!(state.1, 4, "a second pulse adds to the same counter");
    }

    /// Auto reset: the tick that reaches the delay outputs ON, then the counter
    /// returns to zero, so the output is a one-tick pulse even while the input
    /// is held.
    #[test]
    fn sequencer_auto_reset_outputs_one_tick_and_returns_to_zero() {
        let config = Sequencer {
            delay: 3,
            auto_reset: true,
            ..Sequencer::DEFAULT
        };
        let mut state = (0u8, 0u32, 0u8);
        let mut outputs = Vec::new();
        for _ in 0..8 {
            state = sequencer(15, 0, state.1, state.2, config);
            outputs.push(state.0);
        }
        assert_eq!(outputs, [0, 0, 0, 15, 0, 0, 15, 0], "one ON tick per delay");
        assert!(state.1 < 3, "the counter was reset: {}", state.1);
    }

    /// The reset port clears the counter: with it ON nothing counts and the
    /// output goes dark.
    #[test]
    fn sequencer_reset_port_clears_the_counter() {
        let config = Sequencer {
            reset_port: true,
            delay: 10,
            ..Sequencer::DEFAULT
        };
        let mut state = (0u8, 0u32, 0u8);
        for _ in 0..4 {
            state = sequencer(15, 0, state.1, state.2, config);
        }
        assert_eq!(state.1, 4);
        state = sequencer(15, 15, state.1, state.2, config);
        assert_eq!((state.0, state.1), (0, 0), "the reset clears the counter");
        state = sequencer(15, 15, state.1, state.2, config);
        assert_eq!(state.1, 0, "while reset is ON it does not count");
    }

    /// The output carries the strength of the ON input that completed the
    /// count, not a fixed 15 (the guide's analog note).
    #[test]
    fn sequencer_outputs_the_strength_of_the_input_that_completed_it() {
        let config = Sequencer {
            delay: 2,
            ..Sequencer::DEFAULT
        };
        let mut state = (0u8, 0u32, 0u8);
        state = sequencer(7, 0, state.1, state.2, config);
        state = sequencer(0, 0, state.1, state.2, config);
        assert_eq!(state.0, 0, "not yet");
        state = sequencer(0, 0, state.1, state.2, config);
        assert_eq!(state.0, 7, "the stored analog input is the output");
    }

    /// The sequencer on a real board: the counter and its output are saved
    /// between evaluations, so a pulse completes with the input gone.
    #[test]
    fn a_sequencer_circuit_counts_across_evaluations() {
        let mut circuit = Circuit::with_sequencer(
            Face::North,
            None,
            Face::East,
            Sequencer {
                delay: 3,
                ..Sequencer::DEFAULT
            },
        )
        .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let first = circuit.evaluate(signals(&[(Face::North, 15)]));
        assert_eq!(first.power[Face::East.index()], 0);
        let second = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(second.power[Face::East.index()], 0);
        let third = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(third.power[Face::East.index()], 0);
        let fourth = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(
            fourth.power[Face::East.index()],
            15,
            "the pulse completed after the delay with the input gone"
        );
        let fifth = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(fifth.power[Face::East.index()], 15, "and it holds ON");
    }

    /// `/lbr circuit <pos> sequencer <input> <output> [delay] [mode] [on|off]
    /// [reset-face]` and its refusals.
    #[test]
    fn the_command_parses_the_sequencer() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north east"),
            Ok(Command::ConfigureSequencer {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
                reset: None,
                sequencer: Sequencer::DEFAULT,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north east 10 strong on south"),
            Ok(Command::ConfigureSequencer {
                pos: [0, 64, 0],
                input: Face::North,
                output: Face::East,
                reset: Some(Face::South),
                sequencer: Sequencer {
                    mode: SequencerMode::Strong,
                    delay: 10,
                    auto_reset: true,
                    reset_port: true,
                },
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north east ten"),
            Err(CommandError::BadDuration("ten".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north east 5 sideways"),
            Err(CommandError::UnknownMode("sideways".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north east 5 weak maybe"),
            Err(CommandError::UnknownSwitch("maybe".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north north"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 sequencer north"),
            Err(CommandError::WrongArity)
        );
    }

    /// The battery's output is exactly its configured strength, at the ends,
    /// at the default and at the codec's clamp (`LogicBattery.outputInternal`).
    #[test]
    fn battery_outputs_its_configured_strength() {
        assert_eq!(
            battery_output(Battery::DEFAULT),
            1,
            "the jar's default is 1"
        );
        assert_eq!(
            battery_output(Battery::new(0)),
            0,
            "zero is a legal dark battery"
        );
        assert_eq!(
            battery_output(Battery::new(9)),
            9,
            "the configured strength"
        );
        assert_eq!(battery_output(Battery::new(15)), 15, "the strongest");
        assert_eq!(
            Battery::new(16).signal_strength,
            15,
            "the codec's range clamps"
        );
    }

    /// The battery board: no input port, one output port, and the output port
    /// carries the battery's strength whatever arrives on the other faces.
    #[test]
    fn a_battery_circuit_emits_on_its_output_face() {
        let mut circuit = Circuit::with_battery(Face::East, Battery::new(9));
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(
            live.power[Face::East.index()],
            9,
            "the output port carries the battery's strength"
        );
        let fed = circuit.evaluate(signals(&[(Face::North, 15)]));
        assert_eq!(
            fed.power[Face::East.index()],
            9,
            "a battery has no input: a face signal changes nothing"
        );
        let mut lower = Circuit::with_battery(Face::East, Battery::new(3));
        lower
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        assert_eq!(lower.evaluate([0; FACE_COUNT]).power[Face::East.index()], 3);
    }

    /// `/lbr circuit <pos> battery <output> [strength]` and its refusals.
    #[test]
    fn the_command_parses_the_battery() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery east"),
            Ok(Command::ConfigureBattery {
                pos: [0, 64, 0],
                output: Face::East,
                battery: Battery::DEFAULT,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery east 9"),
            Ok(Command::ConfigureBattery {
                pos: [0, 64, 0],
                output: Face::East,
                battery: Battery::new(9),
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery east 16"),
            Err(CommandError::BadStrength("16".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery east 9 2"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 battery sideways"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
    }

    /// A per-face signal array from `(face, strength)` pairs, in ordinal order.
    fn signals(pairs: &[(Face, u8)]) -> [u8; FACE_COUNT] {
        let mut inputs = [0u8; FACE_COUNT];
        for (face, strength) in pairs {
            inputs[face.index()] = *strength;
        }
        inputs
    }

    /// What one chip emits, as the bus takes it: `(label, signal)` pairs.
    fn emitted(pairs: &[(&str, u8)]) -> BTreeMap<String, u8> {
        pairs
            .iter()
            .map(|(label, signal)| ((*label).to_owned(), *signal))
            .collect()
    }

    /// The world reads of one evaluation with a tag bus and nothing else.
    fn world_with_tags(tags: &TagReads) -> WorldReads {
        WorldReads {
            tags: tags.clone(),
            ..WorldReads::default()
        }
    }

    /// A chest's read: 27 slots, the given `(count, max_stack)` stacks in the
    /// first slots and the rest empty.
    fn chest(stacks: &[(u32, u32)]) -> ContainerRead {
        let mut slots: Vec<SlotFill> = stacks
            .iter()
            .map(|&(count, max_stack)| SlotFill { count, max_stack })
            .collect();
        slots.resize(
            27,
            SlotFill {
                count: 0,
                max_stack: 1,
            },
        );
        ContainerRead { slots }
    }

    /// A world with `container` beside the given face.
    fn world_with(face: Face, container: ContainerRead) -> WorldReads {
        let mut world = WorldReads::default();
        world.containers[face.index()] = Some(container);
        world
    }

    /// The container's own arithmetic, as the jar and vanilla compute it
    /// (`LogicReader.processTickInternal`, `getRedstoneSignalFromContainer`).
    #[test]
    fn a_container_reads_its_fill_and_comparator_signal() {
        assert_eq!(chest(&[]).total_items(), 0);
        assert_eq!(chest(&[]).comparator_signal(), 0, "an empty chest is dark");
        assert_eq!(
            chest(&[(1, 64)]).comparator_signal(),
            1,
            "one diamond in a chest is exactly 1"
        );
        assert_eq!(chest(&[(1, 64)]).total_items(), 1);
        let half: Vec<(u32, u32)> = vec![(64, 64); 13];
        let mut half = half;
        half.push((32, 64));
        assert_eq!(
            chest(&half).comparator_signal(),
            8,
            "half a chest is 8, the vanilla formula"
        );
        assert!(
            (chest(&[(1, 64)]).fill_fraction() - 1.0 / 64.0 / 27.0).abs() < 1e-12,
            "one item in one of 27 slots is a 27th of a 64th of the chest"
        );
        assert_eq!(chest(&[]).fill_fraction(), 0.0);
    }

    /// Comparator mode yields the read signal when it meets the comparison,
    /// else 0; item mode yields 1 when the container's fullness meets the fill
    /// threshold, else 0 (`LogicReader.processTickInternal`).
    #[test]
    fn reader_outputs_its_configured_reading() {
        let full_diamond = chest(&[(1, 64)]);
        let comparator = Reader {
            mode: ReaderMode::Comparator,
            signal_threshold: 1,
            ..Reader::DEFAULT
        };
        assert_eq!(
            reader_output(comparator, Some(&full_diamond), 0),
            1,
            "the chest's comparator signal passes"
        );
        assert_eq!(
            reader_output(
                Reader {
                    signal_threshold: 2,
                    ..comparator
                },
                Some(&full_diamond),
                0
            ),
            0,
            "below the signal threshold"
        );
        assert_eq!(
            reader_output(
                Reader {
                    comparison: Comparison::LessThanOrEqual,
                    signal_threshold: 1,
                    ..comparator
                },
                Some(&full_diamond),
                0
            ),
            1,
            "at most 1 includes 1"
        );
        assert_eq!(
            reader_output(comparator, None, 7),
            7,
            "with no container the weak face signal is the analog read"
        );
        let item = Reader::DEFAULT;
        assert_eq!(
            reader_output(item, Some(&full_diamond), 0),
            0,
            "one diamond is nowhere near 50%"
        );
        let half: Vec<(u32, u32)> = vec![(64, 64); 14];
        assert_eq!(
            reader_output(item, Some(&chest(&half)), 0),
            1,
            "14 filled slots of 27 is over 50%"
        );
        assert_eq!(
            reader_output(
                Reader {
                    fill_threshold: FillThreshold::Number(1),
                    ..item
                },
                Some(&full_diamond),
                0
            ),
            1,
            "a count threshold counts the items"
        );
        assert_eq!(reader_output(item, None, 15), 0, "no container, no fill");
    }

    /// The reader board: no input port, one output port, and the output port
    /// carries the reader's value, not the faces' signals.
    #[test]
    fn a_reader_circuit_reads_its_container_face() {
        let circuit = Circuit::with_reader(
            Face::West,
            Face::East,
            Reader {
                fill_threshold: FillThreshold::Number(1),
                ..Reader::DEFAULT
            },
        )
        .expect("distinct faces");
        assert_eq!(circuit.components().len(), 2);
        assert_eq!(circuit.wires().len(), 1);
        assert_eq!(
            circuit.components()[0].kind.input_ports(),
            0,
            "a reader has no input port"
        );
        let mut circuit = circuit;
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let mut comparator = Circuit::with_reader(
            Face::West,
            Face::East,
            Reader {
                mode: ReaderMode::Comparator,
                ..Reader::DEFAULT
            },
        )
        .expect("distinct faces");
        comparator
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let empty = comparator.evaluate_with([0; FACE_COUNT], &world_with(Face::West, chest(&[])));
        assert_eq!(empty.power[Face::East.index()], 0, "an empty chest reads 0");
        let one =
            comparator.evaluate_with([0; FACE_COUNT], &world_with(Face::West, chest(&[(1, 64)])));
        assert_eq!(
            one.power[Face::East.index()],
            1,
            "one diamond reads exactly 1"
        );
        let signal_ignored = comparator.evaluate_with(
            signals(&[(Face::West, 15)]),
            &world_with(Face::West, chest(&[(1, 64)])),
        );
        assert_eq!(
            signal_ignored.power[Face::East.index()],
            1,
            "the container read wins over the face signal"
        );
        let no_container =
            comparator.evaluate_with(signals(&[(Face::West, 9)]), &WorldReads::default());
        assert_eq!(
            no_container.power[Face::East.index()],
            9,
            "with no container the weak face signal passes"
        );
        let item =
            circuit.evaluate_with([0; FACE_COUNT], &world_with(Face::West, chest(&[(64, 64)])));
        assert_eq!(
            item.power[Face::East.index()],
            1,
            "item mode reads the fill"
        );
        let empty_item =
            circuit.evaluate_with([0; FACE_COUNT], &world_with(Face::West, chest(&[])));
        assert_eq!(
            empty_item.power[Face::East.index()],
            0,
            "an empty chest has no items"
        );
    }

    /// `/lbr circuit <pos> reader <direction> <output> [mode] [threshold]
    /// [comparison]` and its refusals.
    #[test]
    fn the_command_parses_the_reader() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east comparator"),
            Ok(Command::ConfigureReader {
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
            parse_command("lbr circuit 0 64 0 reader west east item 25% <="),
            Ok(Command::ConfigureReader {
                pos: [0, 64, 0],
                direction: Face::West,
                output: Face::East,
                reader: Reader {
                    direction: Face::West,
                    mode: ReaderMode::Item,
                    fill_threshold: FillThreshold::Percentage(2_500),
                    comparison: Comparison::LessThanOrEqual,
                    ..Reader::DEFAULT
                },
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east comparator 5"),
            Ok(Command::ConfigureReader {
                pos: [0, 64, 0],
                direction: Face::West,
                output: Face::East,
                reader: Reader {
                    direction: Face::West,
                    mode: ReaderMode::Comparator,
                    signal_threshold: 5,
                    ..Reader::DEFAULT
                },
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west west"),
            Err(CommandError::DuplicateFace(Face::West))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader sideways east"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east fluid"),
            Err(CommandError::UnknownReaderMode("fluid".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east item lots"),
            Err(CommandError::BadThreshold("lots".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east comparator 0"),
            Err(CommandError::BadThreshold("0".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east item 5% maybe"),
            Err(CommandError::UnknownComparison("maybe".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 reader west east item 5% >= 1"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            FillThreshold::parse("50%").map(FillThreshold::text),
            Some("50%".to_owned())
        );
        assert_eq!(
            FillThreshold::parse("12.34%").map(FillThreshold::text),
            Some("12.34%".to_owned())
        );
        assert_eq!(
            FillThreshold::parse("200%"),
            Some(FillThreshold::Percentage(10_000))
        );
    }

    fn gate_output(kind: GateKind, inputs: &[u8]) -> u8 {
        let gate = Gate::new(kind, inputs.len() as u8);
        evaluate_gate(&gate, inputs)
    }

    /// A sensor yields the strongest ON emitter signal once its threshold is
    /// met (`MicrochipTagSection.getSignal`: the count gates, the maximum is
    /// the value).
    #[test]
    fn tag_sensor_yields_the_strongest_signal_once_the_threshold_is_met() {
        let mut table: TagTable<u32> = TagTable::empty();
        assert_eq!(table.reads().sense("red", 1), 0, "an empty bus is dark");
        table.publish(1, &emitted(&[("red", 9)]));
        assert_eq!(table.reads().sense("red", 1), 9);
        assert_eq!(table.reads().sense("red", 2), 0, "one emitter is below 2");
        assert_eq!(table.reads().sense("blue", 1), 0, "labels do not match");
        table.publish(2, &emitted(&[("red", 5)]));
        assert_eq!(table.reads().sense("red", 2), 9, "the strongest of the two");
        assert_eq!(table.reads().sense("red", 3), 0);
        table.forget(1);
        assert_eq!(table.reads().sense("red", 2), 0, "one less drops the count");
        assert_eq!(table.reads().sense("red", 1), 5);
        table.publish(2, &emitted(&[]));
        assert!(table.is_empty(), "a chip that stopped leaves no ticket");
    }

    /// An emitter's output is its input; a sensor's is what it senses, whatever
    /// arrives on its (missing) input (`LogicTag.processTickInternal`).
    #[test]
    fn tag_output_is_the_input_for_an_emitter_and_the_sensed_value_for_a_sensor() {
        let mut table: TagTable<u32> = TagTable::empty();
        table.publish(1, &emitted(&[("red", 7)]));
        let reads = table.reads();
        let emitter = TagConfig {
            mode: TagMode::Emitter,
            label: "red".to_owned(),
            ..TagConfig::DEFAULT
        };
        let sensor = TagConfig {
            mode: TagMode::Sensor,
            label: "red".to_owned(),
            ..TagConfig::DEFAULT
        };
        assert_eq!(tag_output(&emitter, 3, &reads), 3, "an emitter passes it");
        assert_eq!(tag_output(&emitter, 0, &reads), 0);
        assert_eq!(
            tag_output(&sensor, 15, &reads),
            7,
            "a sensor ignores its wired input"
        );
        assert_eq!(
            tag_output(
                &TagConfig {
                    threshold: 2,
                    ..sensor
                },
                15,
                &reads
            ),
            0,
            "a threshold of 2 with one emitter is dark"
        );
    }

    /// The tag board: the command wires each emitter to its input port and the
    /// sensor to the output port; the sensor reads the emitters on its label a
    /// tick later, because the bus is published after the evaluation.
    #[test]
    fn a_tag_circuit_wires_emitters_and_a_sensor() {
        let mut circuit =
            Circuit::with_tag("red", &[Face::North], Face::East, 1).expect("distinct faces");
        assert_eq!(
            circuit.components().len(),
            4,
            "one input port, the emitter, the sensor and the output port"
        );
        assert_eq!(circuit.wires().len(), 2);
        let ports: Vec<u8> = circuit
            .components()
            .iter()
            .filter(|component| matches!(&component.kind, ComponentKind::Tag(_)))
            .map(|component| component.kind.input_ports())
            .collect();
        assert_eq!(
            ports,
            [1, 0],
            "the emitter takes one input, the sensor none"
        );
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let mut table: TagTable<[i32; 3]> = TagTable::empty();
        let dark = circuit.evaluate_with(
            signals(&[(Face::North, 9)]),
            &world_with_tags(&table.reads()),
        );
        assert_eq!(dark.power[Face::East.index()], 0, "nothing is emitted yet");
        table.publish([0, 64, 0], &circuit.tag_emissions());
        let lit = circuit.evaluate_with(
            signals(&[(Face::North, 9)]),
            &world_with_tags(&table.reads()),
        );
        assert_eq!(
            lit.power[Face::East.index()],
            9,
            "the sensor reads the emitter's own strength"
        );
        let _ = circuit.evaluate([0; FACE_COUNT]);
        table.publish([0, 64, 0], &circuit.tag_emissions());
        let off = circuit.evaluate_with([0; FACE_COUNT], &world_with_tags(&table.reads()));
        assert_eq!(
            off.power[Face::East.index()],
            0,
            "the input gone, the emitter stops and the sensor is dark"
        );
        assert!(
            circuit.tag_emissions().is_empty(),
            "an OFF emitter sends nothing"
        );
    }

    /// `/lbr circuit <pos> tag <label> <emitter…> <sensor> [threshold]` and its
    /// refusals.
    #[test]
    fn the_command_parses_the_tag() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red north east"),
            Ok(Command::ConfigureTag {
                pos: [0, 64, 0],
                label: "red".to_owned(),
                emitters: vec![Face::North],
                sensor: Face::East,
                threshold: 1,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag something north south east 2"),
            Ok(Command::ConfigureTag {
                pos: [0, 64, 0],
                label: "something".to_owned(),
                emitters: vec![Face::North, Face::South],
                sensor: Face::East,
                threshold: 2,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red north"),
            Err(CommandError::WrongArity),
            "a sensor face is required"
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red north north"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red north east 0"),
            Err(CommandError::BadTagThreshold("0".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red north east 101"),
            Err(CommandError::BadTagThreshold("101".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag bad-label north east"),
            Err(CommandError::BadLabel("bad-label".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 tag red sideways east"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
        assert_eq!(
            CommandError::BadLabel("bad-label".to_owned()).to_string(),
            "bad-label is not a tag label (letters, digits, _ and /, at most 24)"
        );
        assert_eq!(
            CommandError::BadTagThreshold("101".to_owned()).to_string(),
            "101 is not a tag threshold (1 to 100)"
        );
    }

    /// The calculator's own rule (`LogicCalculator.processTickInternal`): the
    /// first input, then each following one added or subtracted, clamped to
    /// 0..15.
    #[test]
    fn calculator_adds_and_subtracts_in_port_order() {
        let addition = Calculator::new(CalculatorMode::Addition, 2);
        assert_eq!(calculator_output(addition, &[3, 5]), 8);
        assert_eq!(calculator_output(addition, &[9, 9]), 15, "clamped, not 18");
        assert_eq!(calculator_output(addition, &[0, 0]), 0);
        assert_eq!(calculator_output(addition, &[15, 1]), 15);
        let subtraction = Calculator::new(CalculatorMode::Subtraction, 2);
        assert_eq!(calculator_output(subtraction, &[9, 3]), 6);
        assert_eq!(
            calculator_output(subtraction, &[5, 10]),
            0,
            "a negative result is off (the guide's order matters)"
        );
        assert_eq!(calculator_output(subtraction, &[3, 9]), 0);
        assert_eq!(calculator_output(subtraction, &[15, 15]), 0);
        let three = Calculator::new(CalculatorMode::Addition, 3);
        assert_eq!(calculator_output(three, &[1, 2, 3]), 6);
        assert_eq!(
            calculator_output(three, &[1, 2]),
            0,
            "a wired count that disagrees with the config is inert"
        );
        assert_eq!(calculator_output(addition, &[]), 0);
    }

    /// The calculator board: one input port per face, wired in port order; the
    /// output port passes the calculator's own value through.
    #[test]
    fn a_calculator_circuit_adds_and_subtracts_wired_inputs() {
        let mut circuit = Circuit::with_calculator(
            &[Face::North, Face::South],
            Face::East,
            CalculatorMode::Addition,
        )
        .expect("distinct faces");
        assert_eq!(
            circuit.components().len(),
            4,
            "two input ports, the calculator and the output port"
        );
        assert_eq!(circuit.wires().len(), 3);
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate(signals(&[(Face::North, 3), (Face::South, 5)]));
        assert_eq!(live.power[Face::East.index()], 8);
        let live = circuit.evaluate(signals(&[(Face::North, 9), (Face::South, 9)]));
        assert_eq!(live.power[Face::East.index()], 15, "clamped in game too");
        let mut circuit = Circuit::with_calculator(
            &[Face::North, Face::South],
            Face::East,
            CalculatorMode::Subtraction,
        )
        .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate(signals(&[(Face::North, 9), (Face::South, 3)]));
        assert_eq!(live.power[Face::East.index()], 6);
        let live = circuit.evaluate(signals(&[(Face::North, 5), (Face::South, 10)]));
        assert_eq!(live.power[Face::East.index()], 0, "a negative is off");
    }

    /// `/lbr circuit <pos> calculator <input…> <output> [addition|subtraction]`
    /// and its refusals.
    #[test]
    fn the_command_parses_the_calculator() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north south east"),
            Ok(Command::ConfigureCalculator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                output: Face::East,
                calculator: Calculator::new(CalculatorMode::Addition, 2),
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north south west east subtraction"),
            Ok(Command::ConfigureCalculator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South, Face::West],
                output: Face::East,
                calculator: Calculator::new(CalculatorMode::Subtraction, 3),
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north east"),
            Err(CommandError::WrongCalculatorInputs(1))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 calculator north south sideways"),
            Err(CommandError::UnknownFace("sideways".to_owned()))
        );
        assert_eq!(
            CommandError::WrongCalculatorInputs(1).to_string(),
            "a calculator takes 2 to 10 inputs, not 1"
        );
    }

    /// The comparator's rule: every B (or one of them) matches A, and the ON
    /// output is A, never the matching B.
    #[test]
    fn comparator_output_compares_b_against_a() {
        let constant = Comparator {
            signal_strength: 5,
            ..Comparator::new(2)
        };
        // All mode, equal to: every B must be 5.
        assert_eq!(comparator_output(constant, &[5, 5]), 5);
        assert_eq!(
            comparator_output(constant, &[5, 0]),
            0,
            "one miss fails all"
        );
        assert_eq!(
            comparator_output(constant, &[9, 9]),
            0,
            "equal, not at least"
        );
        let any = Comparator {
            mode: AccumulationMode::Any,
            ..constant
        };
        assert_eq!(
            comparator_output(any, &[5, 0]),
            5,
            "one hit is enough for any"
        );
        assert_eq!(comparator_output(any, &[0, 0]), 0);
        // At least: a B above A matches, and the output stays A.
        let at_least = Comparator {
            comparison: Comparison::GreaterThanOrEqual,
            ..constant
        };
        assert_eq!(comparator_output(at_least, &[9, 15]), 5, "the output is A");
        // At most.
        let at_most = Comparator {
            comparison: Comparison::LessThanOrEqual,
            ..constant
        };
        assert_eq!(comparator_output(at_most, &[3, 0]), 5);
        assert_eq!(comparator_output(at_most, &[9, 0]), 0);
        // Pass A in: the first input is A and only the rest are compared.
        let passing = Comparator::new(1);
        assert_eq!(
            comparator_output(passing, &[9, 9]),
            9,
            "A is the first input, and the output"
        );
        assert_eq!(comparator_output(passing, &[9, 3]), 0);
        assert_eq!(
            comparator_output(passing, &[9]),
            0,
            "one port short is inert"
        );
        // The override replaces A on an ON output only.
        let overridden = Comparator {
            output_override: 7,
            ..constant
        };
        assert_eq!(comparator_output(overridden, &[5, 5]), 7);
        assert_eq!(comparator_output(overridden, &[5, 0]), 0);
    }

    /// The comparator board: A and B input ports in face order, wired in port
    /// order; the output port passes the comparator's own value through.
    #[test]
    fn a_comparator_circuit_compares_wired_inputs() {
        let comparator = Comparator {
            signal_strength: 5,
            ..Comparator::new(2)
        };
        let mut circuit =
            Circuit::with_comparator(&[Face::North, Face::South], Face::East, comparator)
                .expect("distinct faces");
        assert_eq!(
            circuit.components().len(),
            4,
            "two input ports, the comparator and the output port"
        );
        assert_eq!(circuit.wires().len(), 3);
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate(signals(&[(Face::North, 5), (Face::South, 5)]));
        assert_eq!(live.power[Face::East.index()], 5);
        let live = circuit.evaluate(signals(&[(Face::North, 5), (Face::South, 0)]));
        assert_eq!(live.power[Face::East.index()], 0);
        // Pass mode: north is A, south is B, and the output is A.
        let passing = Comparator {
            comparison: Comparison::GreaterThanOrEqual,
            ..Comparator::new(1)
        };
        let mut circuit =
            Circuit::with_comparator(&[Face::North, Face::South], Face::East, passing)
                .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries the output port");
        let live = circuit.evaluate(signals(&[(Face::North, 9), (Face::South, 9)]));
        assert_eq!(live.power[Face::East.index()], 9, "the output is A");
        let live = circuit.evaluate(signals(&[(Face::North, 9), (Face::South, 3)]));
        assert_eq!(live.power[Face::East.index()], 0);
    }

    /// `/lbr circuit <pos> comparator <input…> <output> [strength] [all|any]
    /// [<=|==|>=] [override]` and its refusals.
    #[test]
    fn the_command_parses_the_comparator() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 5"),
            Ok(Command::ConfigureComparator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                output: Face::East,
                comparator: Comparator {
                    signal_strength: 5,
                    inputs: 2,
                    ..Comparator::DEFAULT
                },
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 0 all >= 7"),
            Ok(Command::ConfigureComparator {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                output: Face::East,
                comparator: Comparator {
                    mode: AccumulationMode::All,
                    signal_strength: 0,
                    comparison: Comparison::GreaterThanOrEqual,
                    output_override: 7,
                    inputs: 1,
                },
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north east"),
            Err(CommandError::WrongComparatorInputs(0)),
            "pass mode needs A and one B"
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 16"),
            Err(CommandError::BadStrength("16".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 5 sometimes"),
            Err(CommandError::UnknownAccumulationMode(
                "sometimes".to_owned()
            ))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 5 all <>"),
            Err(CommandError::UnknownComparison("<>".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south sideways"),
            Err(CommandError::BadStrength("sideways".to_owned())),
            "a token after the faces is a setting"
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 comparator north south east 5 all >= 7 extra"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            CommandError::WrongComparatorInputs(0).to_string(),
            "a comparator takes 1 to 10 inputs, not 0"
        );
    }

    /// The selector's rule: exactly one ON output; setter mode picks the last
    /// ON input's port and strength, counter mode steps and wraps, and a
    /// non-passing selector emits the port's 1-based index.
    #[test]
    fn selector_output_routes_the_selected_port() {
        let setter = Selector {
            mode: SelectorMode::Setter,
            ..Selector::new(2)
        };
        // The jar's loop runs from the end, so the LAST ON input wins.
        assert_eq!(selector_tick(setter, &[9, 3], 0, 0), (3, 1));
        assert_eq!(selector_tick(setter, &[3, 9], 0, 0), (9, 1));
        assert_eq!(selector_tick(setter, &[9, 0], 0, 0), (9, 0));
        assert_eq!(
            selector_tick(setter, &[0, 0], 0, 0),
            (0, 0),
            "nothing on keeps the state"
        );
        // Exactly one port is ON, and it is the selected one.
        assert_eq!(selector_output(setter, 1, 3, 0), 0);
        assert_eq!(selector_output(setter, 1, 3, 1), 3);
        // Without passing, the selected port emits its 1-based index.
        let indexed = Selector {
            pass_signal: false,
            ..setter
        };
        assert_eq!(selector_output(indexed, 1, 3, 1), 2);
        assert_eq!(selector_output(indexed, 0, 3, 0), 1);
        assert_eq!(selector_output(indexed, 1, 3, 0), 0);
        // Counter mode: port 0 steps down, port 1 up, both wrap, and the
        // stored output is the greatest of the two inputs.
        let counter = Selector::new(2);
        assert_eq!(selector_tick(counter, &[0, 5], 0, 0), (5, 1), "increment");
        assert_eq!(
            selector_tick(counter, &[0, 5], 1, 5),
            (5, 0),
            "wraps past the top"
        );
        assert_eq!(
            selector_tick(counter, &[7, 0], 0, 5),
            (7, 1),
            "decrement wraps to the bottom"
        );
        assert_eq!(
            selector_tick(counter, &[9, 4], 1, 5),
            (9, 1),
            "both: down then up, greatest strength"
        );
        assert_eq!(
            selector_tick(counter, &[0, 0], 1, 5),
            (5, 1),
            "no input keeps the state"
        );
    }

    /// The selector board: input ports wired in order to the selector, each
    /// selector output port wired to its own output port on its own face.
    #[test]
    fn a_selector_circuit_routes_wired_outputs() {
        let mut circuit = Circuit::with_selector(
            &[Face::North, Face::South],
            &[Face::East, Face::West],
            Selector {
                mode: SelectorMode::Setter,
                ..Selector::new(2)
            },
        )
        .expect("distinct faces");
        assert_eq!(
            circuit.components().len(),
            5,
            "two input ports, the selector and two output ports"
        );
        assert_eq!(circuit.wires().len(), 4);
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries an output port");
        circuit
            .set_output_port(Face::West, 0, PowerType::Weak)
            .expect("west carries an output port");
        let live = circuit.evaluate(signals(&[(Face::North, 9), (Face::South, 3)]));
        assert_eq!(
            live.power[Face::East.index()],
            0,
            "port 1 is selected, not port 0"
        );
        assert_eq!(live.power[Face::West.index()], 3, "the last ON input wins");
        let live = circuit.evaluate(signals(&[(Face::North, 3), (Face::South, 0)]));
        assert_eq!(live.power[Face::East.index()], 3);
        assert_eq!(live.power[Face::West.index()], 0);
        // Counter mode: one increment moves the ON output to the next port.
        let mut circuit = Circuit::with_selector(
            &[Face::North, Face::South],
            &[Face::East, Face::West],
            Selector::new(2),
        )
        .expect("distinct faces");
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries an output port");
        circuit
            .set_output_port(Face::West, 0, PowerType::Weak)
            .expect("west carries an output port");
        let live = circuit.evaluate(signals(&[(Face::South, 5)]));
        assert_eq!(
            live.power[Face::West.index()],
            5,
            "increment selects port 1"
        );
        assert_eq!(live.power[Face::East.index()], 0);
    }

    /// `/lbr circuit <pos> selector <face…> [counter|setter] [outputs]
    /// [pass|index]` and its refusals.
    #[test]
    fn the_command_parses_the_selector() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west"),
            Ok(Command::ConfigureSelector {
                pos: [0, 64, 0],
                inputs: vec![Face::North, Face::South],
                outputs: vec![Face::East, Face::West],
                selector: Selector::DEFAULT,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west setter 2 index"),
            Ok(Command::ConfigureSelector {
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
            parse_command("lbr circuit 0 64 0 selector north south east"),
            Err(CommandError::WrongSelectorInputs {
                mode: SelectorMode::Counter,
                got: 1,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west counter 1"),
            Err(CommandError::WrongSelectorOutputs("1".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west sideways"),
            Err(CommandError::UnknownSelectorMode("sideways".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west counter 2 sometimes"),
            Err(CommandError::UnknownPassMode("sometimes".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north north east west"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 selector north south east west counter 2 pass extra"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            CommandError::WrongSelectorInputs {
                mode: SelectorMode::Setter,
                got: 1,
            }
            .to_string(),
            "a setter selector takes one input per output, not 1"
        );
        assert_eq!(
            CommandError::WrongSelectorOutputs("1".to_owned()).to_string(),
            "a selector takes 2 to 10 outputs, not 1"
        );
    }

    /// The randomizer routes its input to exactly one drawn port and leaves
    /// every other port dark (`LogicRandomizer.outputInternal`).
    #[test]
    fn randomizer_output_only_the_selected_port_is_on() {
        assert_eq!(randomizer_output(1, 9, 1), 9);
        assert_eq!(randomizer_output(1, 9, 0), 0);
        assert_eq!(randomizer_output(0, 15, 0), 15);
        assert_eq!(randomizer_output(0, 15, 1), 0);
        assert_eq!(randomizer_output(u8::MAX, 15, 0), 0, "no draw is all dark");
        assert_eq!(randomizer_output(u8::MAX, 15, 1), 0);
    }

    /// The draw source is a proper float stream: every value in `[0.0, 1.0)`,
    /// never a constant, and a zero seed is replaced.
    #[test]
    fn rolls_draw_floats_in_the_unit_interval() {
        let mut rolls = Rolls::new(0);
        let mut seen_low = false;
        let mut seen_high = false;
        for _ in 0..1000 {
            let value = rolls.next_float();
            assert!((0.0..1.0).contains(&value), "{value}");
            seen_low |= value < 0.25;
            seen_high |= value > 0.75;
        }
        assert!(seen_low && seen_high, "the stream is not constant");
    }

    /// The chance gate: an ON input is routed only when the roll is under the
    /// chance, an OFF input never draws, and the drawn port is inside the
    /// configured count (`LogicRandomizer.processTickInternal`).
    #[test]
    fn randomizer_tick_selects_only_when_the_chance_roll_passes() {
        // chance 0 never selects.
        let mut rolls = Rolls::new(1);
        let zero = Randomizer {
            outputs: 4,
            chance: 0,
        };
        assert_eq!(randomizer_tick(zero, 15, &mut rolls), (0, u8::MAX));
        // chance 100 always selects, and the port is inside 0..4.
        let mut rolls = Rolls::new(1);
        let config = Randomizer {
            outputs: 4,
            chance: 100,
        };
        let (output, selected) = randomizer_tick(config, 9, &mut rolls);
        assert_eq!(output, 9);
        assert!(selected < 4, "{selected}");
        // An OFF input never draws: the state does not advance.
        let mut rolls = Rolls::new(7);
        let state = rolls;
        assert_eq!(
            randomizer_tick(Randomizer::DEFAULT, 0, &mut rolls),
            (0, u8::MAX)
        );
        assert_eq!(rolls, state, "no roll is drawn for an OFF input");
        // chance 50: over a fixed seed, about half the ticks select (the seed
        // makes it exact, so this cannot flake).
        let half = Randomizer {
            outputs: 2,
            chance: 50,
        };
        let mut rolls = Rolls::new(42);
        let mut hits = 0;
        for _ in 0..200 {
            let (output, selected) = randomizer_tick(half, 15, &mut rolls);
            if output == 15 {
                hits += 1;
                assert!(selected < 2, "{selected}");
            } else {
                assert_eq!(selected, u8::MAX);
            }
        }
        assert!((60..140).contains(&hits), "{hits} of 200 at 50%");
    }

    /// Every output port is reachable: over many ticks the drawn port covers
    /// the whole range, and the emitted value is always the input's.
    #[test]
    fn randomizer_selects_every_port_over_many_ticks() {
        let config = Randomizer {
            outputs: 5,
            chance: 100,
        };
        let mut rolls = Rolls::new(99);
        let mut seen = [false; 5];
        for _ in 0..200 {
            let (output, selected) = randomizer_tick(config, 15, &mut rolls);
            assert_eq!(output, 15);
            assert!(selected < 5, "{selected}");
            seen[usize::from(selected)] = true;
        }
        assert!(seen.iter().all(|port| *port), "{seen:?}");
    }

    /// The randomizer board: one input port, the randomizer and one output port
    /// per output face; exactly one output face emits, carrying the input.
    #[test]
    fn a_randomizer_circuit_wires_one_input_to_its_outputs() {
        let mut circuit = Circuit::with_randomizer(
            Face::North,
            &[Face::East, Face::West],
            Randomizer {
                outputs: 2,
                chance: 100,
            },
        )
        .expect("distinct faces");
        assert_eq!(
            circuit.components().len(),
            4,
            "one input, the randomizer and two outputs"
        );
        assert_eq!(circuit.wires().len(), 3);
        circuit
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries an output port");
        circuit
            .set_output_port(Face::West, 0, PowerType::Weak)
            .expect("west carries an output port");
        // Chance 0: nothing is drawn, so both faces stay dark with the input on.
        let mut never = Circuit::with_randomizer(
            Face::North,
            &[Face::East, Face::West],
            Randomizer {
                outputs: 2,
                chance: 0,
            },
        )
        .expect("distinct faces");
        never
            .set_output_port(Face::East, 0, PowerType::Weak)
            .expect("east carries an output port");
        never
            .set_output_port(Face::West, 0, PowerType::Weak)
            .expect("west carries an output port");
        let live = never.evaluate(signals(&[(Face::North, 15)]));
        assert_eq!(live.power[Face::East.index()], 0);
        assert_eq!(live.power[Face::West.index()], 0);
        // Chance 100: exactly one face emits 15 each tick, and both do over time.
        let mut east = false;
        let mut west = false;
        for _ in 0..64 {
            let live = circuit.evaluate(signals(&[(Face::North, 15)]));
            let (east_power, west_power) = (
                live.power[Face::East.index()],
                live.power[Face::West.index()],
            );
            assert!(
                (east_power == 15 && west_power == 0) || (east_power == 0 && west_power == 15),
                "east {east_power} west {west_power}"
            );
            east |= east_power == 15;
            west |= west_power == 15;
        }
        assert!(east && west, "both ports were drawn");
        // The input gone: the next tick clears the draw.
        let live = circuit.evaluate([0; 6]);
        assert_eq!(live.power[Face::East.index()], 0);
        assert_eq!(live.power[Face::West.index()], 0);
    }

    /// `/lbr circuit <pos> randomizer <input> <output…> [chance]` and its
    /// refusals.
    #[test]
    fn the_command_parses_the_randomizer() {
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north east west 0"),
            Ok(Command::ConfigureRandomizer {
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
            parse_command("lbr circuit 0 64 0 randomizer north east"),
            Ok(Command::ConfigureRandomizer {
                pos: [0, 64, 0],
                input: Face::North,
                outputs: vec![Face::East],
                randomizer: Randomizer::DEFAULT,
            })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north"),
            Err(CommandError::WrongRandomizerOutputs("0".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north east 101"),
            Err(CommandError::BadChance("101".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north east half"),
            Err(CommandError::BadChance("half".to_owned()))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north north east"),
            Err(CommandError::DuplicateFace(Face::North))
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 randomizer north east 50 extra"),
            Err(CommandError::WrongArity)
        );
        assert_eq!(
            CommandError::WrongRandomizerOutputs("11".to_owned()).to_string(),
            "a randomizer takes 1 to 10 outputs, not 11"
        );
        assert_eq!(
            CommandError::BadChance("101".to_owned()).to_string(),
            "101 is not a chance (0 to 100 percent)"
        );
    }

    /// `/lbr circuit <pos> debug` and its arity.
    #[test]
    fn the_command_parses_the_debug() {
        assert_eq!(
            parse_command("lbr circuit -3 70 12 debug"),
            Ok(Command::Debug { pos: [-3, 70, 12] })
        );
        assert_eq!(
            parse_command("/little_big_redstone circuit 0 64 0 debug"),
            Ok(Command::Debug { pos: [0, 64, 0] })
        );
        assert_eq!(
            parse_command("lbr circuit 0 64 0 debug north"),
            Err(CommandError::WrongArity)
        );
    }

    /// The debugger reads every component's live inputs and output; it is a
    /// readout, so the lines follow the evaluation.
    #[test]
    fn debug_lines_read_every_component() {
        let mut circuit =
            Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
                .expect("two distinct inputs and an output");
        let mut inputs = [0u8; FACE_COUNT];
        inputs[Face::North.index()] = 15;
        inputs[Face::South.index()] = 15;
        let live = circuit.evaluate(inputs);
        assert_eq!(
            circuit.debug_lines(&live),
            [
                "slot 0: I/O input on north: face in 15, out 15",
                "slot 1: I/O input on south: face in 15, out 15",
                "slot 2: AND gate: in 15, 15, out 15",
                "slot 3: I/O output on east: in 15, out 15",
            ]
        );
        // North removed: the gate sees 0 and 15, its output and the east face go
        // dark, and the south port keeps reading 15.
        inputs[Face::North.index()] = 0;
        let live = circuit.evaluate(inputs);
        assert_eq!(
            circuit.debug_lines(&live),
            [
                "slot 0: I/O input on north: face in 0, out 0",
                "slot 1: I/O input on south: face in 15, out 15",
                "slot 2: AND gate: in 0, 15, out 0",
                "slot 3: I/O output on east: in 0, out 0",
            ]
        );
    }

    /// A component with no input ports shows only its output.
    #[test]
    fn debug_lines_show_a_battery_without_inputs() {
        let mut circuit = Circuit::with_battery(Face::East, Battery { signal_strength: 9 });
        let live = circuit.evaluate([0; FACE_COUNT]);
        assert_eq!(
            circuit.debug_lines(&live),
            [
                "slot 0: battery: out 9",
                "slot 1: I/O output on east: in 9, out 9",
            ]
        );
    }

    #[test]
    fn a_logic_array_saves_a_copy_of_the_board() {
        let circuit = Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("two distinct inputs and an output");
        let mut array = SavedBoard::new();
        assert!(array.is_empty(), "a fresh array holds nothing");
        assert_eq!(array.saved(), None);
        array.save(&circuit);
        assert!(!array.is_empty());
        assert_eq!(array.saved(), Some(&circuit));
        // The chip's board changing afterwards does not change what the array
        // carries: it saved a copy, not a link.
        let mut changed = circuit.clone();
        changed.push_component(Component::new(9, ComponentKind::Latch));
        assert_ne!(changed, circuit);
        assert_eq!(array.saved(), Some(&circuit), "the array kept its copy");
    }

    #[test]
    fn a_logic_array_installs_only_what_was_saved() {
        let mut array = SavedBoard::new();
        assert_eq!(
            array.install(),
            None,
            "a never-saved array installs nothing"
        );
        // A saved empty board is not the same as a never-saved array: upstream's
        // floppy disk saves an empty program and loads it back.
        array.save(&Circuit::new());
        assert_eq!(array.install(), Some(Circuit::new()));
        let gate = Circuit::with_gate(GateKind::Or, &[Face::North, Face::South], Face::West)
            .expect("two distinct inputs and an output");
        array.save(&gate);
        assert_eq!(
            array.install(),
            Some(gate),
            "the second save replaced the first"
        );
    }

    /// A board's install cost is one logic component item per component plus
    /// one redstone bit per wire, merged per id (`FloppyDiskInstaller.asItems`).
    #[test]
    fn a_floppy_disks_board_costs_its_component_items() {
        let circuit = Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("two distinct inputs and an output");
        // Two input ports, the gate and the output port; three wires.
        assert_eq!(
            circuit.component_cost(),
            vec![
                ItemCost::new("little_big_redstone:and_gate", 1),
                ItemCost::new("little_big_redstone:io", 3),
                ItemCost::new("little_big_redstone:redstone_bit", 3),
            ]
        );
        assert_eq!(
            Circuit::new().component_cost(),
            Vec::new(),
            "an empty board costs nothing"
        );
    }

    /// Every component kind names its own item: thirteen kinds here, nineteen
    /// item ids upstream (the six gates are six ids of one kind).
    #[test]
    fn every_component_names_its_own_item() {
        let kinds = [
            ComponentKind::Io(IoConfig::default()),
            ComponentKind::Gate(Gate::default()),
            ComponentKind::Latch,
            ComponentKind::TFlipFlop,
            ComponentKind::PulseThrottler(PulseThrottler::default()),
            ComponentKind::Sequencer(Sequencer::default()),
            ComponentKind::Battery(Battery::default()),
            ComponentKind::Reader(Reader::default()),
            ComponentKind::Tag(TagConfig::default()),
            ComponentKind::Calculator(Calculator::default()),
            ComponentKind::Comparator(Comparator::default()),
            ComponentKind::Selector(Selector::default()),
            ComponentKind::Randomizer(Randomizer::default()),
        ];
        let mut items: Vec<&str> = kinds.iter().map(ComponentKind::item).collect();
        items.sort_unstable();
        items.dedup();
        assert_eq!(items.len(), 13, "{items:?}");
        assert_eq!(GateKind::And.item(), "little_big_redstone:and_gate");
        assert_eq!(GateKind::Or.item(), "little_big_redstone:or_gate");
        assert_eq!(GateKind::Xor.item(), "little_big_redstone:xor_gate");
        assert_eq!(GateKind::Nand.item(), "little_big_redstone:nand_gate");
        assert_eq!(GateKind::Nor.item(), "little_big_redstone:nor_gate");
        assert_eq!(GateKind::Not.item(), "little_big_redstone:not_gate");
    }

    /// The target chip's own items are taken first, the player's after, and the
    /// target's unused items come back (`FloppyDiskInstaller.consumeItems`).
    #[test]
    fn an_install_takes_the_target_board_first() {
        let cost = vec![
            ItemCost::new("little_big_redstone:io", 2),
            ItemCost::new("little_big_redstone:redstone_bit", 1),
        ];
        let target = vec![
            ItemCost::new("little_big_redstone:and_gate", 1),
            ItemCost::new("little_big_redstone:io", 1),
            ItemCost::new("little_big_redstone:redstone_bit", 1),
        ];
        let player = vec![ItemCost::new("little_big_redstone:io", 1)];
        let plan = install_plan(&cost, &target, &player);
        assert!(plan.is_satisfied());
        assert_eq!(
            plan.from_target,
            vec![
                ItemCost::new("little_big_redstone:io", 1),
                ItemCost::new("little_big_redstone:redstone_bit", 1),
            ]
        );
        assert_eq!(
            plan.from_player,
            vec![ItemCost::new("little_big_redstone:io", 1)]
        );
        assert_eq!(
            plan.returned,
            vec![ItemCost::new("little_big_redstone:and_gate", 1)],
            "the target's unused item is returned, not lost"
        );
    }

    /// A plan nothing can pay for is refused, naming every missing item and
    /// how many are short.
    #[test]
    fn an_install_without_its_items_is_refused() {
        let cost = vec![
            ItemCost::new("little_big_redstone:and_gate", 1),
            ItemCost::new("little_big_redstone:io", 3),
        ];
        let player = vec![ItemCost::new("little_big_redstone:io", 2)];
        let plan = install_plan(&cost, &[], &player);
        assert!(!plan.is_satisfied());
        assert_eq!(
            plan.from_player,
            vec![ItemCost::new("little_big_redstone:io", 2)]
        );
        assert_eq!(
            plan.missing,
            vec![
                ItemCost::new("little_big_redstone:and_gate", 1),
                ItemCost::new("little_big_redstone:io", 1),
            ]
        );
        assert!(plan.returned.is_empty());
    }

    /// An empty board is the only install that needs nothing with an empty chip
    /// and empty hands.
    #[test]
    fn an_empty_board_installs_for_free() {
        let plan = install_plan(&Circuit::new().component_cost(), &[], &[]);
        assert_eq!(plan, InstallPlan::default());
        assert!(plan.is_satisfied());
    }

    fn and_output(inputs: &[u8]) -> u8 {
        gate_output(GateKind::And, inputs)
    }

    fn slot_index(circuit: &Circuit, slot: i32) -> usize {
        circuit
            .components()
            .iter()
            .position(|component| component.slot == slot)
            .expect("the slot exists")
    }

    /// `RedstoneAwareness.getSides` is `inputSides[index] || outputSides[index]`:
    /// a face carrying a port is a side, a bare chip has none, and a face with
    /// an input and an output is inert (`checkValid`) so it is not one either.
    #[test]
    fn only_faces_carrying_a_usable_port_are_sides() {
        let bare = Circuit::new();
        assert_eq!(bare.port_faces(), [false; FACE_COUNT]);
        let and = Circuit::with_gate(GateKind::And, &[Face::North, Face::South], Face::East)
            .expect("two distinct inputs and an output");
        // Face order is vanilla's: down, up, north, south, west, east.
        assert_eq!(and.port_faces(), [false, false, true, true, false, true]);
        let battery = Circuit::with_battery(Face::West, Battery::DEFAULT);
        assert_eq!(
            battery.port_faces(),
            [false, false, false, false, true, false]
        );
        // An input and an output on one face: both inert, so no side.
        let mut conflicted = Circuit::new();
        conflicted.push_component(Component::new(
            0,
            ComponentKind::Io(IoConfig {
                face: Face::Up,
                ..IoConfig::default()
            }),
        ));
        conflicted.push_component(Component::new(
            1,
            ComponentKind::Io(IoConfig {
                face: Face::Up,
                input: false,
                ..IoConfig::default()
            }),
        ));
        assert_eq!(conflicted.port_faces(), [false; FACE_COUNT]);
    }

    /// `MicrochipBakedModel.getQuads` draws its overlay element on the sides the
    /// model data names, with the on texture while the block state's face
    /// property is set and the off texture otherwise: a port face is marked,
    /// and only a live one wears the red mark.
    #[test]
    fn a_port_face_is_marked_and_a_live_one_is_red() {
        let ports = [false, false, true, true, false, true];
        let active = [false, false, true, false, false, true];
        assert_eq!(
            face_marks(ports, active),
            [
                FaceMark::None,
                FaceMark::None,
                FaceMark::On,
                FaceMark::Off,
                FaceMark::None,
                FaceMark::On,
            ]
        );
        // No port, no mark, however live the face is.
        assert_eq!(
            face_marks([false; FACE_COUNT], [true; FACE_COUNT]),
            [FaceMark::None; FACE_COUNT]
        );
        // Every port face, every mark.
        assert_eq!(
            face_marks([true; FACE_COUNT], [false; FACE_COUNT]),
            [FaceMark::Off; FACE_COUNT]
        );
        assert_eq!(
            face_marks([true; FACE_COUNT], [true; FACE_COUNT]),
            [FaceMark::On; FACE_COUNT]
        );
    }

    /// `MicrochipOverlayRenderer.onRenderBlockHighlight` draws a cube overlay on
    /// the targeted face of a microchip while the local player crouches, with one
    /// texture per direction, so the colour names the face; standing, or aiming
    /// at nothing, draws none.
    #[test]
    fn a_crouching_player_sees_the_targeted_faces_own_overlay() {
        let named = [
            (
                Face::Down,
                "little_big_redstone:block/microchip/overlay_down",
            ),
            (Face::Up, "little_big_redstone:block/microchip/overlay_up"),
            (
                Face::North,
                "little_big_redstone:block/microchip/overlay_north",
            ),
            (
                Face::South,
                "little_big_redstone:block/microchip/overlay_south",
            ),
            (
                Face::West,
                "little_big_redstone:block/microchip/overlay_west",
            ),
            (
                Face::East,
                "little_big_redstone:block/microchip/overlay_east",
            ),
        ];
        for (face, overlay) in named {
            assert_eq!(highlight_overlay(face), overlay, "{}", face.name());
            assert_eq!(crouch_highlight(true, Some(face)), Some(overlay));
            // Standing: the same target draws nothing.
            assert_eq!(crouch_highlight(false, Some(face)), None);
        }
        // Nothing under the crosshair: nothing to outline, however crouched.
        assert_eq!(crouch_highlight(true, None), None);
        assert_eq!(crouch_highlight(false, None), None);
        // Every face has its own texture: the colour really names the face.
        let distinct: std::collections::BTreeSet<_> = Face::ALL
            .iter()
            .map(|face| highlight_overlay(*face))
            .collect();
        assert_eq!(distinct.len(), FACE_COUNT);
    }

    /// A block hit's normal is a unit axis vector: each of the six names its
    /// face, and anything else names none.
    #[test]
    fn a_hit_normal_names_one_face() {
        for face in Face::ALL {
            let normal = match face {
                Face::Down => [0, -1, 0],
                Face::Up => [0, 1, 0],
                Face::North => [0, 0, -1],
                Face::South => [0, 0, 1],
                Face::West => [-1, 0, 0],
                Face::East => [1, 0, 0],
            };
            assert_eq!(Face::from_normal(normal), Some(face), "{}", face.name());
        }
        assert_eq!(Face::from_normal([0, 0, 0]), None);
        assert_eq!(Face::from_normal([1, 1, 0]), None);
        assert_eq!(Face::from_normal([0, 2, 0]), None);
    }

    /// A note takes the lowest free slot, and a removed slot is reused
    /// (`MicrochipObjectContainer.pickAvailableSlot`).
    #[test]
    fn a_note_takes_the_next_free_slot() {
        let mut circuit = Circuit::new();
        assert_eq!(circuit.add_note(1, 2, NoteColor::Red, "first"), Ok(0));
        assert_eq!(
            circuit.add_note(5, 7, NoteColor::LightBlue, "second"),
            Ok(1)
        );
        assert_eq!(circuit.remove_note(0), Ok(()));
        assert_eq!(circuit.add_note(0, 0, NoteColor::White, "third"), Ok(0));
        let slots: Vec<i32> = circuit.notes().iter().map(|note| note.slot).collect();
        assert_eq!(slots, vec![1, 0]);
        assert_eq!(circuit.remove_note(9), Err(CommandError::NoNote(9)));
    }

    /// A note needs a board position; the board starts at 0,0.
    #[test]
    fn a_note_outside_the_board_is_refused() {
        let mut circuit = Circuit::new();
        assert_eq!(
            circuit.add_note(-1, 2, NoteColor::Red, "off"),
            Err(CommandError::NoteOutsideBoard { x: -1, y: 2 })
        );
        assert_eq!(
            circuit.add_note(0, -3, NoteColor::Red, "off"),
            Err(CommandError::NoteOutsideBoard { x: 0, y: -3 })
        );
        assert!(circuit.notes().is_empty());
    }

    /// A note is made of its colour item, so a board's cost counts it
    /// (`FloppyDiskInstaller.asItems` adds a `NeededItem` per note).
    #[test]
    fn a_note_costs_its_colour_item() {
        let mut circuit = Circuit::new();
        circuit
            .add_note(1, 2, NoteColor::Red, "red")
            .expect("a board position");
        circuit
            .add_note(3, 4, NoteColor::Red, "another red")
            .expect("a board position");
        circuit
            .add_note(0, 0, NoteColor::LightBlue, "blue")
            .expect("a board position");
        assert_eq!(
            circuit.component_cost(),
            vec![
                ItemCost::new("little_big_redstone:light_blue_sticky_note", 1),
                ItemCost::new("little_big_redstone:red_sticky_note", 2),
            ]
        );
    }

    /// A note is board content: a board holding only notes is not empty, so its
    /// chip keeps it and a readout names it instead of "no circuit".
    #[test]
    fn a_chip_with_only_a_note_is_not_empty() {
        let mut circuit = Circuit::new();
        assert!(circuit.is_empty());
        circuit
            .add_note(1, 2, NoteColor::Red, "only a note")
            .expect("a board position");
        assert!(!circuit.is_empty());
        circuit.replace_notes(Vec::new());
        assert!(circuit.is_empty());
    }

    /// Each colour names its own sticky note item, and the default text colour
    /// is the jar's rule: white on gray and black, black otherwise.
    #[test]
    fn a_note_colour_names_its_item_and_default_text_colour() {
        for color in NoteColor::ALL {
            assert_eq!(NoteColor::parse(color.name()), Some(color));
            assert_eq!(
                color.item(),
                format!("little_big_redstone:{}_sticky_note", color.name())
            );
            let expected = match color {
                NoteColor::Gray | NoteColor::Black => NoteColor::White,
                _ => NoteColor::Black,
            };
            assert_eq!(color.default_text_color(), expected, "{}", color.name());
        }
        assert_eq!(NoteColor::parse("teal"), None);
    }

    /// The status line names the slot, colour, position, text colour when it is
    /// not the colour's default, the text, and whether the note is sealed.
    #[test]
    fn a_note_line_names_its_slot_colour_position_and_text() {
        let note = StickyNote::new(0, 1, 2, NoteColor::Red, "hello board");
        assert_eq!(note.line(), "lbr: note 0: red at 1,2: hello board");
        let mut custom = StickyNote::new(1, 5, 7, NoteColor::White, "second");
        custom.text_color = NoteColor::Yellow;
        custom.editable = false;
        assert_eq!(
            custom.line(),
            "lbr: note 1: white at 5,7 (text yellow): second (sealed)"
        );
    }

    /// Every note-board slot is a board cell inside the chip's board: nine
    /// columns of 16-unit cells, then the next row.
    #[test]
    fn a_note_board_slot_names_a_board_cell() {
        assert_eq!(note_board_cell(0), (0, 0));
        assert_eq!(note_board_cell(8), (128, 0));
        assert_eq!(note_board_cell(9), (0, 16));
        assert_eq!(note_board_cell(NOTE_BOARD_SLOTS - 1), (128, 80));
        // The chip's board is 480x256 board units: every cell is on it.
        for slot in 0..NOTE_BOARD_SLOTS {
            let (x, y) = note_board_cell(slot);
            assert!(
                x >= 0 && x + 16 <= 480 && y >= 0 && y + 16 <= 256,
                "slot {slot}"
            );
        }
    }

    /// A note item placed in a menu slot becomes the note in that exact slot,
    /// replacing what was there; the same note twice changes nothing.
    #[test]
    fn a_placed_note_takes_its_own_slot() {
        let mut circuit = Circuit::new();
        assert!(circuit.place_note(5, 80, 0, NoteColor::Red, "placed"));
        assert_eq!(
            circuit
                .note_at(5)
                .map(|note| (note.slot, note.text.as_str())),
            Some((5, "placed"))
        );
        assert!(!circuit.place_note(5, 80, 0, NoteColor::Red, "placed"));
        assert!(circuit.place_note(5, 80, 0, NoteColor::Blue, "changed"));
        assert_eq!(
            circuit.note_at(5).map(|note| note.color),
            Some(NoteColor::Blue)
        );
        assert_eq!(circuit.notes().len(), 1);
        assert!(circuit.note_at(0).is_none());
    }

    /// The board is as big as its menu: a note past the last slot is refused,
    /// and removing one makes room again.
    #[test]
    fn the_board_holds_one_note_per_menu_slot() {
        let mut circuit = Circuit::new();
        for slot in 0..NOTE_BOARD_SLOTS {
            let (x, y) = note_board_cell(slot);
            assert_eq!(
                circuit.add_note(x, y, NoteColor::Red, "n"),
                Ok(i32::try_from(slot).expect("a slot fits"))
            );
        }
        assert_eq!(
            circuit.add_note(0, 0, NoteColor::White, "full"),
            Err(CommandError::NoteBoardFull)
        );
        assert_eq!(circuit.remove_note(3), Ok(()));
        assert_eq!(circuit.add_note(0, 0, NoteColor::White, "again"), Ok(3));
    }

    /// A note item's id names its colour: the sixteen items round-trip and a
    /// non-note item names none.
    #[test]
    fn a_note_item_names_its_colour() {
        for color in NoteColor::ALL {
            assert_eq!(NoteColor::from_item(color.item()), Some(color));
        }
        assert_eq!(
            NoteColor::from_item("little_big_redstone:redstone_bit"),
            None
        );
        assert_eq!(NoteColor::from_item("minecraft:dirt"), None);
    }

    /// The note-board menu lists every note in its own slot: the slot the note
    /// was saved under is the menu slot it appears in, every other slot is
    /// empty, and the menu has the board's full 9x6 grid.
    #[test]
    fn the_note_board_lists_each_note_in_its_own_slot() {
        let mut circuit = Circuit::new();
        assert!(circuit.place_note(0, 0, 0, NoteColor::Red, "first"));
        assert!(circuit.place_note(5, 80, 0, NoteColor::LightBlue, "second"));
        let slots = circuit.note_board_slots();
        assert_eq!(slots.len(), NOTE_BOARD_SLOTS);
        assert_eq!(usize::from(NOTE_BOARD_ROWS) * 9, slots.len());
        let first = slots[0].map(|note| (note.color, note.text.as_str()));
        assert_eq!(first, Some((NoteColor::Red, "first")));
        let second = slots[5].map(|note| (note.color, note.text.as_str()));
        assert_eq!(second, Some((NoteColor::LightBlue, "second")));
        assert!(slots[1].is_none());
        assert_eq!(slots.iter().flatten().count(), 2);
    }

    /// The note-board menu is titled with the microchip's own name, as
    /// upstream's menu is the block's description id.
    #[test]
    fn the_note_board_is_titled_with_the_microchip_name() {
        let red = microchip_title("little_big_redstone:red_microchip");
        assert_eq!(red, "Red Microchip");
        let blue = microchip_title("little_big_redstone:light_blue_microchip");
        assert_eq!(blue, "Light Blue Microchip");
        assert_eq!(microchip_title("dirt"), "Dirt");
        assert_eq!(microchip_title(""), "");
    }

    /// The board's slots are the menu's: a note placed past the last menu slot
    /// is refused, and the last one is accepted.
    #[test]
    fn a_placed_note_past_the_menu_is_refused() {
        let mut circuit = Circuit::new();
        let far = NOTE_BOARD_SLOTS;
        assert!(!circuit.place_note(far, 0, 0, NoteColor::Red, "past"));
        assert!(circuit.notes().is_empty());
        let last = NOTE_BOARD_SLOTS - 1;
        assert!(circuit.place_note(last, 0, 0, NoteColor::Red, "edge"));
        assert_eq!(circuit.notes().len(), 1);
    }

    /// A note on the cursor fills a free board slot and an empty cursor empties
    /// a taken one; a note over a taken slot, an empty cursor over a free one and
    /// any other item move nothing (the menu substitute swaps and merges nothing).
    #[test]
    fn a_board_click_places_or_takes_a_note() {
        assert_eq!(note_click(CursorHold::Note, false), NoteClick::Place);
        assert_eq!(note_click(CursorHold::Empty, true), NoteClick::Take);
        assert_eq!(note_click(CursorHold::Note, true), NoteClick::Refuse);
        assert_eq!(note_click(CursorHold::Empty, false), NoteClick::Refuse);
        assert_eq!(note_click(CursorHold::Other, false), NoteClick::Refuse);
        assert_eq!(note_click(CursorHold::Other, true), NoteClick::Refuse);
    }
}
