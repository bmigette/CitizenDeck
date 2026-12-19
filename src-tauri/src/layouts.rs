//! Dashboard and deck layouts, stored on the PC so every device sees and edits the same set.
//! The backend treats a layout as opaque JSON with a string `id`: the UI owns its shape.

use std::path::PathBuf;

use parking_lot::RwLock;
use serde_json::Value;

const DEFAULTS: &str = include_str!("default_layouts.json");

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
        let layouts = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(defaults);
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
