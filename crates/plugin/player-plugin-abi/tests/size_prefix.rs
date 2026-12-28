use player_plugin_abi::author::PluginError;
use player_plugin_abi::checked::{alignment_and_minimum_size, require_size};

#[test]
fn abi_header_checks_both_alignments_before_reading_the_size() {
    #[repr(C, align(8))]
    struct Header([u32; 4]);
    let storage = Header([16, 8, 0, 0]);
    let aligned = &raw const storage;
    let unaligned_prefix = aligned.cast::<u8>().wrapping_add(1);
    let unaligned_struct = aligned.wrapping_byte_add(4);
    let null = std::ptr::null::<Header>();
    let invalid = Err(PluginError::Contract("null or unaligned ABI struct"));

    assert!(alignment_and_minimum_size(aligned));
    assert!(!alignment_and_minimum_size(unaligned_prefix));
    assert!(!alignment_and_minimum_size(unaligned_struct));
    assert!(!alignment_and_minimum_size(null));
    // SAFETY: each non-null address has at least four initialized bytes in
    // storage. Only the aligned pointer may be read as a size prefix.
    unsafe {
        assert_eq!(require_size(aligned, 16), Ok(()));
        assert_eq!(
            require_size(aligned, 17),
            Err(PluginError::Contract("undersized ABI struct"))
        );
        assert_eq!(require_size(unaligned_prefix, 4), invalid);
        assert_eq!(require_size(unaligned_struct, 4), invalid);
        assert_eq!(require_size(null, 4), invalid);
    }
}
