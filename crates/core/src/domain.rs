//! Domain model for workspaces, modes, chains and routing plans.
//!
//! These types are deliberately plain data with validation at the boundaries.
//! They do not touch the filesystem, PipeWire, Qt or Tauri; Phase 2.1 only
//! defines the vocabulary that later phases will persist and act on.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Preset, SINK_NODE, SOURCE_NODE};

/// Caller-owned metadata attached to a workspace or a versioned document.
///
/// `serde_json::Value` is used so future fields can be preserved without
/// knowing their shape in advance.
pub type Metadata = BTreeMap<String, serde_json::Value>;

/// Errors produced by domain validation and by validated deserialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    InvalidIdentifier {
        kind: &'static str,
        value: String,
        reason: &'static str,
    },
    InvalidName {
        kind: &'static str,
        reason: &'static str,
    },
    InvalidNodeName {
        value: String,
        reason: &'static str,
    },
    InvalidMetadataKey(String),
    ReservedExtensionKey(String),
    UnsupportedPresetVersion {
        found: u32,
    },
    ModeDoesNotOwnChain(Mode),
    MissingMode(Mode),
    DuplicateModeChain {
        mode: Mode,
        chain: ChainId,
    },
    ActiveChainNotInMode {
        mode: Mode,
        chain: ChainId,
    },
    MissingChainInWorkspace {
        mode: Mode,
        chain: ChainId,
    },
    UnownedChain(ChainId),
    ChainKeyMismatch {
        key: ChainId,
        declared: ChainId,
    },
    ChainModeMismatch {
        chain: ChainId,
        mode: Mode,
        owner: Mode,
    },
    DuplicateNodeName(String),
    DuplicateRoutingPlan(Mode),
    UnknownChainInRouting {
        mode: Mode,
        chain: ChainId,
    },
    CrossModeChainInRouting {
        plan_mode: Mode,
        chain_mode: Mode,
        chain: ChainId,
    },
    EndpointCannotSource {
        mode: Mode,
        endpoint: &'static str,
    },
    EndpointCannotDestination {
        mode: Mode,
        endpoint: &'static str,
    },
    RouteSourceEqualsDestination {
        mode: Mode,
        endpoint: &'static str,
    },
    DuplicateRoute {
        mode: Mode,
        source: RoutingEndpoint,
        destination: RoutingEndpoint,
    },
    WorkspaceAssociationMismatch {
        document: WorkspaceId,
        workspace: WorkspaceId,
    },
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier {
                kind,
                value,
                reason,
            } => write!(f, "invalid {kind} identifier {value:?}: {reason}"),
            Self::InvalidName { kind, reason } => write!(f, "invalid {kind} name: {reason}"),
            Self::InvalidNodeName { value, reason } => {
                write!(f, "invalid node name {value:?}: {reason}")
            }
            Self::InvalidMetadataKey(key) => write!(f, "invalid metadata key {key:?}"),
            Self::ReservedExtensionKey(key) => {
                write!(f, "extension key {key:?} collides with a document field")
            }
            Self::UnsupportedPresetVersion { found } => {
                write!(f, "unsupported preset document version {found}")
            }
            Self::ModeDoesNotOwnChain(mode) => {
                write!(f, "mode {mode:?} does not own a processing chain")
            }
            Self::MissingMode(mode) => write!(f, "workspace is missing mode {mode:?}"),
            Self::DuplicateModeChain { mode, chain } => {
                write!(f, "mode {mode:?} lists chain {chain:?} more than once")
            }
            Self::ActiveChainNotInMode { mode, chain } => {
                write!(f, "active chain {chain:?} is not owned by mode {mode:?}")
            }
            Self::MissingChainInWorkspace { mode, chain } => {
                write!(
                    f,
                    "mode {mode:?} references chain {chain:?} missing from the workspace"
                )
            }
            Self::UnownedChain(chain) => {
                write!(f, "chain {chain:?} is not referenced by any mode")
            }
            Self::ChainKeyMismatch { key, declared } => {
                write!(
                    f,
                    "chain map key {key:?} does not match declared id {declared:?}"
                )
            }
            Self::ChainModeMismatch { chain, mode, owner } => {
                write!(
                    f,
                    "chain {chain:?} is listed by mode {mode:?} but declared for mode {owner:?}"
                )
            }
            Self::DuplicateNodeName(name) => write!(f, "node name {name:?} is used more than once"),
            Self::DuplicateRoutingPlan(mode) => {
                write!(f, "more than one routing plan is defined for mode {mode:?}")
            }
            Self::UnknownChainInRouting { mode, chain } => {
                write!(
                    f,
                    "routing plan for mode {mode:?} references unknown chain {chain:?}"
                )
            }
            Self::CrossModeChainInRouting {
                plan_mode,
                chain_mode,
                chain,
            } => {
                write!(
                    f,
                    "routing plan for mode {plan_mode:?} references chain {chain:?} owned by {chain_mode:?}"
                )
            }
            Self::EndpointCannotSource { mode, endpoint } => {
                write!(
                    f,
                    "routing plan for mode {mode:?} uses {endpoint} as a source, which it cannot be"
                )
            }
            Self::EndpointCannotDestination { mode, endpoint } => {
                write!(
                    f,
                    "routing plan for mode {mode:?} uses {endpoint} as a destination, which it cannot be"
                )
            }
            Self::RouteSourceEqualsDestination { mode, endpoint } => {
                write!(
                    f,
                    "routing plan for mode {mode:?} routes {endpoint} to itself"
                )
            }
            Self::DuplicateRoute {
                mode,
                source,
                destination,
            } => write!(
                f,
                "routing plan for mode {mode:?} contains duplicate route {} -> {}",
                source.kind_name(),
                destination.kind_name()
            ),
            Self::WorkspaceAssociationMismatch {
                document,
                workspace,
            } => write!(
                f,
                "preset document is associated with workspace {document} but workspace {workspace} was given"
            ),
        }
    }
}

impl std::error::Error for DomainError {}

pub(crate) fn validate_display_name(kind: &'static str, value: &str) -> Result<(), DomainError> {
    if value.trim().is_empty() {
        return Err(DomainError::InvalidName {
            kind,
            reason: "must not be empty",
        });
    }
    if value.chars().count() > 128 {
        return Err(DomainError::InvalidName {
            kind,
            reason: "must be at most 128 characters",
        });
    }
    if value.chars().any(char::is_control) {
        return Err(DomainError::InvalidName {
            kind,
            reason: "must not contain control characters",
        });
    }
    Ok(())
}

fn validate_identifier(kind: &'static str, value: &str) -> Result<(), DomainError> {
    let reason = if value.is_empty() {
        Some("must not be empty")
    } else if value.len() > 64 {
        Some("must be at most 64 bytes")
    } else if !value.is_ascii() {
        Some("must be ASCII")
    } else if !value
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        Some("must start with a lowercase letter or digit")
    } else if !value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        Some("may only contain lowercase letters, digits, '-' and '_'")
    } else {
        None
    };
    match reason {
        Some(reason) => Err(DomainError::InvalidIdentifier {
            kind,
            value: value.to_owned(),
            reason,
        }),
        None => Ok(()),
    }
}

fn validate_node_name(value: &str) -> Result<(), DomainError> {
    let reason = if value.is_empty() {
        Some("must not be empty")
    } else if value.len() > 255 {
        Some("must be at most 255 bytes")
    } else if !value.is_ascii() {
        Some("must be ASCII")
    } else if !value
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric())
    {
        Some("must start with an ASCII letter or digit")
    } else if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        Some("may only contain letters, digits, '.', '_' and '-'")
    } else {
        None
    };
    match reason {
        Some(reason) => Err(DomainError::InvalidNodeName {
            value: value.to_owned(),
            reason,
        }),
        None => Ok(()),
    }
}

pub(crate) fn validate_metadata_key(key: &str) -> Result<(), DomainError> {
    if key.trim().is_empty() || key.chars().any(char::is_control) {
        return Err(DomainError::InvalidMetadataKey(key.to_owned()));
    }
    Ok(())
}

macro_rules! identifier_type {
    ($(#[$doc:meta])* $name:ident, $kind:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Maximum accepted length in bytes.
            pub const MAX_LEN: usize = 64;

            /// Validate and construct a new identifier.
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                let value = value.into();
                validate_identifier($kind, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl FromStr for $name {
            type Err = DomainError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl TryFrom<String> for $name {
            type Error = DomainError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl TryFrom<&str> for $name {
            type Error = DomainError;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

identifier_type!(
    /// Stable identifier of an audio processing chain.
    ///
    /// Identifiers are lowercase ASCII slugs (`a-z`, `0-9`, `-`, `_`) and are
    /// never display names. The grammar keeps them safe as JSON map keys and
    /// as suffixes of deterministic PipeWire node names.
    ChainId,
    "chain"
);

identifier_type!(
    /// Stable identifier of a workspace.
    WorkspaceId,
    "workspace"
);

identifier_type!(
    /// Stable identity of a versioned preset document.
    PresetId,
    "preset"
);

identifier_type!(
    /// Stable identifier of a recording tap declared in a routing plan.
    TapId,
    "tap"
);

impl ChainId {
    /// Canonical chain id for the Input processing chain.
    pub fn input() -> Self {
        Self("input".to_owned())
    }

    /// Canonical chain id for the Output processing chain.
    pub fn output() -> Self {
        Self("output".to_owned())
    }
}

impl Default for WorkspaceId {
    fn default() -> Self {
        Self("default".to_owned())
    }
}

/// Operating mode of a SONORA workspace.
///
/// Input and Output may each own an independent processing chain. Players is
/// the shared playback aggregation bus, and Recorders represents capture
/// views/taps; neither Players nor Recorders owns a processing chain.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Input,
    /// Default mode, matching the legacy shared chain edited by the Output
    /// tab of the existing UI.
    #[default]
    Output,
    Players,
    Recorders,
}

impl Mode {
    /// All supported modes in their stable declaration order.
    pub const ALL: [Self; 4] = [Self::Input, Self::Output, Self::Players, Self::Recorders];

    /// Stable serialization identifier, independent of UI labels.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
            Self::Players => "players",
            Self::Recorders => "recorders",
        }
    }

    /// Whether this mode can own a processing chain.
    pub const fn owns_chain(self) -> bool {
        matches!(self, Self::Input | Self::Output)
    }

    /// Canonical chain id for chain-owning modes (`None` for Players/Recorders).
    pub fn chain_id(self) -> Option<ChainId> {
        match self {
            Self::Input => Some(ChainId::input()),
            Self::Output => Some(ChainId::output()),
            Self::Players | Self::Recorders => None,
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Mode-specific ownership configuration inside a workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeConfig {
    pub enabled: bool,
    /// Chains owned by this mode. Must be empty for Players and Recorders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chains: Vec<ChainId>,
    /// Chain the mode currently edits/processes, if one is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_chain: Option<ChainId>,
}

impl ModeConfig {
    pub fn new(enabled: bool, chains: Vec<ChainId>, active_chain: Option<ChainId>) -> Self {
        Self {
            enabled,
            chains,
            active_chain,
        }
    }

    /// Validate ownership rules for the given mode.
    pub fn validate(&self, mode: Mode) -> Result<(), DomainError> {
        if !mode.owns_chain() {
            if !self.chains.is_empty() || self.active_chain.is_some() {
                return Err(DomainError::ModeDoesNotOwnChain(mode));
            }
            return Ok(());
        }

        let mut seen = BTreeSet::new();
        for chain in &self.chains {
            if !seen.insert(chain) {
                return Err(DomainError::DuplicateModeChain {
                    mode,
                    chain: chain.clone(),
                });
            }
        }
        if let Some(active) = &self.active_chain {
            if !seen.contains(active) {
                return Err(DomainError::ActiveChainNotInMode {
                    mode,
                    chain: active.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Node identities and ownership of one processing chain.
///
/// The legacy names [`SINK_NODE`] and [`SOURCE_NODE`] remain available through
/// [`ChainEndpointSpec::legacy`]. Additional chains use deterministic names
/// derived from their [`ChainId`] through
/// [`ChainEndpointSpec::generated_node_names`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChainEndpointSpec {
    pub chain_id: ChainId,
    pub mode: Mode,
    pub input_node: String,
    pub output_node: String,
}

impl ChainEndpointSpec {
    /// Construct a spec and validate mode ownership and node naming.
    pub fn new(
        chain_id: ChainId,
        mode: Mode,
        input_node: String,
        output_node: String,
    ) -> Result<Self, DomainError> {
        let spec = Self {
            chain_id,
            mode,
            input_node,
            output_node,
        };
        spec.validate()?;
        Ok(spec)
    }

    /// Deterministic node names for a non-legacy chain.
    ///
    /// The legacy pair is `sonora.effects.input` / `sonora.effects.output` and
    /// has no suffix. Every generated name appends `.<chain_id>`, so the two
    /// sets can never collide and no global counter is required.
    pub fn generated_node_names(chain_id: &ChainId) -> (String, String) {
        (
            format!("{SINK_NODE}.{chain_id}"),
            format!("{SOURCE_NODE}.{chain_id}"),
        )
    }

    /// Build a chain using deterministic, non-legacy node names.
    pub fn generated(chain_id: ChainId, mode: Mode) -> Result<Self, DomainError> {
        if !mode.owns_chain() {
            return Err(DomainError::ModeDoesNotOwnChain(mode));
        }
        let (input_node, output_node) = Self::generated_node_names(&chain_id);
        Self::new(chain_id, mode, input_node, output_node)
    }

    /// Build the chain that preserves the legacy node pair.
    ///
    /// Legacy names are a workspace-wide pair, so a workspace may only contain
    /// one such chain. [`Workspace::default`] assigns it to the Output chain,
    /// matching the legacy shared chain edited by the current UI.
    pub fn legacy(mode: Mode) -> Result<Self, DomainError> {
        let chain_id = mode
            .chain_id()
            .ok_or(DomainError::ModeDoesNotOwnChain(mode))?;
        Self::new(chain_id, mode, SINK_NODE.to_owned(), SOURCE_NODE.to_owned())
    }

    /// Whether this chain claims the legacy node pair.
    pub fn uses_legacy_names(&self) -> bool {
        self.input_node == SINK_NODE && self.output_node == SOURCE_NODE
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if !self.mode.owns_chain() {
            return Err(DomainError::ModeDoesNotOwnChain(self.mode));
        }
        validate_node_name(&self.input_node)?;
        validate_node_name(&self.output_node)?;
        if self.input_node == self.output_node {
            return Err(DomainError::DuplicateNodeName(self.input_node.clone()));
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for ChainEndpointSpec {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            chain_id: ChainId,
            mode: Mode,
            input_node: String,
            output_node: String,
        }

        let wire = Wire::deserialize(deserializer)?;
        Self::new(wire.chain_id, wire.mode, wire.input_node, wire.output_node)
            .map_err(serde::de::Error::custom)
    }
}

/// A source or destination endpoint referenced by a [`RoutingPlan`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RoutingEndpoint {
    /// Capture device; `None` is the system default input.
    InputDevice {
        #[serde(skip_serializing_if = "Option::is_none")]
        node: Option<String>,
    },
    /// Playback device; `None` is the system default output.
    OutputDevice {
        #[serde(skip_serializing_if = "Option::is_none")]
        node: Option<String>,
    },
    /// Input side of a processing chain.
    ChainInput { chain_id: ChainId },
    /// Output side of a processing chain.
    ChainOutput { chain_id: ChainId },
    /// Shared playback bus (Players mode); may aggregate playback and feed
    /// outputs, monitors or recording taps.
    PlaybackBus,
    /// Monitoring destination.
    Monitor,
    /// A capture tap that Recorders can attach to.
    RecordingTap { tap_id: TapId },
}

impl<'de> Deserialize<'de> for RoutingEndpoint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct EndpointVisitor;

        impl<'de> Visitor<'de> for EndpointVisitor {
            type Value = RoutingEndpoint;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a routing endpoint object tagged with `kind`")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut kind: Option<String> = None;
                let mut node: Option<Option<String>> = None;
                let mut chain_id: Option<ChainId> = None;
                let mut tap_id: Option<TapId> = None;

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "kind" => {
                            if kind.is_some() {
                                return Err(de::Error::duplicate_field("kind"));
                            }
                            kind = Some(map.next_value()?);
                        }
                        "node" => {
                            if node.is_some() {
                                return Err(de::Error::duplicate_field("node"));
                            }
                            node = Some(map.next_value()?);
                        }
                        "chain_id" => {
                            if chain_id.is_some() {
                                return Err(de::Error::duplicate_field("chain_id"));
                            }
                            chain_id = Some(map.next_value()?);
                        }
                        "tap_id" => {
                            if tap_id.is_some() {
                                return Err(de::Error::duplicate_field("tap_id"));
                            }
                            tap_id = Some(map.next_value()?);
                        }
                        other => {
                            return Err(de::Error::unknown_field(
                                other,
                                &["kind", "node", "chain_id", "tap_id"],
                            ));
                        }
                    }
                }

                let kind = kind.ok_or_else(|| de::Error::missing_field("kind"))?;
                match kind.as_str() {
                    "input_device" | "output_device" => {
                        if chain_id.is_some() {
                            return Err(de::Error::unknown_field("chain_id", &["kind", "node"]));
                        }
                        if tap_id.is_some() {
                            return Err(de::Error::unknown_field("tap_id", &["kind", "node"]));
                        }
                        let node = node.flatten();
                        if kind == "input_device" {
                            Ok(Self::Value::InputDevice { node })
                        } else {
                            Ok(Self::Value::OutputDevice { node })
                        }
                    }
                    "chain_input" | "chain_output" => {
                        if node.is_some() {
                            return Err(de::Error::unknown_field("node", &["kind", "chain_id"]));
                        }
                        if tap_id.is_some() {
                            return Err(de::Error::unknown_field("tap_id", &["kind", "chain_id"]));
                        }
                        let chain_id =
                            chain_id.ok_or_else(|| de::Error::missing_field("chain_id"))?;
                        if kind == "chain_input" {
                            Ok(Self::Value::ChainInput { chain_id })
                        } else {
                            Ok(Self::Value::ChainOutput { chain_id })
                        }
                    }
                    "playback_bus" | "monitor" => {
                        if node.is_some() {
                            return Err(de::Error::unknown_field("node", &["kind"]));
                        }
                        if chain_id.is_some() {
                            return Err(de::Error::unknown_field("chain_id", &["kind"]));
                        }
                        if tap_id.is_some() {
                            return Err(de::Error::unknown_field("tap_id", &["kind"]));
                        }
                        if kind == "playback_bus" {
                            Ok(Self::Value::PlaybackBus)
                        } else {
                            Ok(Self::Value::Monitor)
                        }
                    }
                    "recording_tap" => {
                        if node.is_some() {
                            return Err(de::Error::unknown_field("node", &["kind", "tap_id"]));
                        }
                        if chain_id.is_some() {
                            return Err(de::Error::unknown_field("chain_id", &["kind", "tap_id"]));
                        }
                        let tap_id = tap_id.ok_or_else(|| de::Error::missing_field("tap_id"))?;
                        Ok(Self::Value::RecordingTap { tap_id })
                    }
                    other => Err(de::Error::unknown_variant(
                        other,
                        &[
                            "input_device",
                            "output_device",
                            "chain_input",
                            "chain_output",
                            "playback_bus",
                            "monitor",
                            "recording_tap",
                        ],
                    )),
                }
            }
        }

        deserializer.deserialize_map(EndpointVisitor)
    }
}

impl RoutingEndpoint {
    /// Stable serialization kind, also used in validation errors.
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::InputDevice { .. } => "input_device",
            Self::OutputDevice { .. } => "output_device",
            Self::ChainInput { .. } => "chain_input",
            Self::ChainOutput { .. } => "chain_output",
            Self::PlaybackBus => "playback_bus",
            Self::Monitor => "monitor",
            Self::RecordingTap { .. } => "recording_tap",
        }
    }

    /// Whether this endpoint can be the source of a route.
    pub const fn can_source(&self) -> bool {
        matches!(
            self,
            Self::InputDevice { .. } | Self::ChainOutput { .. } | Self::PlaybackBus
        )
    }

    /// Whether this endpoint can be the destination of a route.
    pub const fn can_destination(&self) -> bool {
        matches!(
            self,
            Self::OutputDevice { .. }
                | Self::ChainInput { .. }
                | Self::PlaybackBus
                | Self::Monitor
                | Self::RecordingTap { .. }
        )
    }

    fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::InputDevice { node: Some(node) } | Self::OutputDevice { node: Some(node) } => {
                validate_node_name(node)
            }
            _ => Ok(()),
        }
    }

    fn chain_id(&self) -> Option<&ChainId> {
        match self {
            Self::ChainInput { chain_id } | Self::ChainOutput { chain_id } => Some(chain_id),
            _ => None,
        }
    }
}

/// One directed link between two routing endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub source: RoutingEndpoint,
    pub destination: RoutingEndpoint,
}

impl Route {
    pub fn new(source: RoutingEndpoint, destination: RoutingEndpoint) -> Self {
        Self {
            source,
            destination,
        }
    }
}

/// Routing relationships for one mode.
///
/// Fan-out (one source to several destinations) and summing (several sources
/// into one destination) are allowed; only duplicate edges are rejected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoutingPlan {
    pub mode: Mode,
    pub routes: Vec<Route>,
}

impl RoutingPlan {
    pub fn new(mode: Mode, routes: Vec<Route>) -> Result<Self, DomainError> {
        let plan = Self { mode, routes };
        plan.validate()?;
        Ok(plan)
    }

    /// Validate directions, self-routes and duplicate edges.
    ///
    /// Chain existence and cross-mode references are validated by
    /// [`Workspace::validate`], because a plan alone does not know the chains.
    pub fn validate(&self) -> Result<(), DomainError> {
        let mut seen: Vec<&Route> = Vec::new();
        for route in &self.routes {
            route.source.validate()?;
            route.destination.validate()?;
            if route.source == route.destination {
                return Err(DomainError::RouteSourceEqualsDestination {
                    mode: self.mode,
                    endpoint: route.source.kind_name(),
                });
            }
            if !route.source.can_source() {
                return Err(DomainError::EndpointCannotSource {
                    mode: self.mode,
                    endpoint: route.source.kind_name(),
                });
            }
            if !route.destination.can_destination() {
                return Err(DomainError::EndpointCannotDestination {
                    mode: self.mode,
                    endpoint: route.destination.kind_name(),
                });
            }
            if seen.contains(&route) {
                return Err(DomainError::DuplicateRoute {
                    mode: self.mode,
                    source: route.source.clone(),
                    destination: route.destination.clone(),
                });
            }
            seen.push(route);
        }
        Ok(())
    }

    fn chain_ids(&self) -> impl Iterator<Item = &ChainId> {
        self.routes.iter().flat_map(|route| {
            route
                .source
                .chain_id()
                .into_iter()
                .chain(route.destination.chain_id())
        })
    }
}

impl<'de> Deserialize<'de> for RoutingPlan {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            mode: Mode,
            routes: Vec<Route>,
        }

        let wire = Wire::deserialize(deserializer)?;
        Self::new(wire.mode, wire.routes).map_err(serde::de::Error::custom)
    }
}

/// A workspace: identity, active mode, mode configurations, owned chains and
/// routing plans. It deliberately holds no runtime/UI state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub active_mode: Mode,
    pub modes: BTreeMap<Mode, ModeConfig>,
    pub chains: BTreeMap<ChainId, ChainEndpointSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routing: Vec<RoutingPlan>,
    #[serde(default, skip_serializing_if = "Metadata::is_empty")]
    pub metadata: Metadata,
}

impl Default for Workspace {
    fn default() -> Self {
        let input_id = ChainId::input();
        let output_id = ChainId::output();
        let (input_node, output_node) = ChainEndpointSpec::generated_node_names(&input_id);

        let mut modes = BTreeMap::new();
        modes.insert(
            Mode::Input,
            ModeConfig::new(true, vec![input_id.clone()], Some(input_id.clone())),
        );
        modes.insert(
            Mode::Output,
            ModeConfig::new(true, vec![output_id.clone()], Some(output_id.clone())),
        );
        modes.insert(Mode::Players, ModeConfig::new(true, Vec::new(), None));
        modes.insert(Mode::Recorders, ModeConfig::new(true, Vec::new(), None));

        let mut chains = BTreeMap::new();
        chains.insert(
            input_id.clone(),
            ChainEndpointSpec {
                chain_id: input_id,
                mode: Mode::Input,
                input_node,
                output_node,
            },
        );
        chains.insert(
            output_id.clone(),
            ChainEndpointSpec {
                chain_id: output_id,
                mode: Mode::Output,
                input_node: SINK_NODE.to_owned(),
                output_node: SOURCE_NODE.to_owned(),
            },
        );

        Self {
            id: WorkspaceId::default(),
            name: "Default".to_owned(),
            active_mode: Mode::Output,
            modes,
            chains,
            routing: Vec::new(),
            metadata: Metadata::new(),
        }
    }
}

impl Workspace {
    /// Validate all ownership, naming and routing invariants.
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_display_name("workspace", &self.name)?;
        for mode in Mode::ALL {
            if !self.modes.contains_key(&mode) {
                return Err(DomainError::MissingMode(mode));
            }
        }
        for key in self.metadata.keys() {
            validate_metadata_key(key)?;
        }

        let mut node_owners: BTreeMap<&str, &ChainId> = BTreeMap::new();
        for (key, spec) in &self.chains {
            spec.validate()?;
            if spec.chain_id != *key {
                return Err(DomainError::ChainKeyMismatch {
                    key: key.clone(),
                    declared: spec.chain_id.clone(),
                });
            }
            for node in [&spec.input_node, &spec.output_node] {
                if node_owners.insert(node.as_str(), key).is_some() {
                    return Err(DomainError::DuplicateNodeName(node.clone()));
                }
            }
        }

        let mut referenced = BTreeSet::new();
        for (mode, config) in &self.modes {
            config.validate(*mode)?;
            for chain in &config.chains {
                let Some(spec) = self.chains.get(chain) else {
                    return Err(DomainError::MissingChainInWorkspace {
                        mode: *mode,
                        chain: chain.clone(),
                    });
                };
                if spec.mode != *mode {
                    return Err(DomainError::ChainModeMismatch {
                        chain: chain.clone(),
                        mode: *mode,
                        owner: spec.mode,
                    });
                }
                referenced.insert(chain.clone());
            }
        }
        for chain in self.chains.keys() {
            if !referenced.contains(chain) {
                return Err(DomainError::UnownedChain(chain.clone()));
            }
        }

        let mut plan_modes = BTreeSet::new();
        for plan in &self.routing {
            plan.validate()?;
            if !plan_modes.insert(plan.mode) {
                return Err(DomainError::DuplicateRoutingPlan(plan.mode));
            }
            for chain in plan.chain_ids() {
                let Some(spec) = self.chains.get(chain) else {
                    return Err(DomainError::UnknownChainInRouting {
                        mode: plan.mode,
                        chain: chain.clone(),
                    });
                };
                if plan.mode.owns_chain() && spec.mode != plan.mode {
                    return Err(DomainError::CrossModeChainInRouting {
                        plan_mode: plan.mode,
                        chain_mode: spec.mode,
                        chain: chain.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

impl<'de> Deserialize<'de> for Workspace {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            id: WorkspaceId,
            name: String,
            active_mode: Mode,
            modes: BTreeMap<Mode, ModeConfig>,
            chains: BTreeMap<ChainId, ChainEndpointSpec>,
            #[serde(default)]
            routing: Vec<RoutingPlan>,
            #[serde(default)]
            metadata: Metadata,
        }

        let wire = Wire::deserialize(deserializer)?;
        let workspace = Self {
            id: wire.id,
            name: wire.name,
            active_mode: wire.active_mode,
            modes: wire.modes,
            chains: wire.chains,
            routing: wire.routing,
            metadata: wire.metadata,
        };
        workspace.validate().map_err(serde::de::Error::custom)?;
        Ok(workspace)
    }
}

/// Schema version written by [`PresetDocumentV1`].
pub const PRESET_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// The top-level field names owned by [`PresetDocumentV1`]. Extension keys
/// must not collide with these names.
const RESERVED_DOCUMENT_KEYS: [&str; 5] =
    ["schema_version", "id", "workspace_id", "metadata", "preset"];

/// Versioned preset document.
///
/// The legacy [`Preset`] is embedded unchanged in `preset`. The document adds
/// an explicit schema version, a stable identity, optional workspace
/// association, caller metadata and forward-compatible extension fields.
///
/// Unknown top-level fields are captured in `extensions` and re-emitted on
/// serialization, so a newer writer's fields are never silently discarded by
/// an older reader. Fields inside the embedded legacy `Preset` keep the legacy
/// serde contract. A document with an unsupported `schema_version` is
/// rejected rather than guessed.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetDocumentV1 {
    pub schema_version: u32,
    pub id: PresetId,
    pub workspace_id: Option<WorkspaceId>,
    pub metadata: Metadata,
    pub preset: Preset,
    pub extensions: Metadata,
}

impl PresetDocumentV1 {
    /// Current schema version of this document type.
    pub const SCHEMA_VERSION: u32 = PRESET_DOCUMENT_SCHEMA_VERSION;

    /// Create a minimal v1 document around an unchanged legacy preset.
    pub fn new(id: PresetId, preset: Preset) -> Self {
        Self {
            schema_version: Self::SCHEMA_VERSION,
            id,
            workspace_id: None,
            metadata: Metadata::new(),
            preset,
            extensions: Metadata::new(),
        }
    }

    /// Associate this document with a workspace identity.
    pub fn associated_with(mut self, workspace_id: WorkspaceId) -> Self {
        self.workspace_id = Some(workspace_id);
        self
    }

    /// Validate version, metadata keys and extension keys.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.schema_version != Self::SCHEMA_VERSION {
            return Err(DomainError::UnsupportedPresetVersion {
                found: self.schema_version,
            });
        }
        for key in self.metadata.keys() {
            validate_metadata_key(key)?;
        }
        for key in self.extensions.keys() {
            validate_metadata_key(key)?;
            if RESERVED_DOCUMENT_KEYS.contains(&key.as_str()) {
                return Err(DomainError::ReservedExtensionKey(key.clone()));
            }
        }
        Ok(())
    }

    /// Validate that, when associated with a workspace, the identity matches.
    pub fn validate_against_workspace(&self, workspace: &Workspace) -> Result<(), DomainError> {
        self.validate()?;
        if let Some(document_workspace) = &self.workspace_id {
            if document_workspace != &workspace.id {
                return Err(DomainError::WorkspaceAssociationMismatch {
                    document: document_workspace.clone(),
                    workspace: workspace.id.clone(),
                });
            }
        }
        Ok(())
    }
}

impl Serialize for PresetDocumentV1 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.validate().map_err(serde::ser::Error::custom)?;

        #[derive(Serialize)]
        struct Wire<'a> {
            schema_version: u32,
            id: &'a PresetId,
            #[serde(skip_serializing_if = "Option::is_none")]
            workspace_id: &'a Option<WorkspaceId>,
            #[serde(skip_serializing_if = "Metadata::is_empty")]
            metadata: &'a Metadata,
            preset: &'a Preset,
            #[serde(flatten)]
            extensions: &'a Metadata,
        }

        Wire {
            schema_version: self.schema_version,
            id: &self.id,
            workspace_id: &self.workspace_id,
            metadata: &self.metadata,
            preset: &self.preset,
            extensions: &self.extensions,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PresetDocumentV1 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Wire {
            schema_version: u32,
            id: PresetId,
            #[serde(default)]
            workspace_id: Option<WorkspaceId>,
            #[serde(default)]
            metadata: Metadata,
            preset: Preset,
            #[serde(flatten)]
            extensions: Metadata,
        }

        let wire = Wire::deserialize(deserializer)?;
        let document = Self {
            schema_version: wire.schema_version,
            id: wire.id,
            workspace_id: wire.workspace_id,
            metadata: wire.metadata,
            preset: wire.preset,
            extensions: wire.extensions,
        };
        document.validate().map_err(serde::de::Error::custom)?;
        Ok(document)
    }
}
