//! UEX Corp commodity prices, cached on disk and refreshed hourly.
//!
//! Privacy: the whole price table is downloaded and filtered here. The player's location
//! and telemetry are never sent to UEX.
//!
//! Distances: UEX gives the distance between two orbits only inside its route data, so a
//! table of orbit-to-orbit distances is built once a week from the routes of every
//! tradable commodity (no location in those requests either).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

const API: &str = "https://api.uexcorp.uk/2.0";
const REFRESH: Duration = Duration::from_secs(60 * 60);
const DISTANCES_REFRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Price {
    pub id_commodity: u32,
    pub id_terminal: u32,
    #[serde(default)]
    pub price_buy: f64,
    #[serde(default)]
    pub price_sell: f64,
    #[serde(default)]
    pub scu_buy: f64,
    #[serde(default)]
    pub scu_sell_stock: f64,
    #[serde(default)]
    pub scu_sell: f64,
    #[serde(default)]
    pub commodity_name: String,
    #[serde(default)]
    pub terminal_name: String,
    #[serde(default)]
    pub date_modified: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Terminal {
    pub id: u32,
    #[serde(default)]
    pub id_orbit: u32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub displayname: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub star_system_name: Option<String>,
    #[serde(default)]
    pub planet_name: Option<String>,
    #[serde(default)]
    pub moon_name: Option<String>,
    #[serde(default)]
    pub orbit_name: Option<String>,
    #[serde(default)]
    pub space_station_name: Option<String>,
    #[serde(default)]
    pub outpost_name: Option<String>,
    #[serde(default)]
    pub city_name: Option<String>,
    #[serde(default)]
    pub is_available_live: Option<u8>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Vehicle {
    pub name: String,
    #[serde(default)]
    pub name_full: Option<String>,
    #[serde(default)]
    pub scu: f64,
}

#[derive(Deserialize)]
struct Commodity {
    id: u32,
    #[serde(default)]
    is_buyable: u8,
    #[serde(default)]
    is_sellable: u8,
}

#[derive(Deserialize)]
struct Route {
    id_orbit_origin: u32,
    id_orbit_destination: u32,
    #[serde(default)]
    distance: Option<f64>,
}

/// Orbit-to-orbit distances in gigameters.
#[derive(Default, Serialize, Deserialize)]
struct Distances {
    fetched_unix: u64,
    pairs: Vec<(u32, u32, f64)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    fetched_unix: u64,
    prices: Vec<Price>,
    terminals: Vec<Terminal>,
    vehicles: Vec<Vehicle>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: Vec<T>,
}

pub struct Uex {
    cache: RwLock<Arc<Cache>>,
    path: PathBuf,
    distances: RwLock<Arc<HashMap<(u32, u32), f64>>>,
    distances_unix: RwLock<u64>,
    distances_path: PathBuf,
    http: reqwest::Client,
}

#[derive(Debug, Serialize)]
pub struct TradeSuggestion {
    pub commodity: String,
    pub buy_terminal: String,
    pub buy_price: f64,
    pub sell_terminal: String,
    pub sell_location: String,
    /// Planet or moon of the place where to sell (None for a place in open space).
    pub sell_body: Option<String>,
    pub sell_system: Option<String>,
    /// Travel distance from here, in gigameters, when UEX knows it.
    pub distance_gm: Option<f64>,
    pub sell_price: f64,
    pub margin: f64,
    /// SCU you can carry and afford, when the cargo size or budget is known.
    pub scu: Option<f64>,
    pub profit: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct SellHere {
    pub commodity: String,
    pub terminal: String,
    pub price: f64,
    /// How this price compares with the best one in the system (1.0 = the best).
    pub vs_best: f64,
}

#[derive(Debug, Default, Serialize)]
pub struct TradeReport {
    pub location: Option<String>,
    pub system: Option<String>,
    /// Planet or moon of the current place.
    pub body: Option<String>,
    pub terminals: Vec<String>,
    pub buys: Vec<TradeSuggestion>,
    pub sells: Vec<SellHere>,
    pub cargo_scu: Option<f64>,
    pub ship: Option<String>,
    pub updated_unix: u64,
    pub ready: bool,
}

pub fn normalize(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

impl Terminal {
    fn names(&self) -> impl Iterator<Item = &str> {
        [
            &self.space_station_name,
            &self.city_name,
            &self.outpost_name,
            &self.nickname,
            &self.displayname,
            &self.name,
        ]
        .into_iter()
        .filter_map(|n| n.as_deref())
        .filter(|n| !n.is_empty())
    }

    /// The place the terminal is at, as players name it.
    fn place(&self) -> String {
        self.space_station_name
            .as_deref()
            .or(self.city_name.as_deref())
            .or(self.outpost_name.as_deref())
            .or(self.moon_name.as_deref())
            .or(self.planet_name.as_deref())
            .unwrap_or("?")
            .to_owned()
    }

    /// The planet or moon the place belongs to.
    fn body(&self) -> Option<String> {
        self.moon_name
            .as_deref()
            .or(self.planet_name.as_deref())
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
    }

    fn matches(&self, wanted: &str) -> bool {
        if wanted.len() < 4 {
            return false;
        }
        self.names().any(|n| {
            let n = normalize(n);
            n == wanted || (n.len() >= 4 && (n.contains(wanted) || wanted.contains(&n)))
        })
    }

    fn is_commodity(&self) -> bool {
        self.kind.as_deref().is_none_or(|k| k == "commodity")
            && self.is_available_live.is_none_or(|a| a == 1)
    }
}

impl Uex {
    pub fn new(dir: PathBuf) -> Arc<Self> {
        let path = dir.join("uex-cache.json");
        let cache = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Cache>(&b).ok())
            .unwrap_or_default();
        let distances_path = dir.join("uex-distances.json");
        let distances = std::fs::read(&distances_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Distances>(&b).ok())
            .unwrap_or_default();
        Arc::new(Self {
            cache: RwLock::new(Arc::new(cache)),
            path,
            distances_unix: RwLock::new(distances.fetched_unix),
            distances: RwLock::new(Arc::new(pair_map(&distances.pairs))),
            distances_path,
            http: reqwest::Client::builder()
                .user_agent(concat!("CitizenDeck/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(60))
                .build()
                .expect("http client"),
        })
    }

    /// Sorted list of known vehicle names from UEX cache, for ship rule autocomplete.
    pub fn vehicle_names(&self) -> Vec<String> {
        let cache = self.cache.read();
        let mut names: Vec<String> = cache
            .vehicles
            .iter()
            .filter_map(|v| {
                v.name_full
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| (!v.name.trim().is_empty()).then_some(v.name.as_str()))
                    .map(|s| s.trim().to_owned())
            })
            .collect();
        names.sort_by_key(|a| a.to_ascii_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        names
    }

    /// Refreshes now if the cache is older than an hour, then every hour.
    pub fn spawn_refresh(self: &Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                let (fetched, outdated) = {
                    let cache = this.cache.read();
                    // Caches from before terminals kept their orbit have no distances.
                    (cache.fetched_unix, cache.terminals.iter().all(|t| t.id_orbit == 0))
                };
                let age = crate::settings::now_unix().saturating_sub(fetched);
                if age >= REFRESH.as_secs() || outdated {
                    match this.fetch().await {
                        Ok(()) => tracing::info!("UEX prices refreshed"),
                        Err(e) => tracing::warn!("UEX refresh failed: {e:#}"),
                    }
                }
                let age = crate::settings::now_unix().saturating_sub(*this.distances_unix.read());
                if age >= DISTANCES_REFRESH.as_secs() {
                    match this.fetch_distances().await {
                        Ok(n) => tracing::info!("UEX distances refreshed: {n} orbit pairs"),
                        Err(e) => tracing::warn!("UEX distances refresh failed: {e:#}"),
                    }
                }
                tokio::time::sleep(Duration::from_secs(300)).await;
            }
        });
    }

    async fn get<T: for<'de> Deserialize<'de>>(&self, endpoint: &str) -> anyhow::Result<Vec<T>> {
        let response = self
            .http
            .get(format!("{API}/{endpoint}"))
            .send()
            .await?
            .error_for_status()?;
        Ok(response.json::<Envelope<T>>().await?.data)
    }

    async fn fetch(&self) -> anyhow::Result<()> {
        let (prices, terminals, vehicles) = tokio::try_join!(
            self.get::<Price>("commodities_prices_all"),
            self.get::<Terminal>("terminals"),
            self.get::<Vehicle>("vehicles"),
        )?;
        let cache = Cache {
            fetched_unix: crate::settings::now_unix(),
            prices,
            terminals,
            vehicles,
        };
        crate::settings::save_json(&self.path, &cache)?;
        *self.cache.write() = Arc::new(cache);
        Ok(())
    }

    /// Builds the orbit distance table from the routes of every tradable commodity.
    /// About a hundred small requests, spaced out, once a week.
    async fn fetch_distances(&self) -> anyhow::Result<usize> {
        let commodities = self.get::<Commodity>("commodities").await?;
        let mut pairs: HashMap<(u32, u32), f64> = HashMap::new();
        let mut failures = 0;
        for c in commodities.iter().filter(|c| c.is_buyable == 1 && c.is_sellable == 1) {
            match self.get::<Route>(&format!("commodities_routes?id_commodity={}", c.id)).await {
                Ok(routes) => {
                    for r in routes {
                        if let Some(d) = r.distance.filter(|d| *d >= 0.0) {
                            pairs.insert(key(r.id_orbit_origin, r.id_orbit_destination), d);
                        }
                    }
                }
                Err(e) => {
                    failures += 1;
                    tracing::debug!("routes for commodity {}: {e:#}", c.id);
                }
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        if pairs.is_empty() {
            anyhow::bail!("no routes ({failures} requests failed)");
        }
        let table = Distances {
            fetched_unix: crate::settings::now_unix(),
            pairs: pairs.iter().map(|(&(a, b), &d)| (a, b, d)).collect(),
        };
        crate::settings::save_json(&self.distances_path, &table)?;
        *self.distances_unix.write() = table.fetched_unix;
        *self.distances.write() = Arc::new(pairs);
        Ok(table.pairs.len())
    }

    /// Distance between two orbits in gigameters (0 within one orbit).
    fn distance(&self, a: u32, b: u32) -> Option<f64> {
        if a == 0 || b == 0 {
            return None;
        }
        if a == b {
            return Some(0.0);
        }
        self.distances.read().get(&key(a, b)).copied()
    }

    /// Cargo capacity of the ship, matched by name.
    pub fn cargo_for(&self, ship_name: &str) -> Option<f64> {
        let wanted = normalize(ship_name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_'));
        if wanted.is_empty() {
            return None;
        }
        let cache = self.cache.read().clone();
        cache
            .vehicles
            .iter()
            .filter_map(|v| {
                let full = normalize(v.name_full.as_deref().unwrap_or(&v.name));
                let short = normalize(&v.name);
                let score = if full == wanted || short == wanted {
                    1000
                } else if wanted.contains(&full) {
                    full.len() + 500
                } else if wanted.contains(&short) && short.len() >= 3 {
                    short.len()
                } else {
                    return None;
                };
                Some((score, v.scu))
            })
            .max_by_key(|(score, _)| *score)
            .map(|(_, scu)| scu)
    }

    /// Best trades from the deepest named place in `places` (local place last).
    pub fn suggest(
        &self,
        places: &[String],
        ship: Option<&str>,
        cargo_override: Option<f64>,
        budget: Option<f64>,
    ) -> TradeReport {
        let cache = self.cache.read().clone();
        let cargo = cargo_override.or_else(|| ship.and_then(|s| self.cargo_for(s))).filter(|c| *c > 0.0);
        let mut report = TradeReport {
            cargo_scu: cargo,
            ship: ship.map(str::to_owned),
            updated_unix: cache.fetched_unix,
            ready: !cache.prices.is_empty(),
            ..TradeReport::default()
        };

        let terminals: HashMap<u32, &Terminal> = cache
            .terminals
            .iter()
            .filter(|t| t.is_commodity())
            .map(|t| (t.id, t))
            .collect();

        // Deepest place first; never match on a system, planet or moon name alone.
        let broad: std::collections::HashSet<String> = cache
            .terminals
            .iter()
            .flat_map(|t| [&t.star_system_name, &t.planet_name, &t.moon_name])
            .filter_map(|n| n.as_deref().map(normalize))
            .collect();
        let mut here: Vec<&Terminal> = Vec::new();
        for place in places.iter().rev().take(2) {
            let wanted = normalize(place);
            if broad.contains(&wanted) {
                continue;
            }
            here = terminals.values().copied().filter(|t| t.matches(&wanted)).collect();
            if !here.is_empty() {
                report.location = Some(place.clone());
                break;
            }
        }
        if here.is_empty() {
            return report;
        }
        let system = here[0].star_system_name.clone();
        let here_orbit = here[0].id_orbit;
        report.system = system.clone();
        report.body = here[0].body();
        report.terminals = here.iter().filter_map(|t| t.name.clone()).collect();
        let here_ids: Vec<u32> = here.iter().map(|t| t.id).collect();
        let in_system = |id: &u32| {
            terminals
                .get(id)
                .is_some_and(|t| t.star_system_name == system)
        };

        // Best sell price per commodity in the same system, away from here.
        let mut best_sell: HashMap<u32, &Price> = HashMap::new();
        let mut best_sell_any: HashMap<u32, f64> = HashMap::new();
        for p in cache.prices.iter().filter(|p| p.price_sell > 0.0 && in_system(&p.id_terminal)) {
            let any = best_sell_any.entry(p.id_commodity).or_default();
            *any = any.max(p.price_sell);
            if here_ids.contains(&p.id_terminal) {
                continue;
            }
            let slot = best_sell.entry(p.id_commodity).or_insert(p);
            if p.price_sell > slot.price_sell {
                *slot = p;
            }
        }

        let mut buys: Vec<TradeSuggestion> = cache
            .prices
            .iter()
            .filter(|p| here_ids.contains(&p.id_terminal) && p.price_buy > 0.0)
            .filter_map(|p| {
                let sell = best_sell.get(&p.id_commodity)?;
                let margin = sell.price_sell - p.price_buy;
                if margin <= 0.0 {
                    return None;
                }
                // Only with a known hold: a budget alone would suggest thousands of SCU.
                let mut scu = cargo;
                if let Some(budget) = budget.filter(|b| *b > 0.0) {
                    scu = scu.map(|s| s.min((budget / p.price_buy).floor()));
                }
                if p.scu_buy > 0.0 {
                    scu = scu.map(|s| s.min(p.scu_buy));
                }
                let sell_at = terminals.get(&sell.id_terminal);
                Some(TradeSuggestion {
                    commodity: p.commodity_name.clone(),
                    buy_terminal: p.terminal_name.clone(),
                    buy_price: p.price_buy,
                    sell_terminal: sell.terminal_name.clone(),
                    sell_location: sell_at.map(|t| t.place()).unwrap_or_default(),
                    sell_body: sell_at.and_then(|t| t.body()),
                    sell_system: sell_at.and_then(|t| t.star_system_name.clone()),
                    distance_gm: sell_at.and_then(|t| self.distance(here_orbit, t.id_orbit)),
                    sell_price: sell.price_sell,
                    margin,
                    profit: scu.map(|s| s * margin),
                    scu,
                })
            })
            .collect();
        buys.sort_by(|a, b| {
            let key = |s: &TradeSuggestion| s.profit.unwrap_or(s.margin);
            key(b).total_cmp(&key(a))
        });
        buys.dedup_by(|a, b| a.commodity == b.commodity);
        buys.truncate(8);
        report.buys = buys;

        let mut sells: Vec<SellHere> = cache
            .prices
            .iter()
            .filter(|p| here_ids.contains(&p.id_terminal) && p.price_sell > 0.0)
            .map(|p| SellHere {
                commodity: p.commodity_name.clone(),
                terminal: p.terminal_name.clone(),
                price: p.price_sell,
                vs_best: best_sell_any
                    .get(&p.id_commodity)
                    .map_or(1.0, |best| p.price_sell / best),
            })
            .collect();
        sells.sort_by(|a, b| b.vs_best.total_cmp(&a.vs_best).then(b.price.total_cmp(&a.price)));
        sells.dedup_by(|a, b| a.commodity == b.commodity);
        sells.truncate(8);
        report.sells = sells;
        report
    }
}

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn pair_map(pairs: &[(u32, u32, f64)]) -> HashMap<(u32, u32), f64> {
    pairs.iter().map(|&(a, b, d)| (key(a, b), d)).collect()
}
