use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::layer::LayerKind;
use crate::app::rail::RailKind;
use crate::physical::set::SetRepo;
use crate::physical::{Element, Inventory};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snafu::{ResultExt, Snafu};
use std::collections::HashMap;
use tracing::trace;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Set [{id}] mentioned in inventory could not be found"))]
    SetUnknown { id: String },

    #[snafu(display(
        "LayerKind [{layer_kind:?}] could not be converted into an element, this should not happen"
    ))]
    UnknownLayerKind {
        layer_kind: LayerKind,
        source: crate::physical::element::Error,
    },

    #[snafu(display(
        "RailKind [{rail_kind:?}] could not be converted into an element, this should not happen"
    ))]
    UnknownRailKind {
        rail_kind: RailKind,
        source: crate::physical::element::Error,
    },
}

/// This is the physical counterpart to [`app::bom::BillOfMaterials`].
/// It contains a list of physical elements that you own or that are needed to build a track.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct BillOfMaterials {
    pub elements: HashMap<Element, i32>,
}

impl TryFrom<AppBillOfMaterials> for BillOfMaterials {
    type Error = Error;

    fn try_from(bom: AppBillOfMaterials) -> Result<Self, Error> {
        for layer_kind in bom.layers.keys() {
            Element::try_from(layer_kind).context(UnknownLayerKindSnafu {
                layer_kind: layer_kind.clone(),
            })?;
        }
        for rail_kind in bom.rails.keys() {
            Element::try_from(rail_kind).context(UnknownRailKindSnafu {
                rail_kind: rail_kind.clone(),
            })?;
        }
        Ok(BillOfMaterials {
            elements: BillOfMaterials::known_parts(&bom),
        })
    }
}

impl BillOfMaterials {
    /// The parts a course takes from the boxes, leaving out layer and rail
    /// kinds that have no known part.
    pub fn known_parts(bom: &AppBillOfMaterials) -> HashMap<Element, i32> {
        let mut elements: HashMap<Element, i32> = HashMap::new();

        for (layer_kind, layer_count) in bom.layers.iter() {
            if let Ok(element) = Element::try_from(layer_kind) {
                *elements.entry(element).or_insert(0) += layer_count;
            }
        }

        for (wall_kind, wall_count) in bom.walls.iter() {
            let entry = elements.entry(Element::from(wall_kind)).or_insert(0);
            *entry += wall_count;
        }

        for (rail_kind, rail_count) in bom.rails.iter() {
            if let Ok(element) = Element::try_from(rail_kind) {
                *elements.entry(element).or_insert(0) += rail_count;
            }
        }

        // Straight rails are counted by length in the app bill of materials
        // (small/medium/large fields), not as a rail kind, so add them here.
        for (count, element) in [
            (bom.rails_small, Element::StraightSmall),
            (bom.rails_medium, Element::StraightMedium),
            (bom.rails_large, Element::StraightLarge),
        ] {
            if count > 0 {
                *elements.entry(element).or_insert(0) += count;
            }
        }

        // Single balconies attached to walls (double balconies come in via the
        // DoubleBalcony tile kind).
        if bom.balconies > 0 {
            *elements.entry(Element::Balcony).or_insert(0) += bom.balconies;
        }

        if bom.connectors > 0 {
            *elements.entry(Element::Connector).or_insert(0) += bom.connectors;
        }

        for (tile_kind, tile_count) in bom.tiles.iter() {
            let converted_element = Element::elements_for_tilekind(tile_kind);
            for element in converted_element {
                let entry = elements.entry(element).or_insert(0);
                *entry += tile_count;
            }
        }

        elements
    }

    /// This sums up all elements from an inventory
    pub fn from_inventory(
        inventory: &Inventory,
        set_repo: &SetRepo,
    ) -> Result<BillOfMaterials, Error> {
        let mut elements = HashMap::new();

        for (set_name, set_count) in inventory.sets.iter() {
            match set_repo.sets.get(set_name) {
                None => {
                    return Err(Error::SetUnknown {
                        id: set_name.to_string(),
                    });
                }
                Some(set) => {
                    for (element, element_count) in set.content.iter() {
                        let entry = elements.entry(element.clone()).or_insert(0);
                        *entry += element_count * set_count;
                    }
                }
            }
        }

        for (extra_element, element_count) in inventory.extra_elements.iter() {
            let entry = elements.entry(extra_element.clone()).or_insert(0);
            *entry += element_count;
        }

        Ok(BillOfMaterials { elements })
    }

    pub fn subtract(&self, other: &BillOfMaterials) -> BillOfMaterials {
        let mut inventory = self.clone();
        for (element, element_count) in other.elements.iter() {
            let entry = inventory.elements.entry(element.clone()).or_insert(0);
            *entry -= element_count;
        }
        inventory
    }

    pub fn any_missing(&self) -> bool {
        for (element, element_count) in self.elements.iter() {
            if element_count < &0 {
                trace!("{:?} is missing {}", element, element_count.abs());
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Straight rails (counted by length in the app BOM) and wall balconies must
    /// appear in the physical bill of materials; previously both were dropped.
    #[test]
    fn straight_rails_and_balconies_are_counted() {
        let app = AppBillOfMaterials {
            rails_small: 2,
            rails_medium: 3,
            rails_large: 1,
            balconies: 4,
            rails: HashMap::from([(RailKind::Bernoulli, 5)]),
            ..Default::default()
        };

        let phys = BillOfMaterials::try_from(app).expect("converts");
        assert_eq!(phys.elements.get(&Element::StraightSmall), Some(&2));
        assert_eq!(phys.elements.get(&Element::StraightMedium), Some(&3));
        assert_eq!(phys.elements.get(&Element::StraightLarge), Some(&1));
        assert_eq!(phys.elements.get(&Element::Balcony), Some(&4));
        assert_eq!(phys.elements.get(&Element::Bernoulli), Some(&5));
    }

    /// Zero straight rails / balconies must not create spurious zero entries.
    #[test]
    fn no_spurious_zero_entries() {
        let phys = BillOfMaterials::try_from(AppBillOfMaterials::default()).expect("converts");
        assert!(!phys.elements.contains_key(&Element::StraightSmall));
        assert!(!phys.elements.contains_key(&Element::Balcony));
    }
}
