//! Deep cross-crate verification helpers covering printer lights, LUT inversion,
//! clarity/halation, grain/vignette, EXR f16, BWF timecode, XMEML/OTIO validation,
//! branching history DAG, and shot matching.

use cs_color::{
    apply_aces_gamut_compress, extract_dominant_palette, invert_cube_lut_3d, CubeLut,
    GamutCompressConfig, PrinterLights,
};
use cs_core::{AlphaMode, ColorSpace, Dimensions, Result, Timebase};
use cs_effects::{apply_film_light_leak, apply_turbulence_displacement, DisplacementParams, LightLeakParams};
use cs_jobs::{plan_delivery_ladder, ExportPresetKind};
use cs_media::{read_bwf_bext, write_bwf_pcm16, write_exr_half_rgba, inspect_exr_header, BwfBextMetadata, NclcColorAtom};
use cs_otio::{export_sequence_xmeml_v5, import_sequence_xmeml_v5, validate_otio_document};
use cs_photo::{
    apply_chromatic_defringe, apply_clarity_and_halation, apply_vignette_and_grain,
    match_shot_color_statistics, ClarityAndOrtonParams, DefringeParams, PhotoBuffer,
    VignetteGrainParams,
};
use cs_render::{
    compute_prefetch_schedule, overlay_highlight_zebras, overlay_safe_area_guides,
    overlay_timecode_hud, validate_color_wgsl_sources, validate_extended_wgsl_sources,
    validate_fx_wgsl_sources, OverlayGuideStyle, ZebraConfig,
};
use cs_timeline::{extract_sequence_chapters, reconform_sequence, Sequence};
use cs_undo::BranchingHistoryTree;

pub fn verify_extended_studio_engines(tmp_dir: &std::path::Path) -> Result<()> {
    assert_eq!(validate_extended_wgsl_sources(None)?.len(), 4);
    assert_eq!(validate_color_wgsl_sources(None)?.len(), 4);
    assert_eq!(validate_fx_wgsl_sources(None)?.len(), 3);

    // Printer lights, gamut compress, LUT inverse, palette
    let lit = PrinterLights { red_points: 4.0, green_points: 0.0, blue_points: -2.0, master_points: 0.0 }
        .apply_linear([0.2, 0.2, 0.2]);
    assert!(lit[0] > lit[2]);
    let comp = apply_aces_gamut_compress([-0.2, 0.1, 1.1], GamutCompressConfig::default());
    assert!(comp[0] >= -1e-4);
    let mut lut = CubeLut::identity_3d(9)?;
    for p in &mut lut.table {
        p[0] *= 0.85;
    }
    let _inv = invert_cube_lut_3d(&lut, 12)?;
    let _swatches = extract_dominant_palette(&[[0.9, 0.1, 0.1], [0.1, 0.8, 0.1]], 2, 10.0);

    // Photo & FX & Render HUD pipeline
    let mut buf = PhotoBuffer::new_filled(24, 24, [0.3, 0.35, 0.4, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
    buf.set_pixel(12, 12, [0.98, 0.98, 0.98, 1.0]);
    let clarity = apply_clarity_and_halation(&buf, ClarityAndOrtonParams::default());
    let defr = apply_chromatic_defringe(&clarity, DefringeParams::default());
    let vig = apply_vignette_and_grain(&defr, VignetteGrainParams::default());
    let matched = match_shot_color_statistics(&vig, &buf, 0.5);
    let leak = apply_film_light_leak(&matched, LightLeakParams::default());
    let mut disp = apply_turbulence_displacement(&leak, DisplacementParams::default());
    overlay_safe_area_guides(&mut disp, OverlayGuideStyle::default());
    overlay_highlight_zebras(&mut disp, ZebraConfig::default());
    overlay_timecode_hud(&mut disp, "01:00:00:00");
    let sched = compute_prefetch_schedule(10, 1, 4, 100, 4, 32);
    assert_eq!(sched.queued_frames, vec![11, 12, 13, 14]);

    // EXR, BWF bext, nclx colr atom
    let exr_p = tmp_dir.join("test.exr");
    write_exr_half_rgba(&exr_p, &disp)?;
    assert!(inspect_exr_header(&exr_p)?.magic_valid);
    let bwf_p = tmp_dir.join("test_bwf.wav");
    write_bwf_pcm16(
        &bwf_p,
        48_000,
        &[0, 50, -50, 0],
        &BwfBextMetadata {
            description: "Verification".into(),
            originator: "Cutline".into(),
            origination_date: "2026-12-29".into(),
            origination_time: "12:00:00".into(),
            time_reference_samples: 48_000,
            version: 1,
        },
    )?;
    assert!(read_bwf_bext(&bwf_p)?.is_some());
    let colr = NclcColorAtom::from_color_space(ColorSpace::Rec709).to_colr_box();
    assert_eq!(NclcColorAtom::parse_colr_box(&colr)?.primaries, 1);

    // XMEML v5 + OTIO validator + chapters + reconform + branching DAG + ladder
    let seq = Sequence::new("Audit", Timebase::Fps24, Dimensions::HD_1080P)?;
    let xml = export_sequence_xmeml_v5(&seq)?;
    let seq_back = import_sequence_xmeml_v5(&xml)?;
    let _chs = extract_sequence_chapters(&seq_back)?;
    let mut target_seq = seq.clone();
    let _rec = reconform_sequence(&seq, &mut target_seq)?;
    let proj = cs_timeline::Project::new("DeepAudit", seq)?;
    let mut tree = BranchingHistoryTree::new(proj.clone());
    let b1 = tree.commit_state("Branch", proj.clone());
    assert_eq!(tree.switch_head(b1)?.name, "DeepAudit");
    let ladder = plan_delivery_ladder(&proj, &[ExportPresetKind::WebPreview540p])?;
    assert_eq!(ladder.rungs.len(), 1);
    let otio_v = validate_otio_document(&serde_json::json!({
        "OTIO_SCHEMA": "Timeline.1",
        "tracks": { "OTIO_SCHEMA": "Stack.1", "children": [] }
    }));
    assert!(otio_v.valid);
    Ok(())
}
