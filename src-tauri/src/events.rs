//! Turns changes between snapshots into a short event history shared by every device:
//! arrivals, quantum jumps, contract progress, deaths, CrimeStat changes.

use std::collections::VecDeque;

use serde::Serialize;

use crate::snapshot::Snapshot;

const KEEP: usize = 60;

#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub id: u64,
    pub at_ms: u64,
    /// `location`, `quantum`, `arrived`, `contract`, `objective`, `died`, `revived`, `crime`,
    /// `armistice_in`, `armistice_out`. The UI translates it.
    pub kind: &'static str,
    pub text: Option<String>,
}

#[derive(Default)]
pub struct Log {
    next_id: u64,
    events: VecDeque<Event>,
}

impl Log {
    pub fn recent(&self) -> Vec<Event> {
        self.events.iter().rev().cloned().collect()
    }

    fn push(&mut self, kind: &'static str, text: Option<String>) -> Event {
        self.next_id += 1;
        let event = Event {
            id: self.next_id,
            at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or_default(),
            kind,
            text,
        };
        self.events.push_back(event.clone());
        while self.events.len() > KEEP {
            self.events.pop_front();
        }
        event
    }

    /// Records what changed from `prev` to `cur` and returns the new events.
    pub fn diff(&mut self, prev: &Snapshot, cur: &Snapshot, life: Option<&'static str>) -> Vec<Event> {
        let mut out = Vec::new();
        // A frame with no player (menus, loading) is not a change of place.
        if !prev.has_actor || !cur.has_actor {
            if let Some(kind) = life {
                out.push(self.push(kind, None));
            }
            return out;
        }

        let deepest = |s: &Snapshot| {
            s.location
                .as_ref()
                .filter(|l| l.hierarchy.len() > 1)
                .and_then(|l| l.hierarchy.last())
                .map(|p| p.name.clone())
        };
        if let (before, Some(after)) = (deepest(prev), deepest(cur)) {
            if before.as_ref() != Some(&after) {
                out.push(self.push("location", Some(after)));
            }
        }

        fn qt(s: &Snapshot) -> &str {
            s.quantum.as_ref().map_or("", |q| q.state.as_str())
        }
        if qt(cur) == "TRAVELING" && qt(prev) != "TRAVELING" {
            let dest = cur.quantum.as_ref().and_then(|q| q.destination.as_ref()).map(|p| p.name.clone());
            out.push(self.push("quantum", dest));
        }
        if qt(prev) == "TRAVELING" && qt(cur) != "TRAVELING" {
            let dest = prev.quantum.as_ref().and_then(|q| q.destination.as_ref()).map(|p| p.name.clone());
            out.push(self.push("arrived", dest));
        }

        match (&prev.contract, &cur.contract) {
            (before, Some(after)) if before.as_ref().map(|c| &c.title) != Some(&after.title) => {
                out.push(self.push("contract", Some(after.title.clone())));
            }
            (Some(before), Some(after)) if after.objective.is_some() && before.objective != after.objective => {
                out.push(self.push("objective", after.objective.clone()));
            }
            _ => {}
        }

        let crime = |s: &Snapshot| s.fields.get("crime_stat").and_then(|r| r.n).unwrap_or(0.0);
        if crime(cur) > crime(prev) {
            out.push(self.push("crime", Some(format!("{}", crime(cur)))));
        }

        if let (Some(a), Some(b)) = (&prev.location, &cur.location) {
            if a.armistice != b.armistice {
                out.push(self.push(if b.armistice { "armistice_in" } else { "armistice_out" }, None));
            }
        }

        if let Some(kind) = life {
            out.push(self.push(kind, None));
        }
        out
    }
}
