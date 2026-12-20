//! Demo mode: plays a generated two-minute trip into the same channels the real telemetry
//! client fills, so every widget can be tried (and screenshotted) without the game.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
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
use tokio::sync::Notify;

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
    ("v_transform_deploy", "Vehicle", false),
    ("v_transform_retract", "Vehicle", false),
    ("v_ifcs_vector_decoupling_toggle", "Flight", false),
    ("v_ifcs_toggle_gforce_safety", "Flight", false),
    ("v_ifcs_speed_limiter_toggle", "Flight", false),
    ("v_ifcs_proximity_assist_toggle", "Flight", false),
    ("v_ifcs_toggle_esp", "Flight", false),
    ("v_ifcs_gravity_compensation_toggle", "Flight", false),
    ("v_ifcs_throttle_swap_mode", "Flight", false),
    ("v_ifcs_stability_toggle", "Flight", false),
    ("v_ifcs_core_toggle", "Flight", false),
    ("v_ifcs_wind_compensation_toggle", "Flight", false),
    ("v_ifcs_command_toggle", "Flight", false),
    ("v_master_mode_set_scm", "Flight", false),
    ("v_master_mode_set_stealth", "Flight", false),
    ("v_invoke_ping", "Sensors", true),
    ("v_light_amplification_toggle", "Vehicle", false),
    ("v_weapon_gimbals_state_toggle", "Weapons", false),
    ("v_weapon_staggered_fire_toggle", "Weapons", false),
    ("v_weapon_pip_prec_line_toggle", "Weapons", false),
    ("v_weapon_pip_combination_type_toggle", "Weapons", false),
    ("v_weapon_pip_toggle_lead_lag", "Weapons", false),
    ("v_weapon_pip_fade_toggle", "Weapons", false),
    ("v_weapon_ui_scale_toggle", "Weapons", false),
];

/// Interactive overrides triggered from any device in demo mode, layered over the scenario loop.
#[derive(Clone, Debug, Default)]
pub struct DemoState {
    gear: Option<Deploy>,
    vtol: Option<Deploy>,
    transformation: Option<Deploy>,
    lights: Option<bool>,
    doors_open: Option<bool>,
    doors_locked: Option<bool>,
    powerplants: Option<bool>,
    engines: Option<bool>,
    weapons: Option<bool>,
    coolers: Option<bool>,
    life_support: Option<bool>,
    gravity_generators: Option<bool>,
    sensors: Option<bool>,
    shield_generators: Option<bool>,
    shield_emitters: Option<bool>,
    ifcs_coupled: Option<bool>,
    ifcs_esp: Option<bool>,
    ifcs_gravity_compensation: Option<bool>,
    ifcs_g_safe: Option<bool>,
    ifcs_cruise_mode: Option<bool>,
    ifcs_speed_limiter: Option<bool>,
    ifcs_proximity_assist: Option<bool>,
    ifcs_stability: Option<bool>,
    ifcs_core: Option<bool>,
    ifcs_wind_compensation: Option<bool>,
    ifcs_command_behaviour: Option<bool>,
    flight_light_amplification: Option<bool>,
    master_mode: Option<VehicleMasterMode>,
    gimbals_locked: Option<bool>,
    staggered_fire: Option<bool>,
    precision_lines: Option<bool>,
    use_single_pips: Option<bool>,
    use_lag_pips: Option<bool>,
    use_fading_pips: Option<bool>,
    magnified_ui: Option<bool>,
    /// Last emitted effective values so the first toggle flips from whatever the user sees.
    last: EffectiveValues,
}

#[derive(Clone, Debug)]
struct EffectiveValues {
    gear: Deploy,
    vtol: Deploy,
    lights: bool,
    doors_open: bool,
    doors_locked: bool,
    powerplants: bool,
    engines: bool,
    weapons: bool,
    coolers: bool,
    life_support: bool,
    gravity_generators: bool,
    sensors: bool,
    shield_generators: bool,
    shield_emitters: bool,
    ifcs_coupled: bool,
    ifcs_esp: bool,
    ifcs_gravity_compensation: bool,
    ifcs_g_safe: bool,
    ifcs_cruise_mode: bool,
    ifcs_speed_limiter: bool,
    ifcs_proximity_assist: bool,
    ifcs_stability: bool,
    ifcs_core: bool,
    ifcs_wind_compensation: bool,
    ifcs_command_behaviour: bool,
    flight_light_amplification: bool,
    gimbals_locked: bool,
    staggered_fire: bool,
    precision_lines: bool,
    use_single_pips: bool,
    use_lag_pips: bool,
    use_fading_pips: bool,
    magnified_ui: bool,
}

impl Default for EffectiveValues {
    fn default() -> Self {
        Self {
            gear: Deploy::Deployed,
            vtol: Deploy::Retracted,
            lights: true,
            doors_open: false,
            doors_locked: true,
            powerplants: true,
            engines: true,
            weapons: false,
            coolers: true,
            life_support: true,
            gravity_generators: true,
            sensors: true,
            shield_generators: true,
            shield_emitters: true,
            ifcs_coupled: true,
            ifcs_esp: true,
            ifcs_gravity_compensation: true,
            ifcs_g_safe: true,
            ifcs_cruise_mode: false,
            ifcs_speed_limiter: true,
            ifcs_proximity_assist: true,
            ifcs_stability: true,
            ifcs_core: true,
            ifcs_wind_compensation: false,
            ifcs_command_behaviour: false,
            flight_light_amplification: false,
            gimbals_locked: false,
            staggered_fire: true,
            precision_lines: true,
            use_single_pips: false,
            use_lag_pips: false,
            use_fading_pips: false,
            magnified_ui: false,
        }
    }
}

fn flip_bool(slot: &mut Option<bool>, last: bool) {
    let cur = slot.unwrap_or(last);
    *slot = Some(!cur);
}

fn flip_deploy(slot: &mut Option<Deploy>, last: Deploy) {
    let cur = slot.unwrap_or(last);
    let deployed = matches!(cur, Deploy::Deployed | Deploy::Deploying);
    *slot = Some(if deployed { Deploy::Retracted } else { Deploy::Deployed });
}

impl DemoState {
    pub fn apply_action(&mut self, name: &str) {
        match name {
            "v_toggle_landing_system" => flip_deploy(&mut self.gear, self.last.gear),
            "v_vtol_toggle" => flip_deploy(&mut self.vtol, self.last.vtol),
            "v_transform_deploy" => self.transformation = Some(Deploy::Deployed),
            "v_transform_retract" => self.transformation = Some(Deploy::Retracted),
            "v_lights" => flip_bool(&mut self.lights, self.last.lights),
            "v_toggle_all_doors" => flip_bool(&mut self.doors_open, self.last.doors_open),
            "v_toggle_all_doorlocks" => flip_bool(&mut self.doors_locked, self.last.doors_locked),
            "v_power_toggle" => {
                let all_on = self.powerplants.unwrap_or(self.last.powerplants)
                    && self.engines.unwrap_or(self.last.engines)
                    && self.weapons.unwrap_or(self.last.weapons)
                    && self.coolers.unwrap_or(self.last.coolers)
                    && self.life_support.unwrap_or(self.last.life_support)
                    && self.gravity_generators.unwrap_or(self.last.gravity_generators)
                    && self.sensors.unwrap_or(self.last.sensors)
                    && self.shield_generators.unwrap_or(self.last.shield_generators)
                    && self.shield_emitters.unwrap_or(self.last.shield_emitters);
                let next = Some(!all_on);
                self.powerplants = next;
                self.engines = next;
                self.weapons = next;
                self.coolers = next;
                self.life_support = next;
                self.gravity_generators = next;
                self.sensors = next;
                self.shield_generators = next;
                self.shield_emitters = next;
            }
            "v_power_toggle_shields" => {
                let next = !self.shield_generators.unwrap_or(self.last.shield_generators);
                self.shield_generators = Some(next);
                self.shield_emitters = Some(next);
            }
            "v_power_toggle_thrusters" => flip_bool(&mut self.engines, self.last.engines),
            "v_power_toggle_weapons" => flip_bool(&mut self.weapons, self.last.weapons),
            "v_ifcs_vector_decoupling_toggle" => flip_bool(&mut self.ifcs_coupled, self.last.ifcs_coupled),
            "v_ifcs_toggle_esp" => flip_bool(&mut self.ifcs_esp, self.last.ifcs_esp),
            "v_ifcs_gravity_compensation_toggle" => {
                flip_bool(&mut self.ifcs_gravity_compensation, self.last.ifcs_gravity_compensation)
            }
            "v_ifcs_toggle_gforce_safety" => flip_bool(&mut self.ifcs_g_safe, self.last.ifcs_g_safe),
            "v_ifcs_throttle_swap_mode" => flip_bool(&mut self.ifcs_cruise_mode, self.last.ifcs_cruise_mode),
            "v_ifcs_speed_limiter_toggle" => flip_bool(&mut self.ifcs_speed_limiter, self.last.ifcs_speed_limiter),
            "v_ifcs_proximity_assist_toggle" => {
                flip_bool(&mut self.ifcs_proximity_assist, self.last.ifcs_proximity_assist)
            }
            "v_ifcs_stability_toggle" => flip_bool(&mut self.ifcs_stability, self.last.ifcs_stability),
            "v_ifcs_core_toggle" => flip_bool(&mut self.ifcs_core, self.last.ifcs_core),
            "v_ifcs_wind_compensation_toggle" => {
                flip_bool(&mut self.ifcs_wind_compensation, self.last.ifcs_wind_compensation)
            }
            "v_ifcs_command_toggle" => {
                flip_bool(&mut self.ifcs_command_behaviour, self.last.ifcs_command_behaviour)
            }
            "v_light_amplification_toggle" => {
                flip_bool(&mut self.flight_light_amplification, self.last.flight_light_amplification)
            }
            "v_master_mode_set_scm" => self.master_mode = Some(VehicleMasterMode::Scm),
            "v_master_mode_set_stealth" => self.master_mode = Some(VehicleMasterMode::Stealth),
            "v_weapon_gimbals_state_toggle" => flip_bool(&mut self.gimbals_locked, self.last.gimbals_locked),
            "v_weapon_staggered_fire_toggle" => flip_bool(&mut self.staggered_fire, self.last.staggered_fire),
            "v_weapon_pip_prec_line_toggle" => flip_bool(&mut self.precision_lines, self.last.precision_lines),
            "v_weapon_pip_combination_type_toggle" => {
                flip_bool(&mut self.use_single_pips, self.last.use_single_pips)
            }
            "v_weapon_pip_toggle_lead_lag" => flip_bool(&mut self.use_lag_pips, self.last.use_lag_pips),
            "v_weapon_pip_fade_toggle" => flip_bool(&mut self.use_fading_pips, self.last.use_fading_pips),
            "v_weapon_ui_scale_toggle" => flip_bool(&mut self.magnified_ui, self.last.magnified_ui),
            _ => {}
        }
    }
}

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
pub async fn run(
    senders: Senders,
    start: tokio::time::Instant,
    state: Arc<Mutex<DemoState>>,
    notify: Arc<Notify>,
    frame_notify: Arc<Notify>,
) {
    senders.status.send_replace(ConnectionStatus::Connected);
    senders.actions.send_replace(Some(actions()));
    let mut seq: u64 = 0;
    let mut tick = tokio::time::interval(TICK);
    loop {
        let immediate = tokio::select! {
            _ = tick.tick() => false,
            _ = notify.notified() => true,
        };
        seq += 1;
        let elapsed = start.elapsed().as_secs_f32();
        let t = elapsed % LOOP_SECS;
        let frame = {
            let mut guard = state.lock();
            frame(seq, t, elapsed, &mut guard)
        };
        senders.contract.send_modify(|latch| {
            latch.absorb(&frame);
        });
        senders.frames.send_replace(Some(frame));
        if immediate {
            frame_notify.notify_one();
        }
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
fn frame(seq: u64, t: f32, total: f32, state: &mut DemoState) -> TelemetryStreamResponse {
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
    let base_gear = if landed || t > 110.0 {
        Deploy::Deployed
    } else if t > 107.0 {
        Deploy::Deploying
    } else {
        Deploy::Retracted
    };
    let gear = state.gear.unwrap_or(base_gear);
    let vtol = state.vtol.unwrap_or(Deploy::Retracted);
    let transformation = state.transformation;
    let lights_enabled = state.lights.unwrap_or(docked || t > 105.0);
    let doors_open = state.doors_open.unwrap_or(docked && t < 20.0);
    let doors_locked = state.doors_locked.unwrap_or(!(docked && t < 20.0));

    let powerplants = state.powerplants.unwrap_or(true);
    let engines = state.engines.unwrap_or(true);
    let weapons_power = state.weapons.unwrap_or(!docked);
    let coolers = state.coolers.unwrap_or(true);
    let life_support = state.life_support.unwrap_or(true);
    let gravity_generators = state.gravity_generators.unwrap_or(true);
    let sensors = state.sensors.unwrap_or(true);
    let shield_generators = state.shield_generators.unwrap_or(true);
    let shield_emitters = state.shield_emitters.unwrap_or(true);

    let ifcs_coupled = state.ifcs_coupled.unwrap_or(true);
    let ifcs_esp = state.ifcs_esp.unwrap_or(true);
    let ifcs_gravity_compensation = state.ifcs_gravity_compensation.unwrap_or(true);
    let ifcs_g_safe = state.ifcs_g_safe.unwrap_or(true);
    let ifcs_cruise_mode = state.ifcs_cruise_mode.unwrap_or(false);
    let ifcs_speed_limiter = state.ifcs_speed_limiter.unwrap_or(!traveling);
    let ifcs_proximity_assist = state.ifcs_proximity_assist.unwrap_or(true);
    let ifcs_stability = state.ifcs_stability.unwrap_or(true);
    let ifcs_core = state.ifcs_core.unwrap_or(true);
    let ifcs_wind_compensation = state.ifcs_wind_compensation.unwrap_or(false);
    let ifcs_command_behaviour = state.ifcs_command_behaviour.unwrap_or(false);
    let flight_light_amplification = state.flight_light_amplification.unwrap_or(false);

    let master_mode = state.master_mode.unwrap_or(if aligning || traveling {
        VehicleMasterMode::Navigation
    } else {
        VehicleMasterMode::Scm
    });

    let gimbals_locked = state.gimbals_locked.unwrap_or(false);
    let staggered_fire = state.staggered_fire.unwrap_or(true);
    let precision_lines = state.precision_lines.unwrap_or(true);
    let use_single_pips = state.use_single_pips.unwrap_or(false);
    let use_lag_pips = state.use_lag_pips.unwrap_or(false);
    let use_fading_pips = state.use_fading_pips.unwrap_or(false);
    let magnified_ui = state.magnified_ui.unwrap_or(false);

    state.last = EffectiveValues {
        gear,
        vtol,
        lights: lights_enabled,
        doors_open,
        doors_locked,
        powerplants,
        engines,
        weapons: weapons_power,
        coolers,
        life_support,
        gravity_generators,
        sensors,
        shield_generators,
        shield_emitters,
        ifcs_coupled,
        ifcs_esp,
        ifcs_gravity_compensation,
        ifcs_g_safe,
        ifcs_cruise_mode,
        ifcs_speed_limiter,
        ifcs_proximity_assist,
        ifcs_stability,
        ifcs_core,
        ifcs_wind_compensation,
        ifcs_command_behaviour,
        flight_light_amplification,
        gimbals_locked,
        staggered_fire,
        precision_lines,
        use_single_pips,
        use_lag_pips,
        use_fading_pips,
        magnified_ui,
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
        lights_enabled,
        doors: Some(sc_telemetry_proto::v1::VehicleDoorState {
            open_state: if doors_open { 1 } else { 2 },
            lock_state: if doors_locked { 2 } else { 1 },
        }),
        annunciators: Some(VehicleAnnunciator {
            pwr: if powerplants { A::Nominal } else { A::Off } as i32,
            wpn: if weapons_power { A::Nominal } else { A::Off } as i32,
            thr: if engines { A::Nominal } else { A::Off } as i32,
            shld: if !shield_generators {
                A::Off
            } else if combat {
                A::MinorFlashing
            } else {
                A::Nominal
            } as i32,
            cool: if coolers { A::Nominal } else { A::Off } as i32,
            qdrv: if aligning { A::MinorOn } else { A::Nominal } as i32,
            radr: if sensors { A::Nominal } else { A::Off } as i32,
            prox: prox as i32,
            hit: A::Off as i32,
            misl: A::Off as i32,
        }),
        flight: Some(VehicleFlight {
            state: Some(VehicleFlightState {
                is_landed: landed,
                gear: Some(gear as i32),
                vtol: Some(vtol as i32),
                transformation: transformation.map(|d| d as i32),
            }),
            settings: Some(VehicleFlightSettings {
                ifcs_coupled: avail(ifcs_coupled),
                ifcs_esp: avail(ifcs_esp),
                ifcs_gravity_compensation: avail(ifcs_gravity_compensation),
                ifcs_g_safe: avail(ifcs_g_safe),
                ifcs_cruise_mode: avail(ifcs_cruise_mode),
                ifcs_spacebreak_enables_boost: false,
                ifcs_speed_limiter: avail(ifcs_speed_limiter),
                ifcs_proximity_assist: avail(ifcs_proximity_assist),
                ifcs_proximity_assist_landing: avail(true),
                ifcs_stability: avail(ifcs_stability),
                ifcs_core: avail(ifcs_core),
                advanced_hud_enabled_scm: true,
                advanced_hud_enabled_nav: true,
                advanced_hud_labels: true,
                course_prediction: false,
                ifcs_wind_compensation: avail(ifcs_wind_compensation),
                ifcs_g_safe_disabled_by_boost: false,
                ifcs_command_behaviour: Some(Availability {
                    enabled: state.ifcs_command_behaviour.is_some(),
                    active: ifcs_command_behaviour,
                }),
                flight_light_amplification,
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
            powerplants,
            engines,
            weapons: weapons_power,
            coolers,
            life_support,
            gravity_generators,
            sensors,
            shield_generators,
            shield_emitters,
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
            mode: master_mode as i32,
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
                gimbals_locked,
                staggered_fire,
                precision_lines,
                use_single_pips,
                use_lag_pips,
                use_fading_pips,
                magnified_ui,
                ..WeaponsSettings::default()
            }),
            preset_index: 0,
            preset_name: "All Weapons".to_owned(),
            weapons: (0..4)
                .map(|i| WeaponState {
                    name: format!("CF-337 Panther Repeater_{}", 1000 + i),
                    is_powered: weapons_power,
                    ready_to_fire: weapons_power,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_toggles_flip_visible_vehicle_state() {
        let mut state = DemoState::default();
        // t = 25s -> docked, seated, gear deployed, lights on, doors closed & locked.
        let initial = frame(1, 25.0, 25.0, &mut state);
        let veh = initial.vehicle.unwrap().state.unwrap();
        assert_eq!(veh.flight.as_ref().unwrap().state.as_ref().unwrap().gear, Some(Deploy::Deployed as i32));
        assert!(veh.lights_enabled);
        assert_eq!(veh.doors.as_ref().unwrap().open_state, 2);
        assert_eq!(veh.doors.as_ref().unwrap().lock_state, 2);

        state.apply_action("v_toggle_landing_system");
        state.apply_action("v_lights");
        state.apply_action("v_toggle_all_doors");
        state.apply_action("v_toggle_all_doorlocks");
        let after = frame(2, 25.0, 25.0, &mut state);
        let veh = after.vehicle.unwrap().state.unwrap();
        assert_eq!(veh.flight.as_ref().unwrap().state.as_ref().unwrap().gear, Some(Deploy::Retracted as i32));
        assert!(!veh.lights_enabled);
        assert_eq!(veh.doors.as_ref().unwrap().open_state, 1);
        assert_eq!(veh.doors.as_ref().unwrap().lock_state, 1);

        // Toggle all power on then off.
        state.apply_action("v_power_toggle");
        let all_on = frame(3, 25.0, 25.0, &mut state).vehicle.unwrap().state.unwrap().power.unwrap();
        assert!(all_on.powerplants && all_on.weapons && all_on.engines && all_on.shield_generators);
        state.apply_action("v_power_toggle");
        let all_off = frame(4, 25.0, 25.0, &mut state).vehicle.unwrap().state.unwrap().power.unwrap();
        assert!(!all_off.powerplants && !all_off.weapons && !all_off.engines && !all_off.shield_generators);
    }
}
