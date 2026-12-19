//! Turns telemetry frames into the JSON the UI reads, using CIG's field catalog so values,
//! units and warning levels match the official Telemetry Viewer and StarDeck.

use std::collections::BTreeMap;

use sc_field_catalog::{format, Access, FieldDef, Kind, Limits, Surface, Value, FIELDS};
use sc_telemetry_client::ContractLatch;
use sc_telemetry_proto::v1::{QuantumTravelState, TelemetryStreamResponse};
use serde::Serialize;

/// One field reading. Short keys: this is sent many times a second.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Reading {
    /// Display text from the catalog formatter (English, with unit).
    pub x: String,
    /// Number in display units, when the value is numeric and known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<f64>,
    /// Upper bound of a gauge, in display units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub m: Option<f64>,
    /// Boolean state (bools and availability tri-states).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<bool>,
    /// Enum member name (e.g. `DEPLOYED`), or `NI` for a setting the ship doesn't have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub e: Option<String>,
    /// Plain string value (ship name, location...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s: Option<String>,
    /// Warning level: `warning`, `danger` or `critical`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub l: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Place {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Location {
    /// System first, local place last.
    pub hierarchy: Vec<Place>,
    pub jurisdiction: Option<Place>,
    pub armistice: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Quantum {
    pub state: String,
    pub destination: Option<Place>,
    pub eta_seconds: Option<f32>,
    pub remaining_m: Option<f64>,
    pub spool: f32,
    pub calibration: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Contract {
    pub revision: u32,
    pub id: String,
    pub title: String,
    pub giver: String,
    pub objective: Option<String>,
    pub completed: u32,
    pub total: u32,
    pub ends_at_unix_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub fields: BTreeMap<&'static str, Reading>,
    pub location: Option<Location>,
    pub quantum: Option<Quantum>,
    pub contract: Option<Contract>,
    /// `GameState` enum name, e.g. `IN_GAME`.
    pub game_state: Option<String>,
    pub menu_open: bool,
    pub has_actor: bool,
    pub has_vehicle: bool,
}

pub fn build(frame: &TelemetryStreamResponse, contract: &ContractLatch) -> Snapshot {
    let mut fields = BTreeMap::new();
    for def in FIELDS {
        if let Some(value) = def.read(frame) {
            fields.insert(def.id, reading(def, value));
        }
    }

    let state = frame.actor.as_ref().and_then(|a| a.state.as_ref());
    let location = state.and_then(|s| s.location.as_ref()).map(|loc| Location {
        hierarchy: loc
            .hierarchy
            .iter()
            .map(|p| Place {
                id: p.id.clone(),
                name: p.display_name.clone(),
            })
            .collect(),
        jurisdiction: loc.jurisdiction.as_ref().map(|p| Place {
            id: p.id.clone(),
            name: p.display_name.clone(),
        }),
        armistice: loc.armistice_zone,
    });

    let quantum = frame
        .vehicle
        .as_ref()
        .and_then(|v| v.state.as_ref())
        .and_then(|s| s.quantum_travel.as_ref())
        .map(|q| Quantum {
            state: QuantumTravelState::try_from(q.state)
                .map(|s| {
                    s.as_str_name()
                        .trim_start_matches("QUANTUM_TRAVEL_STATE_")
                        .to_owned()
                })
                .unwrap_or_default(),
            destination: q.destination.as_ref().map(|p| Place {
                id: p.id.clone(),
                name: p.display_name.clone(),
            }),
            eta_seconds: q.eta_seconds,
            remaining_m: q.remaining_distance_m,
            spool: q.spool_ratio,
            calibration: q.calibration_ratio,
        });

    let contract = contract.current().and_then(|c| {
        let d = c.details.as_ref()?;
        Some(Contract {
            revision: c.revision,
            id: d.contract_id.clone(),
            title: d.title.clone(),
            giver: d.giver_name.clone(),
            objective: d.current_objective.as_ref().map(|o| o.text.clone()),
            completed: d.objectives_completed,
            total: d.objectives_total,
            ends_at_unix_ms: d.ends_at_unix_ms,
        })
    });

    let game = frame.game.as_ref();
    Snapshot {
        fields,
        location,
        quantum,
        contract,
        game_state: game.map(|g| {
            g.state()
                .as_str_name()
                .trim_start_matches("GAME_STATE_")
                .to_owned()
        }),
        menu_open: game.is_some_and(|g| g.menu_open),
        has_actor: frame.actor.is_some(),
        has_vehicle: frame.vehicle.is_some(),
    }
}

fn reading(def: &FieldDef, value: Value<'_>) -> Reading {
    let text = format(def, value, Surface::Title);
    let unknown = def.sentinel.is_some_and(|s| s.render == text)
        || def.zero_sentinel.is_some_and(|z| z == text);
    let mut r = Reading {
        x: text,
        ..Reading::default()
    };
    match value {
        Value::F32(v) => r.n = Some(display(def, f64::from(v))),
        Value::I32(v) => r.n = Some(display(def, f64::from(v))),
        Value::I64(v) => r.n = Some(display(def, v as f64)),
        Value::U32(v) => r.n = Some(display(def, f64::from(v))),
        Value::Bool(v) => r.b = Some(v),
        Value::Str(v) => r.s = Some(v.to_owned()),
        Value::Enum { name, .. } => r.e = name.map(str::to_owned),
        Value::Gauge { current, max } => {
            r.n = Some(display(def, f64::from(current)));
            r.m = Some(display(def, f64::from(max)));
        }
        Value::Availability { enabled, active } => {
            r.b = Some(active);
            if !enabled {
                r.e = Some("NI".to_owned());
            }
        }
    }
    if unknown {
        r.n = None;
    }
    r.n = r.n.filter(|n| n.is_finite());
    if let Some(n) = r.n {
        r.l = level(def, n);
    }
    r
}

fn display(def: &FieldDef, raw: f64) -> f64 {
    def.transform.map_or(raw, |t| raw * t.multiply)
}

/// `low` trips at or below a limit, `high` at or above. The worst level wins.
fn level(def: &FieldDef, value: f64) -> Option<&'static str> {
    let trips = |limits: &Limits, pick: fn(&Limits) -> Option<f64>, low: bool| {
        pick(limits).is_some_and(|limit| if low { value <= limit } else { value >= limit })
    };
    for (name, pick) in [
        ("critical", (|l: &Limits| l.critical) as fn(&Limits) -> Option<f64>),
        ("danger", |l: &Limits| l.danger),
        ("warning", |l: &Limits| l.warning),
    ] {
        if trips(&def.low, pick, true) || trips(&def.high, pick, false) {
            return Some(name);
        }
    }
    None
}

/// Static description of every catalog field, sent to the UI once.
#[derive(Serialize)]
pub struct FieldInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub long_label: Option<&'static str>,
    pub unit: Option<&'static str>,
    pub kind: &'static str,
    pub precision: Option<u8>,
    pub textual: bool,
    pub states: Vec<&'static str>,
    /// Game action that flips this state, for deck buttons.
    pub toggle: Option<&'static str>,
    pub invert: bool,
}

pub fn field_infos() -> Vec<FieldInfo> {
    FIELDS
        .iter()
        .map(|def| {
            let (toggle, invert) = match def.access {
                Access::Toggle { action, invert } => (Some(action), invert),
                Access::Cycle { forward, .. } => (Some(forward), false),
                Access::ReadOnly => (None, false),
            };
            FieldInfo {
                id: def.id,
                label: def.label,
                long_label: def.long_label,
                unit: def.unit,
                kind: match def.kind {
                    Kind::Scalar => "scalar",
                    Kind::Ratio01 => "ratio",
                    Kind::Gauge => "gauge",
                    Kind::Enum => "enum",
                    Kind::Bool => "bool",
                    Kind::Count => "count",
                },
                precision: def.precision,
                textual: def.is_textual(),
                states: def
                    .states()
                    .map(|s| s.iter().map(|e| e.name).collect())
                    .unwrap_or_default(),
                toggle,
                invert,
            }
        })
        .collect()
}
