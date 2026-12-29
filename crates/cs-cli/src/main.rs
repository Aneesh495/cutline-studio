//! Cutline Studio CLI entrypoint (`cutline`).

mod bench_cmd;
mod collect_cmd;
mod extra_cmds;
mod inspect_cmd;

use clap::{Parser, Subcommand};
use cs_core::Result;
use cs_jobs::{run_or_resume_video_export, ExportJobRequest, ExportPresetKind};
use cs_media::{decode_wav, probe_external_ffmpeg};
use cs_otio::{export_sequence_to_otio, import_otio_to_project};
use cs_server::serve_studio;
use cs_undo::{load_project, save_project_atomic};
use cs_verify::{
    bootstrap_demo_project, run_acceptance_campaign, run_demo_workflow, run_negative_controls,
    verify_bundle,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "cutline", version, about = "Cutline Studio non-destructive photo and video editing suite")]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate rights-cleared synthetic media, proxies, and editable demo project
    Bootstrap {
        #[arg(long, default_value = "data/demo-project")]
        out_dir: PathBuf,
    },
    /// Run seeded end-to-end demo workflow with portfolio demonstration
    Demo {
        #[arg(long, default_value = "first-demo")]
        run_id: String,
        #[arg(long, default_value = "evidence/first-demo")]
        out_dir: PathBuf,
    },
    /// Run full G01-G06 acceptance campaign (including 10-minute mixed video)
    Acceptance {
        #[arg(long, default_value = "evidence/acceptance")]
        out_dir: PathBuf,
        #[arg(long, default_value = "local-dev")]
        source_revision: String,
    },
    /// Independently verify an acceptance or demo evidence bundle
    Verify {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Run semantic negative controls against a verified acceptance bundle
    NegControls {
        #[arg(long)]
        bundle: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Start Cutline Studio HTTP + Web UI server
    Serve {
        #[arg(long, default_value = "data/demo-project/project.cutline.json")]
        project: PathBuf,
        #[arg(long, default_value = "web/dist")]
        web_dir: PathBuf,
        #[arg(long, default_value_t = 8788)]
        port: u16,
    },
    /// Alias for `serve`
    Gui {
        #[arg(long, default_value = "data/demo-project/project.cutline.json")]
        project: PathBuf,
        #[arg(long, default_value = "web/dist")]
        web_dir: PathBuf,
        #[arg(long, default_value_t = 8788)]
        port: u16,
    },
    /// Export a Cutline project sequence to MP4 + WAV
    Export {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "export")]
        job_id: String,
        #[arg(long)]
        proxy: bool,
        #[arg(long)]
        cancel_after: Option<u64>,
    },
    /// Export a sequence to OpenTimelineIO (.otio) JSON
    OtioExport {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Import an OpenTimelineIO (.otio) JSON into a Cutline project
    OtioImport {
        #[arg(long)]
        otio: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Display codec backend status and third-party notices
    Notices,
    /// Check GPU compute adapter, codec health, and runtime capabilities
    Doctor,
    /// Export sequence to CMX 3600 EDL
    EdlExport {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export sequence to FCPXML v1.10
    FcpxmlExport {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Probe an MP4 container for atoms, timescale, and VFR jitter
    Probe {
        #[arg(long)]
        media: PathBuf,
    },
    /// Benchmark GPU/CPU compositor throughput, LUT evaluation, and bloom shaders
    Benchmark {
        #[arg(long, default_value = "data/demo-project/project.cutline.json")]
        project: PathBuf,
        #[arg(long, default_value_t = 30)]
        frames: u32,
    },
    /// Collect and package online project media assets into a portable studio bundle
    Collect {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Migrate an older Cutline project JSON schema forward and validate invariants
    Migrate {
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Inspect media digests, BWF timecode tags, and EXR headers across a project
    InspectAssets {
        #[arg(long)]
        project: PathBuf,
    },
    /// Export timestamped sequence chapters cleanly for streaming platforms
    Chapters {
        #[arg(long)]
        project: PathBuf,
    },
    /// Audit export staging directory for interrupted resumable checkpoints
    AuditStaging {
        #[arg(long)]
        staging_dir: PathBuf,
    },
    /// Stage verified release evidence bundle and checks for a tagged release
    Release {
        #[arg(long)]
        tag: String,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "HEAD")]
        source_revision: String,
    },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("cutline error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Bootstrap { out_dir } => {
            let (_proj, ws, _audio) = bootstrap_demo_project(&out_dir)?;
            println!(
                "Bootstrapped editable Cutline Studio demo project at {}",
                ws.project_path.display()
            );
        }
        Commands::Demo { run_id, out_dir } => {
            let rep = run_demo_workflow(&out_dir, &run_id)?;
            println!(
                "Demo '{}' completed: all_gates_passed={}, portfolio_demo_passed={}",
                run_id, rep.all_gates_passed, rep.portfolio_demo_passed
            );
            if !rep.all_gates_passed {
                std::process::exit(2);
            }
        }
        Commands::Acceptance {
            out_dir,
            source_revision,
        } => {
            let rep = run_acceptance_campaign(&out_dir, &source_revision)?;
            println!(
                "Acceptance completed: all_gates_passed={}, portfolio_demo_passed={}",
                rep.all_gates_passed, rep.portfolio_demo_passed
            );
            if !rep.all_gates_passed {
                std::process::exit(2);
            }
        }
        Commands::Verify { bundle, out } => {
            let rep = verify_bundle(&bundle)?;
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out, serde_json::to_vec_pretty(&rep)?)?;
            println!(
                "Verify '{}': verified={}, checks={}, failures={}",
                bundle.display(),
                rep.verified,
                rep.checks.len(),
                rep.failures.len()
            );
            if !rep.verified {
                for f in &rep.failures {
                    eprintln!("  FAIL: {f}");
                }
                std::process::exit(3);
            }
        }
        Commands::NegControls { bundle, out } => {
            let rep = run_negative_controls(&bundle)?;
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out, serde_json::to_vec_pretty(&rep)?)?;
            println!(
                "Negative controls: all_controls_rejected={} ({}/{})",
                rep.all_controls_rejected,
                rep.cases.iter().filter(|c| c.verifier_rejected).count(),
                rep.cases.len()
            );
            if !rep.all_controls_rejected {
                std::process::exit(4);
            }
        }
        Commands::Serve {
            project,
            web_dir,
            port,
        }
        | Commands::Gui {
            project,
            web_dir,
            port,
        } => {
            if !project.exists() {
                let parent = project.parent().unwrap_or_else(|| Path::new("data/demo-project"));
                let _ = bootstrap_demo_project(parent)?;
            }
            serve_studio(&project, &web_dir, port)?;
        }
        Commands::Export {
            project,
            out_dir,
            job_id,
            proxy,
            cancel_after,
        } => {
            let mut proj = load_project(&project)?;
            let mut audio_map = HashMap::new();
            for (id, m) in &proj.media {
                if m.has_audio && Path::new(&m.master_path).exists() {
                    if let Ok(buf) = decode_wav(Path::new(&m.master_path)) {
                        audio_map.insert(*id, buf);
                    }
                }
            }
            let req = ExportJobRequest {
                job_id,
                sequence_id: proj.root_sequence_id,
                preset: ExportPresetKind::WebPreview540p,
                out_dir,
                override_dimensions: Some(proj.root_sequence()?.dimensions),
                proxy_mode: proxy,
                chunk_size: 30,
                cancel_after_frames: cancel_after,
                simulate_gpu_fault: false,
                simulated_free_disk_bytes: None,
                stream_to_disk_chunks: true,
            };
            let res = run_or_resume_video_export(&mut proj, &req, &audio_map, None)?;
            println!(
                "Exported MP4={} (sha256={}) WAV={} (sha256={})",
                res.video_path.display(),
                res.video_sha256,
                res.audio_path.display(),
                res.audio_sha256
            );
        }
        Commands::OtioExport { project, out } => {
            let proj = load_project(&project)?;
            let (doc, rep) = export_sequence_to_otio(&proj, proj.root_sequence()?)?;
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&out, serde_json::to_vec_pretty(&doc)?)?;
            println!(
                "Exported OTIO '{}' ({} clips, {} unsupported effect notes)",
                out.display(),
                rep.exported_clips,
                rep.unsupported_effects.len()
            );
        }
        Commands::OtioImport { otio, out } => {
            let doc: serde_json::Value = serde_json::from_slice(&fs::read(&otio)?)?;
            let (proj, rep) = import_otio_to_project(&doc)?;
            save_project_atomic(&proj, &out)?;
            println!(
                "Imported OTIO '{}' -> '{}' ({} clips)",
                otio.display(),
                out.display(),
                rep.exported_clips
            );
        }
        Commands::Notices => {
            let status = probe_external_ffmpeg();
            println!("Codec Backend Status: {}", serde_json::to_string_pretty(&status)?);
            if Path::new("THIRD_PARTY_NOTICES.md").exists() {
                println!("\n{}", fs::read_to_string("THIRD_PARTY_NOTICES.md")?);
            }
        }
        Commands::Doctor => extra_cmds::run_doctor()?,
        Commands::EdlExport { project, out } => extra_cmds::run_edl_export(&project, &out)?,
        Commands::FcpxmlExport { project, out } => extra_cmds::run_fcpxml_export(&project, &out)?,
        Commands::Probe { media } => extra_cmds::run_probe_media(&media)?,
        Commands::Benchmark { project, frames } => bench_cmd::run_benchmark(&project, frames)?,
        Commands::Collect { project, out_dir } => collect_cmd::run_collect_bundle(&project, &out_dir)?,
        Commands::Migrate { project, out } => collect_cmd::run_migrate_project(&project, &out)?,
        Commands::InspectAssets { project } => inspect_cmd::run_inspect_assets(&project)?,
        Commands::Chapters { project } => inspect_cmd::run_chapters_export(&project)?,
        Commands::AuditStaging { staging_dir } => inspect_cmd::run_audit_staging(&staging_dir)?,
        Commands::Release {
            tag,
            out_dir,
            source_revision,
        } => {
            let ev_dir = out_dir.join("evidence");
            let acc = run_acceptance_campaign(&ev_dir, &source_revision)?;
            let ver = verify_bundle(&ev_dir)?;
            let neg = run_negative_controls(&ev_dir)?;
            fs::write(
                ev_dir.join("verification_report.json"),
                serde_json::to_vec_pretty(&ver)?,
            )?;
            fs::write(
                ev_dir.join("negative_controls.json"),
                serde_json::to_vec_pretty(&neg)?,
            )?;

            let rel_md = format!(
                "# Cutline Studio Release Evidence ({tag})\n\n\
                 - Source Revision: `{source_revision}`\n\
                 - All Gates Passed: `{}`\n\
                 - Verifier Passed: `{}`\n\
                 - Negative Controls Rejected: `{}` ({}/{})\n",
                acc.all_gates_passed,
                ver.verified,
                neg.all_controls_rejected,
                neg.cases.iter().filter(|c| c.verifier_rejected).count(),
                neg.cases.len()
            );
            fs::write(out_dir.join("RELEASE_EVIDENCE.md"), rel_md)?;

            if !acc.all_gates_passed || !ver.verified || !neg.all_controls_rejected {
                std::process::exit(5);
            }
            println!("Release evidence staged at {}", out_dir.display());
        }
    }
    Ok(())
}
