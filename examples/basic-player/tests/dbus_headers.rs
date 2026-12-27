#![cfg(unix)]

use zbus::Message;
use zbus::message::Header;
use zbus::zvariant::{Endian, serialized::Data};

// The Unix accessibility and portal adapters share this D-Bus decoder.
// Exercise the wire format without connecting to a desktop session.
#[test]
fn extension_fields_and_flags_preserve_known_header_values()
-> Result<(), Box<dyn std::error::Error>> {
    for endian in [Endian::Little, Endian::Big] {
        let message = Message::method_call("/", "Ping")?
            .interface("org.example.Test")?
            .endian(endian)
            .build(&())?;
        let data = message.data();
        let mut bytes = data.bytes().to_vec();
        // The fixed header and the first aligned path field occupy 32 bytes.
        assert_eq!(bytes[32], 2);
        for code in [10, 127, 255] {
            bytes[32] = code;
            for flags in 0..=u8::MAX {
                bytes[2] = flags;
                let wire = Data::new(bytes.as_slice(), data.context());
                let (header, _) = wire.deserialize::<Header<'_>>()?;
                assert_eq!(header.primary().flags().bits(), flags & 7);
                assert_eq!(header.path().map(|v| v.as_str()), Some("/"));
                assert!(header.interface().is_none());
                assert_eq!(header.member().map(|v| v.as_str()), Some("Ping"));
            }
        }

        // Zero is reserved. ReplySerial requires a u32, not an interface string.
        bytes[2] = 0;
        for code in [0, 5] {
            bytes[32] = code;
            let wire = Data::new(bytes.as_slice(), data.context());
            assert!(wire.deserialize::<Header<'_>>().is_err());
        }
    }
    Ok(())
}
