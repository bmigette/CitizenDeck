//! Demo mode: plays a generated two-minute trip into the same channels the real telemetry
//! client fills, so every widget can be tried (and screenshotted) without the game.

use std::sync::Arc;
use std::time::Duration;

use sc_telemetry_client::{ConnectionStatus, Senders};
use sc_telemetry_proto::v1::{
    countermeasures::CountermeasureType, vehicle_annunciator::AnnunciatorState as A,
    ActorContract, ActorEnvironment, ActorFrame, ActorLocation, ActorState, ActorVitals,
    Availability, ContractDetails, ContractObjective, Countermeasures, FrameHeader,
    GameDebugInfo, GameFrame, GameState, Gauge, LocationName, NetworkStats, QuantumTravelState,
    ServerPerformance, TelemetryStreamResponse, TriggerableAction, VehicleAnnunciator,
    VehicleComponentDeploymentState as Deploy, VehicleFlight, VehicleFlightInstruments,
    VehicleFlightSettings, VehicleFlightState, VehicleFrame, VehicleMasterMode,
    VehicleMasterModeState, VehiclePowerState, VehicleQuantumTravel, VehicleShields,
    VehicleState, VehicleThrusterBoost, VehicleType, VideoMemory, WeaponState, WeaponsFrame,
    WeaponsSettings,
};


pub const LOOP_SECS: f32 = 120.0;
const TICK: Duration = Duration::from_millis(50);

pub const DEMO_ACTIONS: &[(&str, &str, bool)] = &[
    ("v_toggle_landing_system", "Vehicle", false),
    ("v_toggle_all_doors", "Vehicle", false),
    ("v_toggle_all_doorlocks", "Vehicle", false),
    ("v_lights", "Vehicle", false),
    ("v_power_toggle", "Power", false),
    ("v_power_toggle_shields", "Power", false),
    ("v_power_toggle_thrusters", "Power", false),
    ("v_power_toggle_weapons", "Power", false),
    ("v_vtol_toggle", "Vehicle", false),
    ("v_ifcs_vector_decoupling_toggle", "Flight", false),
    ("v_ifcs_toggle_gforce_safety", "Flight", false),
    ("v_ifcs_speed_limiter_toggle", "Flight", false),
    ("v_ifcs_proximity_assist_toggle", "Flight", false),
    ("v_ifcs_toggle_esp", "Flight", false),
    ("v_master_mode_set_scm", "Flight", false),
    ("v_master_mode_set_stealth", "Flight", false),
    ("v_invoke_ping", "Sensors", true),
    ("v_light_amplification_toggle", "Vehicle", false),
    ("v_weapon_gimbals_state_toggle", "Weapons", false),
    ("v_weapon_staggered_fire_toggle", "Weapons", false),
];

pub fn actions() -> Arc<[TriggerableAction]> {
    DEMO_ACTIONS
        .iter()
        .map(|(name, category, holdable)| TriggerableAction {
            action_name: (*name).to_owned(),
            category: (*category).to_owned(),
            holdable: *holdable,
        })
        .collect()
}

/// Runs until aborted.
pub async fn run(senders: Senders, start: tokio::time::Instant) {
    senders.status.send_replace(ConnectionStatus::Connected);
    senders.actions.send_replace(Some(actions()));
    let mut seq: u64 = 0;
    let mut tick = tokio::time::interval(TICK);
    loop {
        tick.tick().await;
        seq += 1;
        let t = start.elapsed().as_secs_f32() % LOOP_SECS;
        let frame = frame(seq, t, start.elapsed().as_secs_f32());
        senders.contract.send_modify(|latch| {
            latch.absorb(&frame);
        });
        senders.frames.send_replace(Some(frame));
    }
}

fn place(id: &str, name: &str) -> LocationName {
    LocationName {
        id: id.to_owned(),
        display_name: name.to_owned(),
    }
}

fn avail(active: bool) -> Option<Availability> {
    Some(Availability {
        enabled: true,
        active,
    })
}

fn lerp(a: f32, b: f32, x: f32) -> f32 {
    a + (b - a) * x.clamp(0.0, 1.0)
}

/// `t` loops over the scenario, `total` keeps growing (for slow drifts and noise).
fn frame(seq: u64, t: f32, total: f32) -> TelemetryStreamResponse {
    // Phases: on foot -> seated, docked -> take off + align -> quantum travel ->
    // approach, a short fight in gunnery mode -> land.
    let on_foot = t < 12.0;
    let docked = t < 35.0;
    let combat = (103.0..113.0).contains(&t);
    let aligning = (35.0..50.0).contains(&t);
    let traveling = (50.0..95.0).contains(&t);
    let arriving = t >= 95.0;
    let wobble = (total * 1.7).sin();

    let (hierarchy, armistice) = if docked || aligning {
        (
            vec![
                place("Stanton", "Stanton"),
                place("Stanton4", "microTech"),
                place("Stanton4_L1_Station", "Port Tressler"),
            ],
            docked,
        )
    } else if traveling {
        (vec![place("Stanton", "Stanton")], false)
    } else {
        (
            vec![
                place("Stanton", "Stanton"),
                place("Stanton3", "ArcCorp"),
                place("Stanton3_Station", "Baijini Point"),
            ],
            t > 108.0,
        )
    };

    let qt_state = if aligning {
        QuantumTravelState::Aligning
    } else if traveling {
        QuantumTravelState::Traveling
    } else if arriving && t < 100.0 {
        QuantumTravelState::Cooldown
    } else {
        QuantumTravelState::Idle
    };
    let travel_x = (t - 50.0) / 45.0;
    let total_m = 61_400_000_000.0_f64;
    let speed = if docked {
        0.0
    } else if aligning {
        lerp(0.0, 120.0, (t - 35.0) / 6.0)
    } else if traveling {
        // Ramp up, cruise near 0.2 c, ramp down.
        let ramp = (travel_x * 8.0).min((1.0 - travel_x) * 8.0).clamp(0.0, 1.0);
        ramp * 60_000_000.0
    } else {
        lerp(220.0, 0.0, (t - 98.0) / 20.0)
    };
    let landed = docked || t > 117.0;
    let gear = if landed || t > 110.0 {
        Deploy::Deployed
    } else if t > 107.0 {
        Deploy::Deploying
    } else {
        Deploy::Retracted
    };
    let hydrogen = lerp(0.96, 0.71, t / LOOP_SECS);
    let quantum_fuel = if traveling {
        lerp(0.88, 0.52, travel_x)
    } else if t < 50.0 {
        0.88
    } else {
        0.52
    };
    let prox = if arriving && t > 105.0 { A::MinorOn } else { A::Nominal };

    let vehicle = VehicleState {
        name: "Drake Cutlass Black".to_owned(),
        class_name: "DRAK_Cutlass_Black".to_owned(),
        manufacturer: "Drake Interplanetary".to_owned(),
        r#type: VehicleType::Spaceship as i32,
        lights_enabled: docked || t > 105.0,
        doors: Some(sc_telemetry_proto::v1::VehicleDoorState {
            open_state: if docked && t < 20.0 { 1 } else { 2 },
            lock_state: if docked && t < 20.0 { 1 } else { 2 },
        }),
        annunciators: Some(VehicleAnnunciator {
            pwr: A::Nominal as i32,
            wpn: A::Nominal as i32,
            thr: A::Nominal as i32,
            shld: if combat { A::MinorFlashing } else { A::Nominal } as i32,
            cool: A::Nominal as i32,
            qdrv: if aligning { A::MinorOn } else { A::Nominal } as i32,
            radr: A::Nominal as i32,
            prox: prox as i32,
            hit: A::Off as i32,
            misl: A::Off as i32,
        }),
        flight: Some(VehicleFlight {
            state: Some(VehicleFlightState {
                is_landed: landed,
                gear: Some(gear as i32),
                vtol: Some(Deploy::Retracted as i32),
                transformation: None,
            }),
            settings: Some(VehicleFlightSettings {
                ifcs_coupled: avail(true),
                ifcs_esp: avail(true),
                ifcs_gravity_compensation: avail(true),
                ifcs_g_safe: avail(true),
                ifcs_cruise_mode: avail(false),
                ifcs_spacebreak_enables_boost: false,
                ifcs_speed_limiter: avail(!traveling),
                ifcs_proximity_assist: avail(true),
                ifcs_proximity_assist_landing: avail(true),
                ifcs_stability: avail(true),
                ifcs_core: avail(true),
                advanced_hud_enabled_scm: true,
                advanced_hud_enabled_nav: true,
                advanced_hud_labels: true,
                course_prediction: false,
                ifcs_wind_compensation: avail(false),
                ifcs_g_safe_disabled_by_boost: false,
                ifcs_command_behaviour: Some(Availability {
                    enabled: false,
                    active: false,
                }),
                flight_light_amplification: false,
            }),
            instruments: Some(VehicleFlightInstruments {
                speed,
                hydrogen_fuel: hydrogen,
                quantum_fuel: Some(quantum_fuel),
                g_meter: Some(Gauge {
                    current: if aligning { 1.4 + wobble * 0.3 } else { 1.0 },
                    max: 3.2,
                }),
                boost: Some(VehicleThrusterBoost {
                    engaged: aligning && t < 40.0,
                    output: if aligning && t < 40.0 { 0.8 } else { 0.0 },
                    reserves: if aligning { lerp(1.0, 0.45, (t - 35.0) / 5.0) } else { 1.0 },
                    critical: false,
                }),
                altitude: None,
                radar_altitude: if docked { 1.2 } else if arriving { lerp(400.0, 1.2, (t - 100.0) / 17.0) } else { 0.0 },
                vertical_speed_indicator: if arriving && !landed { -6.0 + wobble } else { 0.0 },
                atmospheric_density: 0.0,
                heading: (total * 3.0) % 360.0,
            }),
        }),
        power: Some(VehiclePowerState {
            powerplants: true,
            engines: true,
            weapons: !docked,
            coolers: true,
            life_support: true,
            gravity_generators: true,
            sensors: true,
            shield_generators: true,
            shield_emitters: true,
        }),
        shields: Some(VehicleShields {
            level: if combat { 0.55 } else { 0.97 },
            faces: if combat {
                vec![0.42, 0.95, 0.71, 0.88]
            } else {
                vec![0.98, 0.99, 0.97, 0.96]
            },
        }),
        health: Some(0.92),
        master_mode: Some(VehicleMasterModeState {
            mode: if aligning || traveling {
                VehicleMasterMode::Navigation
            } else {
                VehicleMasterMode::Scm
            } as i32,
            spooled: true,
        }),
        quantum_travel: Some(VehicleQuantumTravel {
            state: qt_state as i32,
            spool_ratio: if aligning { ((t - 35.0) / 8.0).min(1.0) } else if traveling { 1.0 } else { 0.0 },
            calibration_ratio: if aligning { ((t - 38.0) / 10.0).clamp(0.0, 1.0) } else if traveling { 1.0 } else { 0.0 },
            destination: (aligning || traveling).then(|| place("Stanton3_Station", "Baijini Point")),
            eta_seconds: traveling.then(|| (95.0 - t) * 2.4),
            remaining_distance_m: traveling.then(|| total_m * f64::from(1.0 - travel_x)),
        }),
    };

    let contract = ActorContract {
        revision: 1,
        details: Some(ContractDetails {
            contract_id: "demo-hauling-01".to_owned(),
            title: "Hauling: Port Tressler to Baijini Point".to_owned(),
            giver_name: "Covalex Shipping".to_owned(),
            current_objective: Some(ContractObjective {
                text: "Deliver 24/32 SCU of Agricium to Baijini Point".to_owned(),
            }),
            objectives_completed: 1,
            objectives_total: 3,
            ends_at_unix_ms: Some(
                (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as i64)
                    + i64::from((LOOP_SECS - t) as i32) * 1000
                    + 42 * 60 * 1000,
            ),
        }),
    };

    TelemetryStreamResponse {
        header: Some(FrameHeader {
            sequence: seq,
            game_time_unix_ms: 0,
        }),
        vehicle: (!on_foot).then_some(VehicleFrame {
            state: Some(vehicle),
        }),
        weapons: (!on_foot).then_some(WeaponsFrame {
            settings: Some(WeaponsSettings {
                gimbals_locked: false,
                staggered_fire: true,
                precision_lines: true,
                ..WeaponsSettings::default()
            }),
            preset_index: 0,
            preset_name: "All Weapons".to_owned(),
            weapons: (0..4)
                .map(|i| WeaponState {
                    name: format!("CF-337 Panther Repeater_{}", 1000 + i),
                    is_powered: !docked,
                    ready_to_fire: !docked,
                    contained_in_preset: true,
                })
                .collect(),
            countermeasures: vec![
                Countermeasures {
                    r#type: CountermeasureType::Decoy as i32,
                    amount: 24,
                },
                Countermeasures {
                    r#type: CountermeasureType::Noise as i32,
                    amount: 12,
                },
            ],
        }),
        events: None,
        actor: Some(ActorFrame {
            vitals: Some(ActorVitals {
                health: Some(Gauge {
                    current: 100.0,
                    max: 100.0,
                }),
                oxygen: Some(Gauge {
                    current: 0.98,
                    max: 1.0,
                }),
                hunger: Some(Gauge {
                    current: 64.0 - total / 60.0,
                    max: 100.0,
                }),
                thirst: Some(Gauge {
                    current: 38.0 - total / 60.0,
                    max: 100.0,
                }),
                body_temperature: Some(Gauge {
                    current: 37.0 + wobble * 0.1,
                    max: 42.0,
                }),
                heart_rate: 74.0 + wobble * 3.0 + if aligning { 14.0 } else { 0.0 },
                gravity: if docked { 1.0 } else { 0.0 },
                pressure: 1.0,
                intoxication_level: 0,
            }),
            state: Some(ActorState {
                locomotion: if on_foot { 1 } else { 3 },
                crew_role: 1,
                seat_name: if on_foot { String::new() } else { "Pilot".to_owned() },
                uec_balance: 1_284_350 + (total / 10.0) as i64 * 250,
                operator_mode: if on_foot {
                    None
                } else if combat {
                    Some(3)
                } else if aligning || traveling {
                    Some(8)
                } else {
                    Some(2)
                },
                location: Some(ActorLocation {
                    hierarchy,
                    jurisdiction: Some(place("UEE", "United Empire of Earth")),
                    armistice_zone: armistice,
                }),
                tracked_contract: Some(contract),
                crime_stat: 0,
                player_name: "Citizen".to_owned(),
            }),
            environment: Some(ActorEnvironment {
                external_temperature: if docked { 21.0 } else { -270.0 },
                ambient_radiation_rate: 0.02,
                breathable_atmosphere: docked,
            }),
        }),
        force_feedback: None,
        turret: None,
        game: Some(GameFrame {
            state: GameState::InGame as i32,
            menu_open: false,
            game_mode: "SC_Default".to_owned(),
            debug: Some(GameDebugInfo {
                fps: 62.0 + wobble * 4.0,
                frame_time_ms: 16.1,
                main_thread_ms: 11.4,
                render_thread_ms: 9.8,
                gpu_ms: Some(12.7),
                vram: Some(VideoMemory {
                    used_mb: 9_820,
                    budget_mb: 16_384,
                }),
                network: Some(NetworkStats {
                    ping_ms: 48.0 + wobble * 6.0,
                    packet_loss_percent: 0.0,
                    bits_per_second_in: 1_200_000,
                    bits_per_second_out: 220_000,
                }),
                server: Some(ServerPerformance {
                    fps: 28.0,
                    min_frame_time_ms: 30.0,
                    max_frame_time_ms: 41.0,
                    hitch_count: 0,
                }),
                universe_time_unix_ms: 0,
                shard_id: None,
                shard_name: None,
            }),
        }),
    }
}
