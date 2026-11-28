use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MANIFEST_VERSION: u32 = 1;
pub const TILE_SIZE_PX: [u32; 2] = [128, 64];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub tile_size_px: [u32; 2],
    #[serde(default)]
    pub sprites: BTreeMap<String, SpriteDef>,
    #[serde(default)]
    pub audio: AudioAssets,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteDef {
    pub path: String,
    pub size_px: [u32; 2],
    pub anchor_px: [u32; 2],
    #[serde(default)]
    pub footprint_cells: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioAssets {
    #[serde(default)]
    pub music: BTreeMap<String, String>,
    #[serde(default)]
    pub sfx: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    pub entries: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
}

pub fn parse_manifest(yaml: &str) -> Result<Manifest, noyalib::Error> {
    noyalib::from_str(yaml)
}

pub fn parse_catalog(yaml: &str) -> Result<Catalog, noyalib::Error> {
    noyalib::from_str(yaml)
}

pub fn validate_manifest(manifest: &Manifest) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    if manifest.version != MANIFEST_VERSION {
        errors.push(format!(
            "unsupported manifest version: {} (expected {MANIFEST_VERSION})",
            manifest.version
        ));
    }
    if manifest.tile_size_px != TILE_SIZE_PX {
        errors.push(format!(
            "tile_size_px must be {TILE_SIZE_PX:?}, got {:?}",
            manifest.tile_size_px
        ));
    }

    for (id, sprite) in &manifest.sprites {
        check_path(id, &sprite.path, &mut errors);
        if sprite.size_px[0] == 0 || sprite.size_px[1] == 0 {
            errors.push(format!("{id}: size_px must be non-zero"));
        }
        if sprite.anchor_px[0] > sprite.size_px[0] || sprite.anchor_px[1] > sprite.size_px[1] {
            errors.push(format!("{id}: anchor_px lies outside size_px"));
        }
        if let Some([w, h]) = sprite.footprint_cells
            && (w == 0 || h == 0)
        {
            errors.push(format!("{id}: footprint_cells must be non-zero"));
        }
    }

    for (id, path) in manifest
        .audio
        .music
        .iter()
        .chain(manifest.audio.sfx.iter())
    {
        check_path(id, path, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn check_path(id: &str, path: &str, errors: &mut Vec<String>) {
    if path.is_empty() {
        errors.push(format!("{id}: empty asset path"));
        return;
    }
    if path.to_ascii_lowercase().contains("extracted_assets") {
        errors.push(format!("{id}: path references extracted_assets"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_MANIFEST: &str = include_str!("../../../assets/manifest.yaml");
    const CATALOGS: [(&str, &str); 5] = [
        ("crops", include_str!("../../../data/catalog/crops.yaml")),
        ("machines", include_str!("../../../data/catalog/machines.yaml")),
        ("animals", include_str!("../../../data/catalog/animals.yaml")),
        ("buildings", include_str!("../../../data/catalog/buildings.yaml")),
        ("climates", include_str!("../../../data/catalog/climates.yaml")),
    ];

    fn sprite(path: &str) -> SpriteDef {
        SpriteDef {
            path: path.to_owned(),
            size_px: [128, 64],
            anchor_px: [64, 64],
            footprint_cells: Some([1, 1]),
        }
    }

    #[test]
    fn real_manifest_is_valid() {
        let manifest = parse_manifest(REAL_MANIFEST).expect("manifest parses");
        validate_manifest(&manifest).expect("manifest validates");
    }

    #[test]
    fn rejects_extracted_assets_path() {
        let mut manifest = parse_manifest(REAL_MANIFEST).expect("manifest parses");
        manifest.sprites.insert(
            "terrain.grass_0".to_owned(),
            sprite("../../extracted_assets/png/ega16til_face00.png"),
        );
        let errors = validate_manifest(&manifest).expect_err("must reject reference assets");
        assert!(errors.iter().any(|e| e.contains("extracted_assets")));
    }

    #[test]
    fn rejects_wrong_tile_size() {
        let mut manifest = parse_manifest(REAL_MANIFEST).expect("manifest parses");
        manifest.tile_size_px = [16, 16];
        let errors = validate_manifest(&manifest).expect_err("must reject tile size");
        assert!(errors.iter().any(|e| e.contains("tile_size_px")));
    }

    #[test]
    fn rejects_out_of_bounds_anchor() {
        let mut manifest = parse_manifest(REAL_MANIFEST).expect("manifest parses");
        manifest
            .sprites
            .insert("bad.sprite".to_owned(), sprite("sprites/bad.png"));
        manifest.sprites.get_mut("bad.sprite").unwrap().anchor_px = [200, 64];
        let errors = validate_manifest(&manifest).expect_err("must reject anchor");
        assert!(errors.iter().any(|e| e.contains("anchor_px")));
    }

    #[test]
    fn catalogs_parse_and_have_unique_ids() {
        for (name, yaml) in CATALOGS {
            let catalog: Catalog = noyalib::from_str(yaml).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(catalog.version, 1, "{name}");
            let mut ids: Vec<&str> = catalog.entries.iter().map(|e| e.id.as_str()).collect();
            ids.sort_unstable();
            let count = ids.len();
            ids.dedup();
            assert_eq!(ids.len(), count, "{name} has duplicate ids");
        }
    }
}
