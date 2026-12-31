//! Playback-only chuck dimensions. Provenance: the inputs of super::inspect.
//! Keep geometry alive weakly to distinguish an allocator reusing its address.

use super::*;
use camcraft_app::schema::FixtureDef;
use std::sync::{Arc, Weak};

#[derive(Debug)]
struct Mesh(Weak<[Triangle]>);

impl PartialEq for Mesh {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

type Placed<T> = (T, Option<Location>, Option<Mesh>);

#[derive(PartialEq)]
struct Key {
    setup: Option<String>,
    declared: bool,
    carried: bool,
    bar: Option<Placed<Option<StockShape>>>,
    chucks: Vec<Placed<FixtureDef>>,
}

impl Key {
    fn read(world: &World) -> Self {
        let setup = setup::active(world);
        let here = setup.as_deref();
        let mesh = |e: &flecs_ecs::prelude::Entity| model::facets_of(world, e).map(|m| Mesh(Arc::downgrade(&m)));
        let bar =
            setup::stock_entity(world, here).map(|e| (model::stock_def_of(world, &e), model::transform_of(world, &e), mesh(&e)));
        let chucks = fixture::tagged(world, here)
            .into_iter()
            .filter_map(|(_, e)| {
                let d = fixture::def_of(world, &e)?;
                d.accessory.as_ref().is_some_and(chuck::is_chuck).then(|| (d, model::transform_of(world, &e), mesh(&e)))
            })
            .collect();
        Self {
            declared: setup_stock::has_declared_stock(world, here),
            carried: setup_stock::uses_carried_stock(world, here),
            setup,
            bar,
            chucks,
        }
    }
}

#[derive(Default)]
pub(crate) struct Cache {
    last: Option<(Key, Option<TurnSetup>)>,
    #[cfg(test)]
    pub(super) builds: usize,
}

impl Cache {
    pub(crate) fn get(&mut self, world: &World) -> Option<TurnSetup> {
        let key = Key::read(world);
        if let Some((prev, fit)) = &self.last
            && *prev == key
        {
            return *fit;
        }
        #[cfg(test)]
        {
            self.builds += 1;
        }
        let fit = inspect(world);
        self.last = Some((key, fit));
        fit
    }
}
