//! OpenColorIO `config.ocio` YAML-subset parser and exporter.

use crate::ocio::OcioConfig;
use cs_core::{ColorSpace, CutlineError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcioDocument {
    pub profile_version: u32,
    pub description: String,
    pub roles: BTreeMap<String, String>,
    pub displays: BTreeMap<String, Vec<String>>,
    pub colorspaces: Vec<String>,
}

pub fn export_ocio_yaml(cfg: &OcioConfig) -> String {
    format!(
        "ocio_profile_version: {}\n\
         description: Cutline Studio managed OCIO config\n\
         roles:\n\
           color_picking: {}\n\
           compositing_log: ACEScct\n\
           default: {}\n\
           scene_linear: {}\n\
         displays:\n\
           {}:\n\
             - !<View> {{name: {}, colorspace: {}}}\n\
             - !<View> {{name: Export, colorspace: {}}}\n\
         colorspaces:\n\
           - !<ColorSpace>\n\
             name: {}\n\
           - !<ColorSpace>\n\
             name: {}\n\
           - !<ColorSpace>\n\
             name: {}\n",
        cfg.config_version,
        ColorSpace::Srgb.ocio_name(),
        ColorSpace::Srgb.ocio_name(),
        cfg.working_space.ocio_name(),
        cfg.default_view.display_space.ocio_name(),
        cfg.default_view.name,
        cfg.default_view.display_space.ocio_name(),
        cfg.export_space.ocio_name(),
        cfg.working_space.ocio_name(),
        cfg.default_view.display_space.ocio_name(),
        cfg.export_space.ocio_name(),
    )
}

pub fn parse_ocio_yaml(text: &str) -> Result<OcioDocument> {
    let mut profile_version = 0u32;
    let mut description = String::new();
    let mut roles = BTreeMap::new();
    let mut displays: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut colorspaces = Vec::new();
    let mut section = "";
    let mut cur_display: Option<String> = None;

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("");
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("ocio_profile_version:") {
            profile_version = rest.trim().parse().map_err(|_| CutlineError::ColorError {
                reason: "invalid ocio_profile_version".into(),
            })?;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("description:") {
            description = rest.trim().to_string();
            continue;
        }
        match trimmed {
            "roles:" => {
                section = "roles";
                continue;
            }
            "displays:" => {
                section = "displays";
                continue;
            }
            "colorspaces:" => {
                section = "colorspaces";
                continue;
            }
            _ => {}
        }

        match section {
            "roles" => {
                if let Some((k, v)) = trimmed.split_once(':') {
                    roles.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
            "displays" => {
                if !trimmed.starts_with('-') && trimmed.ends_with(':') {
                    let name = trimmed.trim_end_matches(':').to_string();
                    displays.entry(name.clone()).or_default();
                    cur_display = Some(name);
                } else if trimmed.starts_with('-') {
                    if let Some(ref d) = cur_display {
                        displays.entry(d.clone()).or_default().push(trimmed.to_string());
                    }
                }
            }
            "colorspaces" => {
                if let Some(rest) = trimmed.strip_prefix("name:") {
                    colorspaces.push(rest.trim().to_string());
                }
            }
            _ => {}
        }
    }

    if profile_version == 0 {
        return Err(CutlineError::ColorError {
            reason: "missing ocio_profile_version in OCIO config".into(),
        });
    }

    Ok(OcioDocument {
        profile_version,
        description,
        roles,
        displays,
        colorspaces,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocio_yaml_export_and_parse() {
        let cfg = OcioConfig::default();
        let yaml = export_ocio_yaml(&cfg);
        let doc = parse_ocio_yaml(&yaml).unwrap();
        assert_eq!(doc.profile_version, 2);
        assert!(doc.roles.contains_key("scene_linear"));
        assert!(!doc.colorspaces.is_empty());
    }
}
