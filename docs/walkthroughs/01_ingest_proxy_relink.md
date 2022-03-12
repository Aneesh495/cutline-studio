# Walkthrough 01: Media Ingest, Proxy Lifecycle, and Hash-Verified Relinking

Cutline Studio treats ingested media entries as content-addressed master records paired with optional resolution-scaled proxies.

## Source Traceability

- Media identity and relinking rules: [`crates/cs-media/src/proxy.rs`](../../crates/cs-media/src/proxy.rs)
- Proxy cache LRU quota policy: [`crates/cs-media/src/proxy_manager.rs`](../../crates/cs-media/src/proxy_manager.rs)
- Proxy sidecar cryptographic binding: [`crates/cs-media/src/proxy_sidecar.rs`](../../crates/cs-media/src/proxy_sidecar.rs)
- MP4 container atom probe and VFR table extraction: [`crates/cs-media/src/probe.rs`](../../crates/cs-media/src/probe.rs)
- Exif/GPS privacy scrubbing: [`crates/cs-media/src/privacy.rs`](../../crates/cs-media/src/privacy.rs)

## Step-by-Step Pipeline

1. **Master Fingerprinting**: `import_media_entry` hashes the source bytes via SHA-256 (`sha256_file`), inspects pixel dimensions and container timestamps (`stts` / `mdhd`), and registers a `MediaEntry` with `is_online = true`.
2. **Proxy Creation and Quota Bounding**: `generate_proxy_asset` downscales heavy video streams in linear color space (`BicubicKernel::CatmullRom`) and writes a sidecar `.proxy.json` binding the proxy digest back to the authoritative `master_sha256`. `ProxyCacheManifest::evict_over_quota` enforces disk bounds deterministically.
3. **Offline Master Blocking**: Attempting an archival master render (`proxy_mode = false`) when `entry.is_online == false` halts before encoding and emits `CutlineError::MediaOffline`.
4. **Hash-Verified Relink**: `relink_media_asset` recomputes SHA-256 on the candidate target file. Under strict identity mode (`require_exact_sha256 = true`), mismatched digests return `CutlineError::MediaIdentityMismatch` instead of silently substituting corrupted footage.
