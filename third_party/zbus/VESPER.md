# D-Bus support for the desktop examples

Both WGPUI hosts use AccessKit and the file chooser portal on Linux. The
adapters still require zbus 5. They use this MIT-licensed library with a local
backport of the header handling fixed in [zbus 6.9.0](https://github.com/z-galaxy/zbus/pull/2251)
for [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html).

The library sources, README and license come from the
[zbus 5.19.0 archive](https://static.crates.io/crates/zbus/zbus-5.19.0.crate),
SHA-256 `5db4be7c075cb421e4b7ee645541604239bd243ba7c357511f4ff3a74b555907`.
The normalized [manifest](../../crates/vendor/zbus/Cargo.toml) points to these
sources and omits upstream development targets and their dependencies.

Only three source files differ. In `src/message/`, `field_code.rs` and
`fields.rs` distinguish invalid code zero from future field codes, consume
the extension values and continue parsing known fields. In `header.rs`,
deserialization retains known flag bits. The regression test runs with
`cargo test --locked -p basic-player --test dbus_headers` on Unix.
Desktop CI audits the upstream release separately for new advisories.

Remove both Cargo patches, this source tree, the vendor manifest, the test
dependency and the extra audit check when both hosts can resolve a patched
upstream release. Recheck both lockfiles and keep the MIT notice with any
binary that still contains this code.
