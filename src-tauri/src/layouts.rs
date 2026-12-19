//! Dashboard and deck layouts, stored on the PC so every device sees and edits the same set.
//! The backend treats a layout as opaque JSON with a string `id`: the UI owns its shape.

use std::path::PathBuf;

use parking_lot::RwLock;
use serde_json::Value;

const DEFAULTS: &str = include_str!("default_layouts.json");
/// Default layouts that shipped before the defaults were tracked.
const FIRST_DEFAULTS: [&str; 3] = ["cockpit", "tablet", "deck"];

pub struct Store {
    path: PathBuf,
    layouts: RwLock<Vec<Value>>,
}

fn id_of(layout: &Value) -> Option<&str> {
    layout.get("id").and_then(Value::as_str)
}

impl Store {
    pub fn load(dir: PathBuf) -> Self {
        let path = dir.join("layouts.json");
        let seen_path = dir.join("layouts-defaults.json");
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok())
            .filter(|l| !l.is_empty());
        let layouts = match saved {
            None => defaults(),
            Some(mut layouts) => {
                // Add default layouts released since this file was made, once: a default the
                // player deleted stays deleted.
                let seen: Vec<String> = std::fs::read(&seen_path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_else(|| FIRST_DEFAULTS.map(str::to_owned).to_vec());
                let fresh: Vec<Value> = defaults()
                    .into_iter()
                    .filter(|d| id_of(d).is_some_and(|id| !seen.iter().any(|s| s == id)))
                    .filter(|d| !layouts.iter().any(|l| id_of(l) == id_of(d)))
                    .collect();
                if !fresh.is_empty() {
                    layouts.splice(0..0, fresh);
                    if let Err(e) = crate::settings::save_json(&path, &layouts) {
                        tracing::warn!("saving layouts: {e:#}");
                    }
                }
                layouts
            }
        };
        let ids: Vec<String> = defaults().iter().filter_map(id_of).map(str::to_owned).collect();
        if let Err(e) = crate::settings::save_json(&seen_path, &ids) {
            tracing::warn!("saving layout defaults list: {e:#}");
        }
        Self {
            path,
            layouts: RwLock::new(layouts),
        }
    }

    pub fn all(&self) -> Vec<Value> {
        self.layouts.read().clone()
    }

    pub fn upsert(&self, layout: Value) -> anyhow::Result<()> {
        let Some(id) = id_of(&layout).map(str::to_owned) else {
            anyhow::bail!("layout has no id");
        };
        let mut layouts = self.layouts.write();
        match layouts.iter_mut().find(|l| id_of(l) == Some(id.as_str())) {
            Some(slot) => *slot = layout,
            None => layouts.push(layout),
        }
        crate::settings::save_json(&self.path, &*layouts)
    }

    pub fn delete(&self, id: &str) -> anyhow::Result<()> {
        let mut layouts = self.layouts.write();
        layouts.retain(|l| id_of(l) != Some(id));
        if layouts.is_empty() {
            *layouts = defaults();
        }
        crate::settings::save_json(&self.path, &*layouts)
    }

    pub fn reset(&self) -> anyhow::Result<()> {
        let mut layouts = self.layouts.write();
        *layouts = defaults();
        crate::settings::save_json(&self.path, &*layouts)
    }
}

fn defaults() -> Vec<Value> {
    serde_json::from_str(DEFAULTS).expect("default_layouts.json is valid")
}
