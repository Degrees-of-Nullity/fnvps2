//! The game's records as they are stored, for those who read their fields themselves.

use crate::Game;
use fnv_esm::raw::visit_records;
use fnv_esm::LoadOrder;
use std::error::Error;

pub struct Records<'a> {
    pub game: &'a Game,
    pub(crate) order: LoadOrder<'a>,
}

pub struct Record<'a> {
    pub id: u32,
    pub kind: [u8; 4],
    pub flags: u32,
    record: &'a fnv_esm::Record,
    plugin: usize,
    order: &'a LoadOrder<'a>,
}

impl Game {
    pub fn records(&self) -> Result<Records<'_>, Box<dyn Error>> {
        Ok(Records { game: self, order: LoadOrder::new(&self.plugins)? })
    }
}

impl Records<'_> {
    /// Every record of every plugin, and for what stands in a cell that cell. Of several with one number the last counts.
    pub fn visit(&self, mut f: impl FnMut(&Record, Option<u32>)) {
        for (plugin, p) in self.order.plugins.iter().enumerate() {
            visit_records(&p.nodes, &mut |record, groups| {
                let Some(id) = self.order.to_global(plugin, record.header.form_id) else { return };
                // Groups 8 to 10 hold what stands in a cell, and are labelled with it.
                let cell = groups.iter().rev().find(|g| (8..=10).contains(&g.group_type)).and_then(|g| self.order.to_global(plugin, g.label_u32()));
                f(&Record { id, kind: record.header.sig, flags: record.header.flags, record, plugin, order: &self.order }, cell);
            });
        }
    }

    /// The one that counts.
    pub fn find(&self, id: u32) -> Option<Record<'_>> {
        let (plugin, record) = fnv_world::fields::winner(&self.order, id)?;
        Some(Record { id, kind: record.header.sig, flags: record.header.flags, record, plugin, order: &self.order })
    }
}

impl Record<'_> {
    /// Its fields, in order: type and bytes. The error comes after those that could be read.
    pub fn fields(&self, f: impl FnMut(&[u8; 4], &[u8])) -> Result<(), String> {
        self.record.visit_subrecords(f).map_err(|e| e.to_string())
    }

    /// The record that a number stored in this one means: plugins count each other differently.
    pub fn form(&self, stored: u32) -> Option<u32> {
        self.order.to_global(self.plugin, stored)
    }
}
