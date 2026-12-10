//! The kept bindless tables on the device (lead, 2026-12-06; `renderer/table_request.rs`):
//! one set per guest table (`table_set.rs`), kept across draws and batches. A draw brings each
//! table's changed elements; they are written before it is recorded (`table_apply.rs`). A
//! table that recorded draws still hold ends their batch first (`Flush::TableChanged`), so no
//! draw sees an element it didn't bind. One image per distinct T# (its words and the program's
//! image type), made on first use and shared by every element and table that shows it while
//! any holds it (`TableImageIndex`). The pipeline's layout has each table's set after the
//! stages' sets, and its module's table variable is moved there (`table_spirv.rs`).

#[path = "table_apply.rs"]
mod table_apply;
#[path = "table_set.rs"]
pub(super) mod table_set;
#[path = "table_spirv.rs"]
pub(super) mod table_spirv;
#[path = "table_targets.rs"]
mod table_targets;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use shader::ImageShape;

use super::batch::Load;
use super::{DrawObjects, RenderDevice};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::platform::resources::Image;
use crate::services::renderer::request::{Bound, DrawRequest, StoredKey, TableKey, TableUse};
use table_set::DeviceTable;
pub(crate) use table_set::TableImage;

type Index = HashMap<([u32; 8], ImageShape), Weak<TableImage>>;

/// The tables' images by the T#'s words and the program's image type, looked up without the
/// device (the interpreter builds a draw while the recorder records, docs/12 F4). A look that
/// finds one holds it, so the draw that brings it has it on the device.
#[derive(Clone, Default)]
pub(crate) struct TableImageIndex(Arc<Mutex<Index>>);

impl TableImageIndex {
    pub fn made(&self, words: &[u32; 8], shape: ImageShape) -> Option<Arc<TableImage>> {
        let index = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        index.get(&(*words, shape)).and_then(Weak::upgrade)
    }

    fn insert(&self, words: [u32; 8], shape: ImageShape, image: &Arc<TableImage>) {
        let mut index = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Images no element holds any more are let go as the index doubles.
        if index.len().is_power_of_two() {
            index.retain(|_, image| image.strong_count() > 0);
        }
        index.insert((words, shape), Arc::downgrade(image));
    }
}

#[derive(Default)]
pub(super) struct DeviceTables {
    tables: HashMap<TableKey, Arc<DeviceTable>>,
    index: TableImageIndex,
}

impl DeviceTables {
    /// The table at `key`, for a draw to hold.
    fn held(&self, key: &TableKey) -> Result<Arc<DeviceTable>, Error> {
        let table = self.tables.get(key);
        let missing = || Error::Driver(format!("no kept table at {:#x}", key.address));
        table.map(Arc::clone).ok_or_else(missing)
    }
}

/// The draw's table uses, the vertex stage's then the pixel stage's (`key_parts::tables`).
fn uses(request: &DrawRequest) -> impl Iterator<Item = &TableUse> {
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    bound.filter_map(|(_, bound)| match bound {
        Bound::Table(used) => Some(used),
        _ => None,
    })
}

impl RenderDevice {
    /// The kept tables' images, to look up without the device.
    pub fn table_images(&self) -> TableImageIndex {
        self.held.tables.index.clone()
    }

    /// The draw's objects, its kept tables' sets after its stages': its targets first, then
    /// its tables (a changed one, or one whose target was made again, may end the batch).
    pub(super) fn objects(
        &mut self,
        request: &DrawRequest,
        stored: &[(StoredKey, &Image)],
    ) -> Result<(DrawObjects, Load), Error> {
        self.ensure_targets(request)?;
        if let Some(depth) = &request.depth {
            self.held.planes.note(depth);
        }
        let mut shown = HashSet::new();
        let tables = self.kept_tables(request, &mut shown)?;
        if !self.batch.is_open() {
            self.held.parts.shared.clear();
        }
        let (mut objects, load) = DrawObjects::build(
            &self.context,
            request,
            &self.targets,
            &mut self.held,
            stored,
        )?;
        objects.add_tables(tables, shown.into_iter().collect());
        Ok((objects, load))
    }

    /// The draw's tables, in the order of its pipeline's table sets, each written as its use
    /// brings it; the targets they show go in `shown`. Refused by name: a device without kept
    /// tables, tables past its limits, and a use out of step with the table.
    fn kept_tables(
        &mut self,
        request: &DrawRequest,
        shown: &mut HashSet<u64>,
    ) -> Result<Vec<Arc<DeviceTable>>, Error> {
        let all: Vec<&TableUse> = uses(request).collect();
        if all.is_empty() {
            return Ok(Vec::new());
        }
        let supported = &self.context.supported;
        let limits = supported.kept_tables.filter(|_| supported.image_tables);
        let limits = limits.ok_or_else(|| {
            Error::Unsupported(
                "a draw with a bindless table, on a device without update-after-bind, \
                 partially bound arrays of sampled images and samplers"
                    .into(),
            )
        })?;
        let kind = |used: &&TableUse| {
            let kind = super::key_parts::table_kind(used.key.kind);
            (kind, used.key.elements())
        };
        limits.check(&all.iter().map(kind).collect::<Vec<_>>())?;
        let tables = &self.held.tables;
        let held = |used: &&TableUse| {
            let changed = !used.changes.is_empty() || tables.stale(&used.key, &self.targets);
            let table = tables.tables.get(&used.key);
            changed && table.is_some_and(|it| Arc::strong_count(it) > 1)
        };
        if all.iter().any(held) {
            self.finish(Flush::TableChanged)?;
        }
        let held = &mut *self.held;
        let targets = &mut *self.targets;
        let mut done: Vec<TableKey> = Vec::new();
        let mut sets = Vec::with_capacity(all.len());
        for used in all {
            let repeated = done.contains(&used.key);
            let parts = (&mut held.textures, &mut held.samplers, &mut *targets);
            held.tables.apply(&self.context, used, repeated, parts)?;
            held.tables
                .refresh(&used.key, (targets, &self.context), shown)?;
            sets.push(held.tables.held(&used.key)?);
            done.push(used.key);
        }
        Ok(sets)
    }
}
