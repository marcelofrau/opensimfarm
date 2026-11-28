pub use sf3k_sim::CURRENT_FORMAT_VERSION;

pub const MAGIC: [u8; 4] = *b"SF3K";
pub const HEADER_LEN: usize = 16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_contract() {
        assert_eq!(MAGIC, [0x53, 0x46, 0x33, 0x4B]);
        assert_eq!(HEADER_LEN, 4 + 4 + 4 + 4);
        assert_eq!(CURRENT_FORMAT_VERSION, 1);
    }
}
