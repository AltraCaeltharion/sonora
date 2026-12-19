//! Phase 2.1 domain-model and versioned-document tests.
//!
//! These tests exercise only the public `sonora-core` API. They also pin the
//! legacy `Preset` JSON contract with golden fixtures so the new domain model
//! cannot silently change the existing format.

use std::collections::BTreeMap;
use std::str::FromStr;

use serde_json::{Value, json};
use sonora_core::{
    ChainEndpointSpec, ChainId, DomainError, ExtraKind, Mode, ModeConfig, MonitorConfig,
    PRESET_DOCUMENT_SCHEMA_VERSION, Preset, PresetDocumentV1, PresetId, Route, RoutingEndpoint,
    RoutingPlan, SINK_NODE, SOURCE_NODE, TapId, Workspace, WorkspaceId,
};

const LEGACY_DEFAULT: &str = include_str!("fixtures/legacy-preset-default.json");
const LEGACY_ALL_KINDS: &str = include_str!("fixtures/legacy-preset-all-kinds.json");
const LEGACY_NO_EXTRAS: &str = include_str!("fixtures/legacy-preset-no-extras.json");

fn workspace() -> Workspace {
    Workspace::default()
}

fn chain_id(value: &str) -> ChainId {
    ChainId::new(value).expect("test chain id must be valid")
}

fn preset_id(value: &str) -> PresetId {
    PresetId::new(value).expect("test preset id must be valid")
}

fn tap_id(value: &str) -> TapId {
    TapId::new(value).expect("test tap id must be valid")
}

// ---------------------------------------------------------------------------
// Mode
// ---------------------------------------------------------------------------

#[test]
fn mode_serializes_stable_names_and_defaults_to_output() {
    assert_eq!(Mode::default(), Mode::Output);
    assert_eq!(serde_json::to_string(&Mode::Input).unwrap(), "\"input\"");
    assert_eq!(serde_json::to_string(&Mode::Output).unwrap(), "\"output\"");
    assert_eq!(
        serde_json::to_string(&Mode::Players).unwrap(),
        "\"players\""
    );
    assert_eq!(
        serde_json::to_string(&Mode::Recorders).unwrap(),
        "\"recorders\""
    );
    for mode in Mode::ALL {
        assert_eq!(
            mode.id(),
            serde_json::to_value(mode).unwrap().as_str().unwrap()
        );
        assert_eq!(
            serde_json::from_str::<Mode>(&format!("\"{}\"", mode.id())).unwrap(),
            mode
        );
    }
    assert!(serde_json::from_str::<Mode>("\"monitor\"").is_err());
}

#[test]
fn only_input_and_output_own_chains() {
    assert!(Mode::Input.owns_chain());
    assert!(Mode::Output.owns_chain());
    assert!(!Mode::Players.owns_chain());
    assert!(!Mode::Recorders.owns_chain());

    assert_eq!(Mode::Input.chain_id(), Some(ChainId::input()));
    assert_eq!(Mode::Output.chain_id(), Some(ChainId::output()));
    assert_eq!(Mode::Players.chain_id(), None);
    assert_eq!(Mode::Recorders.chain_id(), None);
}

// ---------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------

#[test]
fn chain_id_validates_grammar_and_round_trips() {
    for valid in ["a", "input", "chain-1", "chain_2", "9lives"] {
        let id = ChainId::new(valid).unwrap();
        assert_eq!(id.as_str(), valid);
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{valid}\""));
        assert_eq!(serde_json::from_str::<ChainId>(&json).unwrap(), id);
        assert_eq!(ChainId::from_str(valid).unwrap(), id);
    }

    let max = "a".repeat(ChainId::MAX_LEN);
    assert_eq!(ChainId::new(max.clone()).unwrap().as_str(), max);

    let too_long = "a".repeat(ChainId::MAX_LEN + 1);
    let invalid = [
        "",
        " ",
        "Input",
        "with space",
        "bad/key",
        "bad.dot",
        "-leading",
        "é",
        "chain\n",
        too_long.as_str(),
    ];
    for value in invalid {
        let error = ChainId::new(value).unwrap_err();
        assert!(
            matches!(error, DomainError::InvalidIdentifier { kind: "chain", .. }),
            "unexpected error for {value:?}: {error}"
        );
        assert!(serde_json::from_value::<ChainId>(json!(value)).is_err());
    }
}

#[test]
fn other_identifiers_share_validation() {
    assert_eq!(WorkspaceId::default().as_str(), "default");
    assert_eq!(PresetId::new("preset-01").unwrap().as_str(), "preset-01");
    assert_eq!(TapId::new("capture_1").unwrap().as_str(), "capture_1");
    assert!(PresetId::new("Bad Id").is_err());
    assert!(TapId::new("").is_err());
    assert!(WorkspaceId::new("UPPER").is_err());
}

// ---------------------------------------------------------------------------
// ChainEndpointSpec
// ---------------------------------------------------------------------------

#[test]
fn legacy_and_generated_node_names_are_stable_and_distinct() {
    assert_eq!(SINK_NODE, "sonora.effects.input");
    assert_eq!(SOURCE_NODE, "sonora.effects.output");

    let legacy = ChainEndpointSpec::legacy(Mode::Output).unwrap();
    assert_eq!(legacy.chain_id, ChainId::output());
    assert_eq!(legacy.input_node, "sonora.effects.input");
    assert_eq!(legacy.output_node, "sonora.effects.output");
    assert!(legacy.uses_legacy_names());
    legacy.validate().unwrap();

    let input = ChainEndpointSpec::generated(ChainId::input(), Mode::Input).unwrap();
    let (expected_input, expected_output) =
        ChainEndpointSpec::generated_node_names(&ChainId::input());
    assert_eq!(input.input_node, expected_input);
    assert_eq!(input.output_node, expected_output);
    assert_eq!(input.input_node, "sonora.effects.input.input");
    assert_eq!(input.output_node, "sonora.effects.output.input");
    assert!(!input.uses_legacy_names());
    input.validate().unwrap();

    // Deterministic: the same id always yields the same names, and different
    // ids never collide.
    let again = ChainEndpointSpec::generated(ChainId::input(), Mode::Input).unwrap();
    assert_eq!(input, again);
    let other = ChainEndpointSpec::generated(chain_id("vocal"), Mode::Input).unwrap();
    assert_ne!(input.input_node, other.input_node);
    assert_ne!(input.output_node, other.output_node);
    assert_ne!(other.input_node, legacy.input_node);
    assert_ne!(other.output_node, legacy.output_node);
}

#[test]
fn chain_endpoint_spec_rejects_bad_ownership_and_names() {
    assert!(matches!(
        ChainEndpointSpec::legacy(Mode::Players),
        Err(DomainError::ModeDoesNotOwnChain(Mode::Players))
    ));
    assert!(matches!(
        ChainEndpointSpec::generated(chain_id("x"), Mode::Recorders),
        Err(DomainError::ModeDoesNotOwnChain(Mode::Recorders))
    ));
    assert!(matches!(
        ChainEndpointSpec::new(
            chain_id("x"),
            Mode::Input,
            "same".to_owned(),
            "same".to_owned()
        ),
        Err(DomainError::DuplicateNodeName(_))
    ));
    for invalid in ["", "has space", ".leading", "non-ascii-é", "bad/slash"] {
        assert!(
            matches!(
                ChainEndpointSpec::new(
                    chain_id("x"),
                    Mode::Input,
                    invalid.to_owned(),
                    "valid.output".to_owned()
                ),
                Err(DomainError::InvalidNodeName { .. })
            ),
            "expected invalid node name for {invalid:?}"
        );
    }

    let spec = ChainEndpointSpec::legacy(Mode::Output).unwrap();
    let mut value = serde_json::to_value(&spec).unwrap();
    value["mode"] = json!("players");
    assert!(serde_json::from_value::<ChainEndpointSpec>(value).is_err());

    let mut value = serde_json::to_value(&spec).unwrap();
    value["input_node"] = json!("");
    assert!(serde_json::from_value::<ChainEndpointSpec>(value).is_err());

    let mut value = serde_json::to_value(&spec).unwrap();
    value["output_node"] = value["input_node"].clone();
    assert!(serde_json::from_value::<ChainEndpointSpec>(value).is_err());
}

// ---------------------------------------------------------------------------
// Workspace and ModeConfig
// ---------------------------------------------------------------------------

#[test]
fn default_workspace_is_valid_and_round_trips() {
    let ws = workspace();
    ws.validate().unwrap();
    assert_eq!(ws.active_mode, Mode::Output);
    assert_eq!(ws.modes.len(), Mode::ALL.len());
    assert_eq!(ws.chains.len(), 2);
    assert!(ws.metadata.is_empty());
    assert!(ws.routing.is_empty());

    // Input owns its own generated chain; Output owns the legacy pair.
    let input_chain = &ws.chains[&ChainId::input()];
    assert_eq!(input_chain.mode, Mode::Input);
    assert!(!input_chain.uses_legacy_names());
    let output_chain = &ws.chains[&ChainId::output()];
    assert_eq!(output_chain.mode, Mode::Output);
    assert!(output_chain.uses_legacy_names());
    assert!(ws.modes[&Mode::Players].chains.is_empty());
    assert!(ws.modes[&Mode::Recorders].chains.is_empty());

    let json = serde_json::to_string(&ws).unwrap();
    let restored: Workspace = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, ws);
    assert_eq!(serde_json::to_string(&restored).unwrap(), json);
}

#[test]
fn workspace_rejects_missing_modes_and_invalid_names_or_metadata() {
    let mut ws = workspace();
    ws.modes.remove(&Mode::Players);
    assert!(matches!(
        ws.validate(),
        Err(DomainError::MissingMode(Mode::Players))
    ));

    let mut ws = workspace();
    ws.name = "   ".to_owned();
    assert!(matches!(
        ws.validate(),
        Err(DomainError::InvalidName { .. })
    ));

    let mut ws = workspace();
    ws.name = "bad\nname".to_owned();
    assert!(matches!(
        ws.validate(),
        Err(DomainError::InvalidName { .. })
    ));

    let mut ws = workspace();
    ws.name = "x".repeat(129);
    assert!(matches!(
        ws.validate(),
        Err(DomainError::InvalidName { .. })
    ));

    let mut ws = workspace();
    ws.metadata.insert("bad\nkey".to_owned(), json!(1));
    assert!(matches!(
        ws.validate(),
        Err(DomainError::InvalidMetadataKey(_))
    ));

    let mut ws = workspace();
    ws.metadata.insert("  ".to_owned(), json!(1));
    assert!(matches!(
        ws.validate(),
        Err(DomainError::InvalidMetadataKey(_))
    ));
}

#[test]
fn players_and_recorders_cannot_own_chains_or_active_chains() {
    for mode in [Mode::Players, Mode::Recorders] {
        let mut ws = workspace();
        ws.modes
            .get_mut(&mode)
            .unwrap()
            .chains
            .push(ChainId::input());
        assert!(matches!(
            ws.validate(),
            Err(DomainError::ModeDoesNotOwnChain(owner)) if owner == mode
        ));

        let mut ws = workspace();
        ws.modes.get_mut(&mode).unwrap().active_chain = Some(ChainId::input());
        assert!(matches!(
            ws.validate(),
            Err(DomainError::ModeDoesNotOwnChain(owner)) if owner == mode
        ));
    }
}

#[test]
fn workspace_validates_mode_chain_ownership() {
    let mut ws = workspace();
    ws.modes
        .get_mut(&Mode::Input)
        .unwrap()
        .chains
        .push(ChainId::input());
    assert!(matches!(
        ws.validate(),
        Err(DomainError::DuplicateModeChain {
            mode: Mode::Input,
            ..
        })
    ));

    let mut ws = workspace();
    ws.modes.get_mut(&Mode::Input).unwrap().active_chain = Some(ChainId::output());
    assert!(matches!(
        ws.validate(),
        Err(DomainError::ActiveChainNotInMode {
            mode: Mode::Input,
            ..
        })
    ));

    let mut ws = workspace();
    ws.modes
        .get_mut(&Mode::Input)
        .unwrap()
        .chains
        .push(chain_id("missing"));
    assert!(matches!(
        ws.validate(),
        Err(DomainError::MissingChainInWorkspace {
            mode: Mode::Input,
            ..
        })
    ));

    let mut ws = workspace();
    let extra = ChainEndpointSpec::generated(chain_id("extra"), Mode::Input).unwrap();
    ws.chains.insert(chain_id("extra"), extra);
    assert!(matches!(
        ws.validate(),
        Err(DomainError::UnownedChain(chain)) if chain.as_str() == "extra"
    ));

    let mut ws = workspace();
    let spec = ws.chains[&ChainId::input()].clone();
    ws.chains.insert(chain_id("aaa"), spec);
    assert!(matches!(
        ws.validate(),
        Err(DomainError::ChainKeyMismatch { key, declared })
            if key.as_str() == "aaa" && declared == ChainId::input()
    ));

    let mut ws = workspace();
    let input_mode = ws.modes.get_mut(&Mode::Input).unwrap();
    input_mode.chains = vec![ChainId::output()];
    input_mode.active_chain = Some(ChainId::output());
    assert!(matches!(
        ws.validate(),
        Err(DomainError::ChainModeMismatch {
            chain,
            mode: Mode::Input,
            owner: Mode::Output,
        }) if chain == ChainId::output()
    ));

    let mut ws = workspace();
    let duplicate = ChainEndpointSpec::new(
        chain_id("extra"),
        Mode::Input,
        SINK_NODE.to_owned(),
        "sonora.effects.output.extra".to_owned(),
    )
    .unwrap();
    ws.chains.insert(chain_id("extra"), duplicate);
    assert!(matches!(
        ws.validate(),
        Err(DomainError::DuplicateNodeName(name)) if name == SINK_NODE
    ));
}

#[test]
fn mode_config_validation_is_available_standalone() {
    ModeConfig::new(true, vec![ChainId::input()], Some(ChainId::input()))
        .validate(Mode::Input)
        .unwrap();
    ModeConfig::new(true, Vec::new(), None)
        .validate(Mode::Players)
        .unwrap();
    assert!(matches!(
        ModeConfig::new(true, vec![ChainId::input()], Some(ChainId::output()))
            .validate(Mode::Output),
        Err(DomainError::ActiveChainNotInMode {
            mode: Mode::Output,
            ..
        })
    ));
    assert!(matches!(
        ModeConfig::new(true, vec![ChainId::input()], None).validate(Mode::Players),
        Err(DomainError::ModeDoesNotOwnChain(Mode::Players))
    ));
}

#[test]
fn workspace_serde_rejects_invalid_structures_and_unknown_fields() {
    let ws = workspace();
    let value = serde_json::to_value(&ws).unwrap();

    let mut with_unknown = value.clone();
    with_unknown["future_field"] = json!("must not be silently dropped");
    assert!(serde_json::from_value::<Workspace>(with_unknown).is_err());

    let mut missing_mode = value.clone();
    missing_mode["modes"]
        .as_object_mut()
        .unwrap()
        .remove("players");
    assert!(serde_json::from_value::<Workspace>(missing_mode).is_err());

    let mut invalid_name = value;
    invalid_name["name"] = json!("");
    assert!(serde_json::from_value::<Workspace>(invalid_name).is_err());
}

// ---------------------------------------------------------------------------
// RoutingPlan
// ---------------------------------------------------------------------------

#[test]
fn routing_plan_serializes_endpoints_and_round_trips() {
    let input = ChainId::input();
    let output = ChainId::output();
    let tap = tap_id("capture-1");

    let routes = vec![
        Route::new(
            RoutingEndpoint::InputDevice { node: None },
            RoutingEndpoint::ChainInput {
                chain_id: input.clone(),
            },
        ),
        Route::new(
            RoutingEndpoint::ChainOutput {
                chain_id: input.clone(),
            },
            RoutingEndpoint::PlaybackBus,
        ),
        Route::new(
            RoutingEndpoint::ChainOutput {
                chain_id: output.clone(),
            },
            RoutingEndpoint::PlaybackBus,
        ),
        Route::new(
            RoutingEndpoint::PlaybackBus,
            RoutingEndpoint::OutputDevice {
                node: Some("alsa_output.pci".to_owned()),
            },
        ),
        Route::new(RoutingEndpoint::PlaybackBus, RoutingEndpoint::Monitor),
        Route::new(
            RoutingEndpoint::PlaybackBus,
            RoutingEndpoint::RecordingTap {
                tap_id: tap.clone(),
            },
        ),
    ];

    let plan = RoutingPlan::new(Mode::Players, routes).unwrap();
    let json = serde_json::to_string(&plan).unwrap();
    let restored: RoutingPlan = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, plan);
    assert_eq!(
        serde_json::to_value(&plan).unwrap()["routes"][5]["destination"],
        json!({"kind": "recording_tap", "tap_id": "capture-1"})
    );
    assert_eq!(
        serde_json::to_value(&plan).unwrap()["routes"][2]["source"],
        json!({"kind": "chain_output", "chain_id": "output"})
    );
}

#[test]
fn routing_plan_rejects_invalid_directions_self_routes_and_duplicates() {
    let output = ChainId::output();

    let bad_source = RoutingPlan::new(
        Mode::Output,
        vec![Route::new(
            RoutingEndpoint::Monitor,
            RoutingEndpoint::PlaybackBus,
        )],
    );
    assert!(matches!(
        bad_source,
        Err(DomainError::EndpointCannotSource {
            mode: Mode::Output,
            endpoint: "monitor"
        })
    ));

    let bad_destination = RoutingPlan::new(
        Mode::Output,
        vec![Route::new(
            RoutingEndpoint::InputDevice { node: None },
            RoutingEndpoint::ChainOutput {
                chain_id: output.clone(),
            },
        )],
    );
    assert!(matches!(
        bad_destination,
        Err(DomainError::EndpointCannotDestination {
            mode: Mode::Output,
            endpoint: "chain_output"
        })
    ));

    let self_route = RoutingPlan::new(
        Mode::Players,
        vec![Route::new(
            RoutingEndpoint::PlaybackBus,
            RoutingEndpoint::PlaybackBus,
        )],
    );
    assert!(matches!(
        self_route,
        Err(DomainError::RouteSourceEqualsDestination {
            mode: Mode::Players,
            endpoint: "playback_bus"
        })
    ));

    let duplicate = RoutingPlan::new(
        Mode::Output,
        vec![
            Route::new(
                RoutingEndpoint::ChainOutput {
                    chain_id: output.clone(),
                },
                RoutingEndpoint::OutputDevice { node: None },
            ),
            Route::new(
                RoutingEndpoint::ChainOutput { chain_id: output },
                RoutingEndpoint::OutputDevice { node: None },
            ),
        ],
    );
    assert!(matches!(duplicate, Err(DomainError::DuplicateRoute { .. })));

    let bad_device = RoutingPlan::new(
        Mode::Output,
        vec![Route::new(
            RoutingEndpoint::InputDevice {
                node: Some("bad node".to_owned()),
            },
            RoutingEndpoint::PlaybackBus,
        )],
    );
    assert!(matches!(
        bad_device,
        Err(DomainError::InvalidNodeName { .. })
    ));

    let plan = RoutingPlan::new(
        Mode::Output,
        vec![Route::new(
            RoutingEndpoint::ChainOutput {
                chain_id: ChainId::output(),
            },
            RoutingEndpoint::OutputDevice { node: None },
        )],
    )
    .unwrap();
    let mut value = serde_json::to_value(&plan).unwrap();
    value["routes"][0]["destination"] = json!({"kind": "input_device", "node": null});
    assert!(serde_json::from_value::<RoutingPlan>(value).is_err());

    let mut extra_field = serde_json::to_value(&plan).unwrap();
    extra_field["routes"][0]["destination"] = json!({"kind": "monitor", "node": null});
    assert!(
        serde_json::from_value::<RoutingPlan>(extra_field).is_err(),
        "unit endpoint variants must reject unrelated fields"
    );

    let mut bad_kind = serde_json::to_value(&plan).unwrap();
    bad_kind["routes"][0]["destination"]["kind"] = json!("bogus");
    assert!(serde_json::from_value::<RoutingPlan>(bad_kind).is_err());
}

#[test]
fn workspace_validates_routing_plan_chain_references() {
    let mut ws = workspace();
    ws.routing.push(
        RoutingPlan::new(
            Mode::Players,
            vec![Route::new(
                RoutingEndpoint::ChainOutput {
                    chain_id: chain_id("missing"),
                },
                RoutingEndpoint::PlaybackBus,
            )],
        )
        .unwrap(),
    );
    assert!(matches!(
        ws.validate(),
        Err(DomainError::UnknownChainInRouting {
            mode: Mode::Players,
            chain,
        }) if chain.as_str() == "missing"
    ));

    let mut ws = workspace();
    ws.routing.push(
        RoutingPlan::new(
            Mode::Input,
            vec![Route::new(
                RoutingEndpoint::ChainOutput {
                    chain_id: ChainId::output(),
                },
                RoutingEndpoint::PlaybackBus,
            )],
        )
        .unwrap(),
    );
    assert!(matches!(
        ws.validate(),
        Err(DomainError::CrossModeChainInRouting {
            plan_mode: Mode::Input,
            chain_mode: Mode::Output,
            chain,
        }) if chain == ChainId::output()
    ));

    let mut ws = workspace();
    ws.routing
        .push(RoutingPlan::new(Mode::Players, Vec::new()).unwrap());
    ws.routing
        .push(RoutingPlan::new(Mode::Players, Vec::new()).unwrap());
    assert!(matches!(
        ws.validate(),
        Err(DomainError::DuplicateRoutingPlan(Mode::Players))
    ));
}

#[test]
fn workspace_with_routing_round_trips() {
    let mut ws = workspace();
    let tap = tap_id("capture-1");
    ws.routing.push(
        RoutingPlan::new(
            Mode::Players,
            vec![
                Route::new(
                    RoutingEndpoint::ChainOutput {
                        chain_id: ChainId::input(),
                    },
                    RoutingEndpoint::PlaybackBus,
                ),
                Route::new(
                    RoutingEndpoint::ChainOutput {
                        chain_id: ChainId::output(),
                    },
                    RoutingEndpoint::PlaybackBus,
                ),
                Route::new(
                    RoutingEndpoint::PlaybackBus,
                    RoutingEndpoint::OutputDevice { node: None },
                ),
                Route::new(
                    RoutingEndpoint::PlaybackBus,
                    RoutingEndpoint::RecordingTap { tap_id: tap },
                ),
            ],
        )
        .unwrap(),
    );
    ws.metadata.insert("owner".to_owned(), json!("studio"));
    ws.validate().unwrap();

    let json = serde_json::to_string(&ws).unwrap();
    let restored: Workspace = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, ws);
    assert_eq!(restored.routing.len(), 1);
}

// ---------------------------------------------------------------------------
// PresetDocumentV1
// ---------------------------------------------------------------------------

#[test]
fn preset_document_v1_has_explicit_version_identity_and_embeds_legacy_preset() {
    let doc = PresetDocumentV1::new(preset_id("main-preset"), Preset::default());
    assert_eq!(doc.schema_version, 1);
    assert_eq!(doc.schema_version, PRESET_DOCUMENT_SCHEMA_VERSION);
    doc.validate().unwrap();

    let value = serde_json::to_value(&doc).unwrap();
    let object = value.as_object().unwrap();
    assert_eq!(object["schema_version"], json!(1));
    assert_eq!(object["id"], json!("main-preset"));
    assert_eq!(
        object["preset"],
        serde_json::to_value(Preset::default()).unwrap()
    );
    assert!(!object.contains_key("workspace_id"));
    assert!(!object.contains_key("metadata"));
    assert_eq!(
        object.keys().cloned().collect::<Vec<_>>(),
        ["id", "preset", "schema_version"]
    );
}

#[test]
fn preset_document_v1_preserves_metadata_workspace_and_unknown_fields() {
    let ws = workspace();
    let mut metadata = BTreeMap::new();
    metadata.insert("author".to_owned(), json!("studio"));
    metadata.insert("revision".to_owned(), json!(3));
    let mut extensions = BTreeMap::new();
    extensions.insert("future_flag".to_owned(), json!({"enabled": true}));
    extensions.insert("future_list".to_owned(), json!([1, 2, 3]));

    let doc = PresetDocumentV1 {
        schema_version: 1,
        id: preset_id("main-preset"),
        workspace_id: Some(ws.id.clone()),
        metadata,
        preset: Preset::default(),
        extensions,
    };
    doc.validate().unwrap();
    doc.validate_against_workspace(&ws).unwrap();

    let json = serde_json::to_string(&doc).unwrap();
    let raw: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(raw["workspace_id"], json!("default"));
    assert_eq!(raw["future_flag"], json!({"enabled": true}));
    assert_eq!(raw["future_list"], json!([1, 2, 3]));

    let restored: PresetDocumentV1 = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, doc);
    assert_eq!(
        serde_json::to_string(&restored).unwrap(),
        json,
        "preserving unknown fields must be stable across round trips"
    );
}

#[test]
fn preset_document_v1_rejects_unsupported_versions_and_bad_keys() {
    let mut doc = PresetDocumentV1::new(preset_id("main"), Preset::default());
    doc.schema_version = 2;
    assert_eq!(
        doc.validate(),
        Err(DomainError::UnsupportedPresetVersion { found: 2 })
    );
    assert!(serde_json::to_string(&doc).is_err());

    let mut raw =
        serde_json::to_value(PresetDocumentV1::new(preset_id("main"), Preset::default())).unwrap();
    raw["schema_version"] = json!(2);
    let error = serde_json::from_value::<PresetDocumentV1>(raw).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported preset document version 2")
    );

    let mut doc = PresetDocumentV1::new(preset_id("main"), Preset::default());
    doc.metadata.insert("bad\nkey".to_owned(), json!(1));
    assert!(matches!(
        doc.validate(),
        Err(DomainError::InvalidMetadataKey(_))
    ));
    assert!(serde_json::to_string(&doc).is_err());

    let mut doc = PresetDocumentV1::new(preset_id("main"), Preset::default());
    doc.extensions
        .insert("preset".to_owned(), json!("collision"));
    assert_eq!(
        doc.validate(),
        Err(DomainError::ReservedExtensionKey("preset".to_owned()))
    );
    assert!(serde_json::to_string(&doc).is_err());

    let mut doc = PresetDocumentV1::new(preset_id("main"), Preset::default());
    doc.workspace_id = Some(WorkspaceId::new("other").unwrap());
    assert_eq!(
        doc.validate_against_workspace(&workspace()),
        Err(DomainError::WorkspaceAssociationMismatch {
            document: WorkspaceId::new("other").unwrap(),
            workspace: WorkspaceId::default(),
        })
    );
}

#[test]
fn preset_document_v1_requires_document_fields() {
    for missing in ["schema_version", "id", "preset"] {
        let mut raw =
            serde_json::to_value(PresetDocumentV1::new(preset_id("main"), Preset::default()))
                .unwrap();
        raw.as_object_mut().unwrap().remove(missing);
        assert!(
            serde_json::from_value::<PresetDocumentV1>(raw).is_err(),
            "document without {missing} must be rejected"
        );
    }

    let mut raw =
        serde_json::to_value(PresetDocumentV1::new(preset_id("main"), Preset::default())).unwrap();
    raw["id"] = json!("Invalid Id");
    assert!(serde_json::from_value::<PresetDocumentV1>(raw).is_err());
}

#[test]
fn legacy_preset_and_v1_document_are_distinguishable() {
    let legacy: Value = serde_json::from_str(LEGACY_DEFAULT).unwrap();
    assert!(legacy.get("schema_version").is_none());
    assert!(serde_json::from_value::<PresetDocumentV1>(legacy).is_err());

    let document =
        serde_json::to_value(PresetDocumentV1::new(preset_id("main"), Preset::default())).unwrap();
    assert!(serde_json::from_value::<Preset>(document).is_err());
}

// ---------------------------------------------------------------------------
// Legacy golden fixtures and unchanged contract
// ---------------------------------------------------------------------------

#[test]
fn legacy_default_fixture_round_trips_without_change() {
    let preset: Preset = serde_json::from_str(LEGACY_DEFAULT).unwrap();
    assert_eq!(preset, Preset::default());
    assert_eq!(preset.bands.len(), 10);
    assert_eq!(preset.name, "Default");
    assert_eq!(preset.preamp_db, 0.0);
    assert_eq!(preset.output_gain_db, 0.0);
    assert_eq!(preset.limiter.threshold_db, -1.0);
    assert!(preset.extras.is_empty());

    let reserialized = serde_json::to_string(&preset).unwrap();
    assert_eq!(
        reserialized,
        serde_json::to_string(&Preset::default()).unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(&reserialized).unwrap(),
        serde_json::from_str::<Value>(LEGACY_DEFAULT).unwrap()
    );
    let value: Value = serde_json::from_str(&reserialized).unwrap();
    let keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "bands",
            "extras",
            "limiter",
            "name",
            "output_gain_db",
            "preamp_db"
        ]
    );
}

#[test]
fn legacy_all_kinds_fixture_round_trips_without_change() {
    let preset: Preset = serde_json::from_str(LEGACY_ALL_KINDS).unwrap();
    assert_eq!(preset.name, "All Kinds");
    assert_eq!(preset.preamp_db, -3.5);
    assert_eq!(preset.output_gain_db, 1.25);
    assert_eq!(preset.bands.len(), 6);
    assert_eq!(preset.extras.len(), 7);
    let kinds: Vec<ExtraKind> = preset.extras.iter().map(|extra| extra.kind).collect();
    assert_eq!(
        kinds,
        [
            ExtraKind::Gain,
            ExtraKind::Convolver,
            ExtraKind::Compressor,
            ExtraKind::Limiter,
            ExtraKind::Reverb,
            ExtraKind::NoiseGate,
            ExtraKind::DcBlock,
        ]
    );
    assert_eq!(preset.extras[1].ir.as_deref(), Some("/tmp/ir.wav"));
    assert_eq!(preset.extras[1].ir_norm, 0.5);
    assert!(!preset.extras[2].enabled);

    let reserialized = serde_json::to_string(&preset).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&reserialized).unwrap(),
        serde_json::from_str::<Value>(LEGACY_ALL_KINDS).unwrap()
    );
}

#[test]
fn legacy_no_extras_fixture_keeps_documented_default_behavior() {
    let preset: Preset = serde_json::from_str(LEGACY_NO_EXTRAS).unwrap();
    assert!(preset.extras.is_empty());
    assert_eq!(preset.bands, Preset::default().bands);
    assert_eq!(preset.limiter, Preset::default().limiter);

    // The documented legacy behavior: parsing succeeds and `extras: []` is
    // added on serialization, so the canonical JSON changes exactly that way.
    let value = serde_json::to_value(&preset).unwrap();
    assert_eq!(value["extras"], json!([]));
    let mut original: Value = serde_json::from_str(LEGACY_NO_EXTRAS).unwrap();
    original["extras"] = json!([]);
    assert_eq!(value, original);
}

#[test]
fn legacy_unknown_fields_keep_documented_lossy_behavior() {
    let mut value: Value = serde_json::from_str(LEGACY_DEFAULT).unwrap();
    value["future_field"] = json!("legacy serde drops this");
    value["limiter"]["future_limiter_field"] = json!(true);

    let preset: Preset = serde_json::from_value(value).unwrap();
    let reserialized = serde_json::to_value(&preset).unwrap();
    assert!(reserialized.get("future_field").is_none());
    assert!(
        reserialized["limiter"]
            .get("future_limiter_field")
            .is_none()
    );
}

#[test]
fn legacy_required_fields_and_enum_contracts_are_unchanged() {
    let base: Value = serde_json::from_str(LEGACY_DEFAULT).unwrap();
    for missing in ["name", "preamp_db", "output_gain_db", "bands", "limiter"] {
        let mut value = base.clone();
        value.as_object_mut().unwrap().remove(missing);
        assert!(
            serde_json::from_value::<Preset>(value).is_err(),
            "legacy Preset must still require {missing}"
        );
    }

    let mut bad_kind = base.clone();
    bad_kind["bands"][0]["kind"] = json!("notch");
    assert!(serde_json::from_value::<Preset>(bad_kind).is_err());

    let mut bad_extra_kind = base.clone();
    bad_extra_kind["extras"] = json!([{
        "id": 1,
        "kind": "magic",
        "enabled": true
    }]);
    assert!(serde_json::from_value::<Preset>(bad_extra_kind).is_err());

    let mut minimal_extra = base;
    minimal_extra["extras"] = json!([{
        "id": 9,
        "kind": "compressor",
        "enabled": true
    }]);
    let preset: Preset = serde_json::from_value(minimal_extra).unwrap();
    assert_eq!(preset.extras[0].ir_norm, 1.0);
    assert_eq!(preset.extras[0].ratio, 1.0);
    assert_eq!(preset.extras[0].gain_db, 0.0);

    // Existing monitor config deserialization stays as it was.
    let monitor: MonitorConfig = serde_json::from_value(json!({
        "mode": "off",
        "gain": 0.5,
        "shape": "sine",
        "frequency": 440.0
    }))
    .unwrap();
    assert!(monitor.device.is_none());
}
