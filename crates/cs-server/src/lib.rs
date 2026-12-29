//! HTTP + JSON + PNG studio server wiring the web shell directly to the Rust domain core.

pub mod audit_routes;
pub mod batch_routes;
pub mod routes_ext;
pub mod session_routes;

use cs_core::{ColorSpace, CutlineError, MediaId, Result};
use cs_jobs::{run_or_resume_video_export, ExportJobRequest, ExportPresetKind};
use cs_media::{
    measure_audio_meters, mix_sequence_audio, probe_external_ffmpeg, relink_media_asset,
    save_image, AudioBuffer, ImageExportFormat, ImageSaveOptions, MediaSourceProvider,
};
use cs_otio::export_sequence_to_otio;
use cs_render::{
    build_frame_render_plan, composite_frame_gpu_or_fallback, compute_dirty_tiles_for_clip_edit,
    compute_scopes, GpuComputeContext, TileCache,
};
use cs_timeline::Project;
use cs_undo::{load_project, save_project_atomic, AutosaveWal, EditAction, UndoStack};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub struct StudioState {
    pub project_path: PathBuf,
    pub project: Project,
    pub undo: UndoStack,
    pub wal: AutosaveWal,
    pub tile_cache: TileCache,
    pub gpu: Option<GpuComputeContext>,
    pub proxy_preview: bool,
    pub audio_sources: HashMap<MediaId, AudioBuffer>,
    pub last_render_ms: f64,
    pub last_affected_tiles: usize,
}

impl StudioState {
    pub fn load(project_path: &Path) -> Result<Self> {
        let project = load_project(project_path)?;
        let cache_bytes = project.budget.max_tile_cache_bytes;
        let gpu = GpuComputeContext::try_new();
        let mut audio_sources = HashMap::new();
        for (id, entry) in &project.media {
            if entry.has_audio {
                let p = Path::new(&entry.master_path);
                if p.exists() {
                    if let Ok(buf) = cs_media::decode_wav(p) {
                        audio_sources.insert(*id, buf);
                    }
                }
            }
        }
        Ok(Self {
            project_path: project_path.to_path_buf(),
            project,
            undo: UndoStack::default(),
            wal: AutosaveWal::new(project_path),
            tile_cache: TileCache::new(cache_bytes),
            gpu,
            proxy_preview: true,
            audio_sources,
            last_render_ms: 0.0,
            last_affected_tiles: 0,
        })
    }
}

#[derive(Debug, Deserialize)]
struct ProxyToggleBody {
    media_id: Option<MediaId>,
    use_proxy: bool,
}

#[derive(Debug, Deserialize)]
struct RelinkBody {
    media_id: MediaId,
    new_path: String,
    require_exact_sha256: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct PresetApplyBody {
    preset_index: usize,
    media_id: Option<MediaId>,
}

#[derive(Debug, Deserialize)]
struct ExportBody {
    job_id: Option<String>,
    preset: Option<ExportPresetKind>,
    out_dir: Option<String>,
    proxy_mode: Option<bool>,
    cancel_after_frames: Option<u64>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize)]
struct ApiResponse<T: Serialize> {
    ok: bool,
    data: T,
}

pub fn serve_studio(project_path: &Path, web_dist: &Path, port: u16) -> Result<()> {
    let state = Arc::new(Mutex::new(StudioState::load(project_path)?));
    let addr = format!("127.0.0.1:{port}");
    let server = Server::http(&addr).map_err(|e| CutlineError::IoError {
        message: format!("failed to bind {addr}: {e}"),
    })?;
    println!("Cutline Studio server listening on http://{addr}");

    for mut req in server.incoming_requests() {
        let url = req.url().to_string();
        let method = req.method().clone();
        match handle_request(&mut req, &method, &url, &state, web_dist) {
            Ok(resp) => {
                let _ = req.respond(resp);
            }
            Err(err) => {
                let body = serde_json::json!({
                    "ok": false,
                    "error": err.to_string(),
                })
                .to_string()
                .into_bytes();
                let resp = Response::from_data(body)
                    .with_status_code(StatusCode(400))
                    .with_header(json_header())
                    .with_header(cors_header());
                let _ = req.respond(resp);
            }
        }
    }
    Ok(())
}

fn handle_request(
    req: &mut Request,
    method: &Method,
    url: &str,
    state: &Arc<Mutex<StudioState>>,
    web_dist: &Path,
) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));

    if method == &Method::Options {
        return Ok(Response::from_data(Vec::new())
            .with_status_code(StatusCode(204))
            .with_header(cors_header())
            .with_header(cors_methods_header())
            .with_header(cors_headers_header()));
    }

    match (method, path) {
        (Method::Get, "/api/health") => {
            let st = state.lock().unwrap();
            let codec = probe_external_ffmpeg();
            let payload = serde_json::json!({
                "ok": true,
                "project_name": st.project.name,
                "gpu_available": st.gpu.is_some(),
                "gpu_adapter": st.gpu.as_ref().map(|g| g.adapter_name.clone()),
                "cache_stats": st.tile_cache.stats(),
                "codec_status": codec,
                "proxy_preview": st.proxy_preview,
            });
            respond_json(req, &payload)
        }
        (Method::Get, "/api/project") => {
            let st = state.lock().unwrap();
            let payload = serde_json::json!({
                "ok": true,
                "project": st.project,
                "undo_depth": st.undo.undo_len(),
                "redo_depth": st.undo.redo_len(),
                "undo_labels": st.undo.history_labels(),
                "proxy_preview": st.proxy_preview,
                "last_render_ms": st.last_render_ms,
                "last_affected_tiles": st.last_affected_tiles,
                "cache_stats": st.tile_cache.stats(),
            });
            respond_json(req, &payload)
        }
        (Method::Post, "/api/edit") => {
            let body = read_body(req)?;
            let action: EditAction = serde_json::from_slice(&body)?;
            let mut st = state.lock().unwrap();
            let mut proj = st.project.clone();
            let entry = st.undo.apply(&mut proj, action.clone())?;
            st.wal.append_action(&action, &proj)?;

            let seq = proj.root_sequence()?;
            let dims = seq.dimensions;
            let tile_size = proj.budget.tile_size;
            let root_id = proj.root_sequence_id;
            let affected_coords = if let Some(clip) = seq.tracks.first().and_then(|t| t.clips.first()) {
                compute_dirty_tiles_for_clip_edit(dims, tile_size, clip, None)
            } else {
                Vec::new()
            };
            let affected_len = affected_coords.len();
            st.tile_cache
                .invalidate_tiles(root_id, 0, 10_000, &affected_coords);
            st.project = proj;
            st.last_affected_tiles = affected_len;

            let payload = serde_json::json!({
                "ok": true,
                "entry_label": entry.label,
                "undo_depth": st.undo.undo_len(),
                "redo_depth": st.undo.redo_len(),
                "affected_tiles": affected_len,
                "project": st.project,
            });
            respond_json(req, &payload)
        }
        (Method::Post, "/api/undo") => {
            let mut st = state.lock().unwrap();
            let mut proj = st.project.clone();
            let label = st.undo.undo(&mut proj)?;
            let root_id = proj.root_sequence_id;
            st.tile_cache.invalidate_tiles(root_id, 0, 10_000, &[]);
            st.project = proj;
            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "undone": label,
                    "undo_depth": st.undo.undo_len(),
                    "redo_depth": st.undo.redo_len(),
                    "project": st.project,
                }),
            )
        }
        (Method::Post, "/api/redo") => {
            let mut st = state.lock().unwrap();
            let mut proj = st.project.clone();
            let label = st.undo.redo(&mut proj)?;
            let root_id = proj.root_sequence_id;
            st.tile_cache.invalidate_tiles(root_id, 0, 10_000, &[]);
            st.project = proj;
            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "redone": label,
                    "undo_depth": st.undo.undo_len(),
                    "redo_depth": st.undo.redo_len(),
                    "project": st.project,
                }),
            )
        }
        (Method::Post, "/api/save") => {
            let mut st = state.lock().unwrap();
            let proj = st.project.clone();
            st.wal.checkpoint(&proj)?;
            save_project_atomic(&proj, &st.project_path)?;
            respond_json(req, &serde_json::json!({ "ok": true, "saved": st.project_path }))
        }
        (Method::Post, "/api/proxy/toggle") => {
            let body: ProxyToggleBody = serde_json::from_slice(&read_body(req)?)?;
            let mut st = state.lock().unwrap();
            if let Some(mid) = body.media_id {
                if let Some(m) = st.project.media.get_mut(&mid) {
                    m.use_proxy = body.use_proxy;
                }
            } else {
                st.proxy_preview = body.use_proxy;
            }
            let root_id = st.project.root_sequence_id;
            st.tile_cache.invalidate_tiles(root_id, 0, 10_000, &[]);
            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "proxy_preview": st.proxy_preview,
                    "project": st.project,
                }),
            )
        }
        (Method::Post, "/api/media/relink") => {
            let body: RelinkBody = serde_json::from_slice(&read_body(req)?)?;
            let mut st = state.lock().unwrap();
            let entry = st
                .project
                .media
                .get_mut(&body.media_id)
                .ok_or_else(|| CutlineError::NotFound {
                    entity: "Media".into(),
                    id: body.media_id.to_string(),
                })?;
            relink_media_asset(
                entry,
                Path::new(&body.new_path),
                body.require_exact_sha256.unwrap_or(false),
            )?;
            respond_json(req, &serde_json::json!({ "ok": true, "project": st.project }))
        }
        (Method::Post, "/api/preset/apply") => {
            let body: PresetApplyBody = serde_json::from_slice(&read_body(req)?)?;
            let mut st = state.lock().unwrap();
            let preset = st
                .project
                .photo_presets
                .get(body.preset_index)
                .cloned()
                .ok_or_else(|| CutlineError::NotFound {
                    entity: "PhotoPreset".into(),
                    id: body.preset_index.to_string(),
                })?;
            let mut proj = st.project.clone();
            if let Some(mid) = body.media_id {
                let m = proj.media.get(&mid).ok_or_else(|| CutlineError::NotFound {
                    entity: "Media".into(),
                    id: mid.to_string(),
                })?;
                let mut stack = m.photo_stack.clone();
                preset.apply_to(&mut stack);
                st.undo
                    .apply(&mut proj, EditAction::SetMediaPhotoStack { media_id: mid, stack })?;
            } else {
                let ids: Vec<MediaId> = proj.media.keys().copied().collect();
                st.undo.begin_group(&proj, format!("Batch Preset: {}", preset.name))?;
                for mid in ids {
                    let mut stack = proj.media.get(&mid).unwrap().photo_stack.clone();
                    preset.apply_to(&mut stack);
                    st.undo
                        .apply(&mut proj, EditAction::SetMediaPhotoStack { media_id: mid, stack })?;
                }
                st.undo.commit_group(&proj)?;
            }
            st.project = proj;
            respond_json(req, &serde_json::json!({ "ok": true, "project": st.project }))
        }
        (Method::Get, "/api/render/frame") => {
            let frame_idx = parse_query_u64(query, "frame").unwrap_or(0);
            let proxy_q = parse_query_bool(query, "proxy");
            let mut st = state.lock().unwrap();
            let use_proxy = proxy_q.unwrap_or(st.proxy_preview);
            let proj = st.project.clone();
            let plan = build_frame_render_plan(&proj, proj.root_sequence_id, frame_idx, ColorSpace::Srgb)?;
            let sources = MediaSourceProvider::from_project(&proj);
            let tile_size = proj.budget.tile_size;
            let gpu_ptr = st.gpu.take();
            let (out, _backend) = composite_frame_gpu_or_fallback(
                gpu_ptr.as_ref(),
                &plan,
                &sources,
                Some(&mut st.tile_cache),
                tile_size,
                use_proxy,
                false,
            )?;
            st.gpu = gpu_ptr;
            st.last_render_ms = out.render_time_ms;

            let tmp = std::env::temp_dir().join(format!("cutline_srv_{}.png", uuid::Uuid::new_v4()));
            save_image(
                &out.buffer,
                &tmp,
                ImageSaveOptions {
                    format: ImageExportFormat::Png,
                    strip_privacy_metadata: false,
                    jpeg_quality: 90,
                },
            )?;
            let png_bytes = fs::read(&tmp)?;
            let _ = fs::remove_file(&tmp);
            Ok(Response::from_data(png_bytes)
                .with_header(Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]).unwrap())
                .with_header(cors_header()))
        }
        (Method::Get, "/api/render/scopes") => {
            let frame_idx = parse_query_u64(query, "frame").unwrap_or(0);
            let proxy_q = parse_query_bool(query, "proxy");
            let mut st = state.lock().unwrap();
            let use_proxy = proxy_q.unwrap_or(st.proxy_preview);
            let proj = st.project.clone();
            let plan = build_frame_render_plan(&proj, proj.root_sequence_id, frame_idx, ColorSpace::Srgb)?;
            let sources = MediaSourceProvider::from_project(&proj);
            let tile_size = proj.budget.tile_size;
            let gpu_ptr = st.gpu.take();
            let (out, backend) = composite_frame_gpu_or_fallback(
                gpu_ptr.as_ref(),
                &plan,
                &sources,
                Some(&mut st.tile_cache),
                tile_size,
                use_proxy,
                false,
            )?;
            st.gpu = gpu_ptr;
            st.last_render_ms = out.render_time_ms;
            let scopes = compute_scopes(&out.buffer);
            let audio_buf = mix_sequence_audio(&proj, proj.root_sequence_id, &st.audio_sources)?;
            let meters = measure_audio_meters(&audio_buf);
            let timecode = proj
                .root_sequence()?
                .timebase
                .frame_to_timecode(frame_idx)?
                .to_string();

            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "frame": frame_idx,
                    "timecode": timecode,
                    "backend_used": backend,
                    "proxy_mode": use_proxy,
                    "render_time_ms": out.render_time_ms,
                    "tiles_rendered": out.tiles_rendered,
                    "tiles_cached": out.tiles_cached,
                    "diagnostics": out.diagnostics,
                    "scopes": scopes,
                    "audio_meters": meters,
                }),
            )
        }
        (Method::Get, "/api/otio/export") => {
            let st = state.lock().unwrap();
            let (doc, report) =
                export_sequence_to_otio(&st.project, st.project.root_sequence()?)?;
            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "otio": doc,
                    "report": report,
                }),
            )
        }
        (Method::Get, "/api/exchange/bundle") => {
            let st = state.lock().unwrap();
            let bundle = routes_ext::build_exchange_bundle_json(&st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "bundle": bundle }))
        }
        (Method::Get, "/api/media/diagnostics") => {
            let st = state.lock().unwrap();
            let diag = routes_ext::build_media_diagnostics_json(&st.project, &st.audio_sources)?;
            respond_json(req, &serde_json::json!({ "ok": true, "diagnostics": diag }))
        }
        (Method::Get, "/api/analytics") => {
            let st = state.lock().unwrap();
            let payload = batch_routes::build_analytics_json(&st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "analytics": payload }))
        }
        (Method::Get, "/api/presets") => {
            respond_json(req, &serde_json::json!({ "ok": true, "catalog": batch_routes::list_builtin_presets_json() }))
        }
        (Method::Post, "/api/search") => {
            let body: batch_routes::SearchRequest = serde_json::from_slice(&read_body(req)?)?;
            let st = state.lock().unwrap();
            let found = batch_routes::execute_search_json(&st.project, &body.query)?;
            respond_json(req, &serde_json::json!({ "ok": true, "search": found }))
        }
        (Method::Post, "/api/macro") => {
            let body: batch_routes::MacroRequest = serde_json::from_slice(&read_body(req)?)?;
            let mut st = state.lock().unwrap();
            let summary = batch_routes::apply_macro_script_to_project(&mut st.project, &body.script)?;
            respond_json(req, &serde_json::json!({ "ok": true, "macro": summary, "project": st.project }))
        }
        (Method::Post, "/api/gaps/close") => {
            let mut st = state.lock().unwrap();
            let closed = batch_routes::close_root_gaps_in_project(&mut st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "closed_duration": closed, "project": st.project }))
        }
        (Method::Get, "/api/chapters") => {
            let st = state.lock().unwrap();
            let data = session_routes::build_chapters_json(&st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "data": data }))
        }
        (Method::Get, "/api/delivery/ladder") => {
            let st = state.lock().unwrap();
            let data = session_routes::build_delivery_ladder_json(&st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "data": data }))
        }
        (Method::Get, "/api/otio/validate") => {
            let st = state.lock().unwrap();
            let data = session_routes::build_otio_validation_json(&st.project)?;
            respond_json(req, &serde_json::json!({ "ok": true, "data": data }))
        }
        (Method::Get, "/api/lens/profiles") => {
            respond_json(req, &serde_json::json!({ "ok": true, "data": audit_routes::build_lens_profiles_json() }))
        }
        (Method::Get, "/api/audio/cadence") => {
            let st = state.lock().unwrap();
            respond_json(req, &serde_json::json!({ "ok": true, "data": audit_routes::build_audio_cadence_json(&st.project)? }))
        }
        (Method::Get, "/api/audit/changelist") => {
            let st = state.lock().unwrap();
            respond_json(req, &serde_json::json!({ "ok": true, "data": audit_routes::build_self_changelist_json(&st.project)? }))
        }
        (Method::Get, "/api/palette/extract") => {
            let frame_idx = parse_query_u64(query, "frame").unwrap_or(0);
            let mut st = state.lock().unwrap();
            let proj = st.project.clone();
            let gpu_ptr = st.gpu.take();
            let res = session_routes::extract_frame_palette_json(
                &proj,
                frame_idx,
                gpu_ptr.as_ref(),
                &mut st.tile_cache,
            );
            st.gpu = gpu_ptr;
            respond_json(req, &serde_json::json!({ "ok": true, "palette": res? }))
        }
        (Method::Post, "/api/export") => {
            let body: ExportBody = serde_json::from_slice(&read_body(req)?)?;
            let mut st = state.lock().unwrap();
            let mut proj = st.project.clone();
            let seq_id = proj.root_sequence_id;
            let out_dir = PathBuf::from(body.out_dir.unwrap_or_else(|| "evidence/gui_export".into()));
            let export_req = ExportJobRequest {
                job_id: body.job_id.unwrap_or_else(|| "gui_export".into()),
                sequence_id: seq_id,
                preset: body.preset.unwrap_or(ExportPresetKind::WebPreview540p),
                out_dir,
                override_dimensions: Some(proj.root_sequence()?.dimensions),
                proxy_mode: body.proxy_mode.unwrap_or(false),
                chunk_size: 30,
                cancel_after_frames: body.cancel_after_frames,
                simulate_gpu_fault: false,
                simulated_free_disk_bytes: None,
                stream_to_disk_chunks: true,
            };
            let audio_src = st.audio_sources.clone();
            let gpu_ptr = st.gpu.take();
            let res = run_or_resume_video_export(&mut proj, &export_req, &audio_src, gpu_ptr.as_ref());
            st.gpu = gpu_ptr;
            let result = res?;
            respond_json(req, &serde_json::json!({ "ok": true, "result": result }))
        }
        (Method::Get, "/api/notices") => {
            let notices = fs::read_to_string("THIRD_PARTY_NOTICES.md")
                .unwrap_or_else(|_| "See THIRD_PARTY_NOTICES.md in release bundle.".into());
            respond_json(
                req,
                &serde_json::json!({
                    "ok": true,
                    "notices_markdown": notices,
                    "codec_status": probe_external_ffmpeg(),
                }),
            )
        }
        _ => serve_static(web_dist, path),
    }
}

fn serve_static(web_dist: &Path, req_path: &str) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let clean = req_path.trim_start_matches('/');
    let rel = if clean.is_empty() { "index.html" } else { clean };
    let candidate = web_dist.join(rel);
    let target = if candidate.exists() && candidate.is_file() {
        candidate
    } else {
        web_dist.join("index.html")
    };

    if target.exists() && target.is_file() {
        let bytes = fs::read(&target)?;
        let mime = match target.extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "application/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("svg") => "image/svg+xml",
            Some("json") => "application/json",
            _ => "application/octet-stream",
        };
        return Ok(Response::from_data(bytes)
            .with_header(Header::from_bytes(&b"Content-Type"[..], mime.as_bytes()).unwrap()));
    }

    let fallback_html = "<!doctype html><html><body><h1>Cutline Studio API Server</h1><p>Build web UI via <code>cd web && npm run build</code> to serve the studio shell.</p></body></html>";
    Ok(Response::from_data(fallback_html.as_bytes().to_vec())
        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap()))
}

fn read_body(req: &mut Request) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    std::io::Read::read_to_end(req.as_reader(), &mut buf)?;
    Ok(buf)
}

fn respond_json<T: Serialize>(_req: &mut Request, data: &T) -> Result<Response<std::io::Cursor<Vec<u8>>>> {
    let json = serde_json::to_vec(data)?;
    Ok(Response::from_data(json)
        .with_header(json_header())
        .with_header(cors_header()))
}

fn json_header() -> Header {
    Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()
}
fn cors_header() -> Header {
    Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap()
}
fn cors_methods_header() -> Header {
    Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"GET, POST, OPTIONS"[..]).unwrap()
}
fn cors_headers_header() -> Header {
    Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]).unwrap()
}

fn parse_query_u64(query: &str, key: &str) -> Option<u64> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            return v.parse::<u64>().ok();
        }
    }
    None
}

fn parse_query_bool(query: &str, key: &str) -> Option<bool> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            return match v {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_response_serializes() {
        let r = ApiResponse {
            ok: true,
            data: 42,
        };
        assert!(serde_json::to_string(&r).unwrap().contains("42"));
    }
}
