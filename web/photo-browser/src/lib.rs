//! Browser boundary for the original non-destructive native photo pipeline.
use cs_core::{AlphaMode, ColorSpace};
use cs_photo::{apply_photo_stack, builtin_photo_presets, LocalAdjustment, LocalMaskShape,
    PhotoBuffer, PhotoEditStack};
use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Debug, Serialize, Deserialize)]
struct Controls {
    preset: i32, exposure: f32, contrast: f32, saturation: f32,
    temperature: f32, highlights: f32, shadows: f32, mask: bool,
    center_x: f32, center_y: f32, local_exposure: f32,
}
impl Controls {
    fn stack(&self) -> Result<PhotoEditStack, String> {
        let valid = |x: f32, min: f32, max: f32| x.is_finite() && x >= min && x <= max;
        if !valid(self.exposure,-3.,3.) || !valid(self.contrast,-0.9,1.5) ||
           !valid(self.saturation,0.,2.) || !valid(self.temperature,2000.,12000.) ||
           !valid(self.highlights,-1.,1.) || !valid(self.shadows,-1.,1.) ||
           !valid(self.center_x,0.,1.) || !valid(self.center_y,0.,1.) ||
           !valid(self.local_exposure,-2.,2.) { return Err("Adjustment outside supported range".into()); }
        let mut stack = if self.preset == -1 { PhotoEditStack::default() } else {
            let index = usize::try_from(self.preset).map_err(|_|"Unknown preset")?;
            builtin_photo_presets().get(index).ok_or("Unknown preset")?.stack.clone()
        };
        stack.exposure_ev=self.exposure; stack.contrast=self.contrast;
        stack.temperature_kelvin=self.temperature;stack.saturation=self.saturation;
        stack.highlights=self.highlights;stack.shadows=self.shadows;
        if self.mask {stack.local_adjustments.push(LocalAdjustment{
            id:"browser-spot".into(),enabled:true,mask:LocalMaskShape::Radial{
                center_x:self.center_x,center_y:self.center_y,radius_x:0.22,radius_y:0.30,
                feather:0.7,invert:false},exposure_ev:self.local_exposure,
                saturation:0.,temperature_shift:0.,clarity:0.
        });}
        Ok(stack)
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn controls(preset:i32) -> Result<String,String> {
    let s=if preset == -1 {PhotoEditStack::default()} else {
        builtin_photo_presets().get(usize::try_from(preset).map_err(|_|"Unknown preset")?)
            .ok_or("Unknown preset")?.stack.clone()
    };
    serde_json::to_string(&Controls {preset,exposure:s.exposure_ev,contrast:s.contrast,
        saturation:s.saturation,temperature:s.temperature_kelvin,highlights:s.highlights,
        shadows:s.shadows,mask:false,center_x:0.5,center_y:0.5,local_exposure:0.8})
        .map_err(|e|e.to_string())
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn presets() -> String {
    serde_json::to_string(&builtin_photo_presets().iter().map(|p|
      serde_json::json!({"name":p.name,"description":p.description})).collect::<Vec<_>>()).unwrap()
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn grade_rgba(width:u32,height:u32,rgba:&[u8],settings:&str) -> Result<Vec<u8>,String> {
    if width==0 || height==0 || width>768 || height>768 ||
        rgba.len()!=(width as usize)*(height as usize)*4 || settings.len()>2048 {
        return Err("Image or settings exceed browser workbench limits".into());
    }
    let c:Controls=serde_json::from_str(settings).map_err(|e|e.to_string())?;
    let src=PhotoBuffer::from_rgba8(width,height,rgba,ColorSpace::Srgb,AlphaMode::Straight)
        .map_err(|e|e.to_string())?;
    let out=apply_photo_stack(&src,&c.stack()?,true).map_err(|e|e.to_string())?;
    if out.width!=width || out.height!=height {return Err("Unexpected output dimensions".into());}
    Ok(out.to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byte_exact_native_parity_and_bounds() {
        let source=[35,120,180,200, 70,40,20,90, 120,60,150,255, 1,240,30,0];
        let json=controls(2).unwrap();
        let c:Controls=serde_json::from_str(&json).unwrap();
        let buf=PhotoBuffer::from_rgba8(2,2,&source,ColorSpace::Srgb,AlphaMode::Straight).unwrap();
        let expected=apply_photo_stack(&buf,&c.stack().unwrap(),true).unwrap().to_rgba8();
        let actual=grade_rgba(2,2,&source,&json).unwrap();
        assert_eq!(expected,actual);
        assert_eq!(actual.iter().skip(3).step_by(4).copied().collect::<Vec<_>>(),vec![200,90,255,0]);
        assert_ne!(actual,grade_rgba(2,2,&source,&controls(-1).unwrap()).unwrap());
        assert!(grade_rgba(769,2,&source,&json).is_err());
        assert!(grade_rgba(2,2,&source,&json.replace("7400.0","0.0")).is_err());
    }
}
