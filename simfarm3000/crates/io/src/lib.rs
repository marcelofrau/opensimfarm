pub use sf3k_sim::CURRENT_FORMAT_VERSION;

use std::fmt;

use serde::{Deserialize, Serialize};
use sf3k_sim::WorldState;

pub const MAGIC: [u8; 4] = *b"SF3K";
pub const HEADER_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    pub format_version: u32,
    pub seed: u64,
    pub tick: u64,
    pub width: u32,
    pub height: u32,
    pub cash: i64,
    pub blob_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    BadMagic,
    UnsupportedFutureVersion { found: u32, supported: u32 },
    UnsupportedOldVersion { found: u32, supported: u32 },
    BadLength,
    Encode(String),
    Decode(String),
    HashMismatch,
    MetadataMismatch,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "not an .sfarm file"),
            Self::UnsupportedFutureVersion { found, supported } => {
                write!(f, "save version {found} is newer than supported {supported}")
            }
            Self::UnsupportedOldVersion { found, supported } => {
                write!(f, "save version {found} is older than supported {supported}")
            }
            Self::BadLength => write!(f, "truncated or padded .sfarm file"),
            Self::Encode(reason) => write!(f, "encode failed: {reason}"),
            Self::Decode(reason) => write!(f, "decode failed: {reason}"),
            Self::HashMismatch => write!(f, "state blob hash mismatch"),
            Self::MetadataMismatch => write!(f, "metadata does not match state blob"),
        }
    }
}

impl std::error::Error for SaveError {}

pub fn parse_meta(yaml: &str) -> Result<SaveMeta, SaveError> {
    noyalib::from_str(yaml).map_err(|e| SaveError::Decode(e.to_string()))
}

pub fn assemble(meta: &SaveMeta, blob: &[u8]) -> Result<Vec<u8>, SaveError> {
    if blake3::hash(blob).to_hex().to_string() != meta.blob_hash {
        return Err(SaveError::HashMismatch);
    }
    let yaml = noyalib::to_string(meta).map_err(|e| SaveError::Encode(e.to_string()))?;
    if yaml.len() > u32::MAX as usize || blob.len() > u32::MAX as usize {
        return Err(SaveError::BadLength);
    }
    let mut bytes = Vec::with_capacity(HEADER_LEN + yaml.len() + blob.len());
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(&meta.format_version.to_le_bytes());
    bytes.extend_from_slice(&(yaml.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    bytes.extend_from_slice(yaml.as_bytes());
    bytes.extend_from_slice(blob);
    Ok(bytes)
}

pub fn save(world: &WorldState) -> Result<Vec<u8>, SaveError> {
    let blob = postcard::to_allocvec(world).map_err(|e| SaveError::Encode(e.to_string()))?;
    let meta = SaveMeta {
        format_version: CURRENT_FORMAT_VERSION,
        seed: world.seed,
        tick: world.tick,
        width: world.width,
        height: world.height,
        cash: world.cash,
        blob_hash: blake3::hash(&blob).to_hex().to_string(),
    };
    assemble(&meta, &blob)
}

pub fn load(bytes: &[u8]) -> Result<(SaveMeta, WorldState), SaveError> {
    if bytes.len() < HEADER_LEN {
        return Err(SaveError::BadLength);
    }
    if bytes[..4] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    if version > CURRENT_FORMAT_VERSION {
        return Err(SaveError::UnsupportedFutureVersion {
            found: version,
            supported: CURRENT_FORMAT_VERSION,
        });
    }
    if version < CURRENT_FORMAT_VERSION {
        return Err(SaveError::UnsupportedOldVersion {
            found: version,
            supported: CURRENT_FORMAT_VERSION,
        });
    }
    let yaml_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let bin_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let expected = HEADER_LEN
        .checked_add(yaml_len)
        .and_then(|n| n.checked_add(bin_len))
        .ok_or(SaveError::BadLength)?;
    if bytes.len() != expected {
        return Err(SaveError::BadLength);
    }

    let yaml = std::str::from_utf8(&bytes[HEADER_LEN..HEADER_LEN + yaml_len])
        .map_err(|_| SaveError::Decode("metadata is not UTF-8".to_owned()))?;
    let meta: SaveMeta = noyalib::from_str(yaml).map_err(|e| SaveError::Decode(e.to_string()))?;
    let blob = &bytes[HEADER_LEN + yaml_len..];
    if blake3::hash(blob).to_hex().to_string() != meta.blob_hash {
        return Err(SaveError::HashMismatch);
    }
    let world: WorldState =
        postcard::from_bytes(blob).map_err(|e| SaveError::Decode(e.to_string()))?;
    if meta.seed != world.seed
        || meta.tick != world.tick
        || meta.width != world.width
        || meta.height != world.height
        || meta.cash != world.cash
    {
        return Err(SaveError::MetadataMismatch);
    }
    Ok((meta, world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf3k_sim::{TerrainStyle, WorldGen};

    fn sample_world() -> WorldState {
        WorldGen {
            seed: 42,
            style: TerrainStyle::Rolling,
        }
        .generate()
    }

    #[test]
    fn header_contract() {
        assert_eq!(MAGIC, [0x53, 0x46, 0x33, 0x4B]);
        assert_eq!(HEADER_LEN, 4 + 4 + 4 + 4);
        assert_eq!(CURRENT_FORMAT_VERSION, 1);
    }

    #[test]
    fn roundtrip_preserves_state_hash() {
        let world = sample_world();
        let bytes = save(&world).expect("save");
        let (meta, loaded) = load(&bytes).expect("load");
        assert_eq!(meta.format_version, CURRENT_FORMAT_VERSION);
        assert_eq!(world.state_hash(), loaded.state_hash());
        assert_eq!(bytes, save(&loaded).expect("re-save"));
    }

    #[test]
    fn rejects_future_version_before_decoding() {
        let mut bytes = save(&sample_world()).expect("save");
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            load(&bytes),
            Err(SaveError::UnsupportedFutureVersion { found: 2, supported: 1 })
        ));
    }

    #[test]
    fn detects_corrupted_blob() {
        let mut bytes = save(&sample_world()).expect("save");
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        assert_eq!(load(&bytes), Err(SaveError::HashMismatch));
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = save(&sample_world()).expect("save");
        bytes[0] = 0;
        assert_eq!(load(&bytes), Err(SaveError::BadMagic));
    }
}
