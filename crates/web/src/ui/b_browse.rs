//! "Jelajah semua" tiles (D03/M06): one coloured tile per category with a tilted cover, plus
//! the two computed tiles the API does not list (`/categories` returns stored ones only).

use api_types::Category;
use dioxus::prelude::*;

use super::cover::{Art, Cover};
use crate::routes::Route;

#[derive(Debug, Clone, PartialEq)]
pub struct BrowseTile {
    pub slug: String,
    pub name: String,
    pub color: String,
    pub image_url: Option<String>,
}

/// Slugs, names and colours from `nada_core::catalog`.
const VIRTUAL: [(&str, &str, &str); 2] = [("baru-diunggah", "Baru diunggah", "#8A3FA0"), ("paling-diputar", "Paling diputar", "#4B6B1F")];

/// Stored categories in API order, then the computed tiles.
pub fn browse_tiles(categories: &[Category]) -> Vec<BrowseTile> {
    categories
        .iter()
        .map(|c| BrowseTile { slug: c.slug.clone(), name: c.name.clone(), color: c.color.clone(), image_url: c.image_url.clone() })
        .chain(VIRTUAL.iter().map(|(slug, name, color)| BrowseTile {
            slug: (*slug).into(),
            name: (*name).into(),
            color: (*color).into(),
            image_url: None,
        }))
        .collect()
}

#[component]
pub fn CategoryTile(tile: BrowseTile) -> Element {
    let art = match &tile.image_url {
        Some(u) => Art::Image { small: u.clone(), medium: u.clone(), large: u.clone() },
        None => Art::seeded(&tile.slug),
    };
    rsx! {
        Link {
            to: Route::Genre { slug: tile.slug.clone() },
            class: "press relative block h-24 overflow-hidden rounded-10 p-3 text-16 font-extrabold text-white focus-visible:outline-2 focus-visible:outline-amber lg:h-28 lg:rounded-12 lg:p-4 lg:text-20",
            style: "background:{tile.color}",
            "{tile.name}"
            span { class: "absolute -right-2.5 -bottom-2 flex rotate-[18deg] rounded-6 shadow-card lg:-right-3.5 lg:-bottom-2.5",
                Cover { art, size: 64, class: "size-16 lg:size-[84px]" }
            }
        }
    }
}

#[component]
pub fn BrowseGrid(tiles: Vec<BrowseTile>) -> Element {
    rsx! {
        div { class: "grid grid-cols-2 gap-2.5 lg:grid-cols-4 lg:gap-4",
            for t in tiles {
                CategoryTile { key: "{t.slug}", tile: t }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_tiles_come_last() {
        let tiles = browse_tiles(&[]);
        let slugs: Vec<&str> = tiles.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs, ["baru-diunggah", "paling-diputar"]);
    }
}
