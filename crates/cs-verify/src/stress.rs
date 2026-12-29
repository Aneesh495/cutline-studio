//! Cross-crate integration verification covering Bayer demosaic, bilateral denoise,
//! lens distortion, optical flow, transitions, Y4M stream, EDL/FCPXML conform, and batch export.

#[cfg(test)]
mod tests {
    use cs_color::{linear_to_log, log_to_linear, AscCdl, CameraLogProfile, ThreeWayWheels};
    use cs_core::{AlphaMode, ColorSpace, Dimensions, Rational64, Timebase};
    use cs_jobs::{run_batch_export, ExportPresetKind};
    use cs_media::{read_y4m_stream, write_y4m_stream};
    use cs_otio::{export_sequence_fcpxml, import_fcpxml_sequence};
    use cs_photo::{
        apply_bilateral_denoise, apply_clahe_luma, apply_lens_correction, demosaic_bayer_malvar,
        guided_refine_mask, merge_exposure_brackets, BayerPattern, DenoiseParams,
        LensCorrectionParams, PhotoBuffer, RawSensorFrame,
    };
    use cs_render::{
        apply_compressor, evaluate_transition_frame, export_render_plan_dot,
        interpolate_frame_optical_flow, measure_bs1770_lufs, validate_wgsl_sources, BiquadFilter,
    };
    use cs_timeline::{export_cmx3600_edl, parse_cmx3600_edl, TransitionKind};
    use cs_undo::diff_projects;
    use std::collections::HashMap;
    use std::fs;

    #[test]
    fn full_cross_crate_subsystem_verification() {
        assert!(validate_wgsl_sources());

        // 1. Camera log + CDL + 3-way wheels
        let lin = 0.18f32;
        let log_v = linear_to_log(lin, CameraLogProfile::SonySLog3);
        assert!((log_to_linear(log_v, CameraLogProfile::SonySLog3) - lin).abs() < 1e-3);
        let cdl = AscCdl::default();
        let wheels = ThreeWayWheels::default();
        assert_eq!(wheels.apply(cdl.apply([0.5, 0.5, 0.5])), [0.5, 0.5, 0.5]);

        // 2. Bayer demosaic -> denoise -> lens -> CLAHE -> guided mask -> HDR merge
        let spec = RawSensorFrame {
            width: 16,
            height: 16,
            pattern: BayerPattern::Rggb,
            black_level: 0.0,
            white_level: 1.0,
            wb_gains: [1.0, 1.0, 1.0],
        };
        let raw = vec![0.5f32; 16 * 16];
        let dem = demosaic_bayer_malvar(spec, &raw).unwrap();
        let den = apply_bilateral_denoise(&dem, DenoiseParams::default());
        let len = apply_lens_correction(&den, LensCorrectionParams::default());
        let clahe = apply_clahe_luma(&len, 2, 2.0, 0.5);
        let mask = guided_refine_mask(&clahe, &vec![0.5f32; 256], 1, 0.01);
        assert_eq!(mask.len(), 256);
        let merged = merge_exposure_brackets(&[dem, clahe]).unwrap();
        assert_eq!(merged.width, 16);

        // 3. Transitions + Optical Flow + Audio DSP
        let mut f2 = merged.clone();
        f2.set_pixel(0, 0, [0.9, 0.1, 0.1, 1.0]);
        let tr = evaluate_transition_frame(&merged, &f2, TransitionKind::WipeLeftToRight, 0.5).unwrap();
        let flow = interpolate_frame_optical_flow(&merged, &f2, 0.5, 4).unwrap();
        assert_eq!(tr.width, flow.width);

        let mut audio = vec![0.5f32; 4800];
        let mut eq = BiquadFilter::peaking_eq(48_000.0, 1000.0, 1.0, 3.0);
        for s in &mut audio {
            *s = eq.process_sample(*s as f64) as f32;
        }
        apply_compressor(&mut audio, 48_000.0, -12.0, 4.0, 5.0, 50.0, 1.0);
        assert!(measure_bs1770_lufs(&audio, 1, 48_000.0) < 0.0);

        // 4. Y4M lossless stream roundtrip + EDL + FCPXML + Diff + Batch Export
        let dir = std::env::temp_dir().join(format!("cutline_stress_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let y4m_path = dir.join("stream.y4m");
        write_y4m_stream(&[merged.clone()], &y4m_path, Rational64::from_int(24)).unwrap();
        let y4m_back = read_y4m_stream(&y4m_path, ColorSpace::Srgb).unwrap();
        assert_eq!(y4m_back.len(), 1);

        let (mut proj, _ws, audio_map) = crate::bootstrap_demo_project(&dir.join("proj")).unwrap();
        let edl = export_cmx3600_edl(proj.root_sequence().unwrap()).unwrap();
        let (_edl_seq, _evs) = parse_cmx3600_edl(&edl, Timebase::Fps29_97 { drop_frame: true }).unwrap();
        let fcpxml = export_sequence_fcpxml(&proj, proj.root_sequence().unwrap()).unwrap();
        let fcp_seq = import_fcpxml_sequence(&fcpxml).unwrap();
        assert!(!fcp_seq.tracks[0].clips.is_empty());

        let plan = cs_render::build_frame_render_plan(&proj, proj.root_sequence_id, 0, ColorSpace::Srgb).unwrap();
        assert!(export_render_plan_dot(&plan).contains("digraph RenderPlan"));

        let diff = diff_projects(&proj, &proj);
        assert!(diff.is_empty());

        let batch = run_batch_export(
            &mut proj,
            &[ExportPresetKind::WebPreview540p],
            &dir.join("batch"),
            &audio_map,
            None,
        )
        .unwrap();
        assert!(batch.all_qc_passed);

        let _ = PhotoBuffer::new(4, 4, ColorSpace::Srgb, AlphaMode::Opaque).unwrap();
        let _ = Dimensions::HD_1080P;
        let _ = HashMap::<String, String>::new();

        // 5. Newly added color, effects, photo, scope, matte, queue, and batch server checks
        let test_buf = PhotoBuffer::new_filled(32, 32, [0.4, 0.5, 0.6, 1.0], ColorSpace::Srgb, AlphaMode::Straight);
        let _presets = cs_photo::builtin_photo_presets();
        let _upright = cs_photo::estimate_auto_upright(&test_buf);
        let _eq = cs_photo::apply_zone_tone_equalizer(&test_buf, &cs_photo::ZoneToneEqualizer::default());
        let crt = cs_effects::apply_glitch_crt(&test_buf, cs_effects::GlitchCrtParams::default());
        let _bloom = cs_effects::apply_optical_bloom(&crt, cs_effects::BloomParams::default());
        let _kaleid = cs_effects::apply_kaleidoscope_mirror(&crt, cs_effects::KaleidoscopeParams::default());
        let _parade = cs_render::render_rgb_parade_image(&test_buf, cs_render::ScopeRenderConfig::default());
        let _matte = cs_render::refine_alpha_matte(&test_buf, cs_render::MatteRefineParams::default());
        let spans = cs_timeline::flatten_root_sequence(&proj).unwrap();
        assert!(!spans.is_empty());

        crate::audit_deep::verify_extended_studio_engines(&dir).unwrap();

        let _ = fs::remove_dir_all(&dir);
    }
}
