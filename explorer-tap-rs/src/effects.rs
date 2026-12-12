//! Rust equivalents of the upstream GaussianBlur/Flood/Composite effect graph.
use std::sync::Mutex;
use windows::{
    core::{implement, Error, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR},
    Foundation::{IPropertyValue, PropertyValue},
    Graphics::Effects::{
        IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
    },
    Win32::System::WinRT::Graphics::Direct2D::{
        IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
        GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
    },
    UI::Composition::{CompositionEffectBrush, CompositionEffectSourceParameter, Compositor},
};

#[derive(Clone, Copy)]
enum Kind {
    Gaussian,
    Flood,
    Composite,
}
impl Kind {
    fn id(self) -> GUID {
        GUID::from_u128(match self {
            Self::Gaussian => 0x1feb6d69_2fe6_4ac9_8c58_1d7f93e7a6a5,
            Self::Flood => 0x61c23c20_ae69_4d8e_94cf_50078df638f2,
            Self::Composite => 0x48fc9f51_f6ac_48f1_8b58_3b28ac46f76d,
        })
    }
    fn property(self, name: &str) -> Option<u32> {
        match (self, name) {
            (Self::Gaussian, "BlurAmount") | (Self::Flood, "Color") | (Self::Composite, "Mode") => {
                Some(0)
            }
            (Self::Gaussian, "Optimization") => Some(1),
            (Self::Gaussian, "BorderMode") => Some(2),
            _ => None,
        }
    }
}
fn bounds() -> Error {
    Error::from_hresult(HRESULT(0x8000000bu32 as i32))
}
fn invalid() -> Error {
    Error::from_hresult(HRESULT(0x80070057u32 as i32))
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    name: Mutex<HSTRING>,
    kind: Kind,
    properties: Vec<IPropertyValue>,
    sources: Vec<IGraphicsEffectSource>,
}
impl IGraphicsEffectSource_Impl for Effect_Impl {}
impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.lock().map_err(|_| invalid())?.clone())
    }
    fn SetName(&self, value: &HSTRING) -> Result<()> {
        *self.name.lock().map_err(|_| invalid())? = value.clone();
        Ok(())
    }
}
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.kind.id())
    }
    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        if name.is_null() || index.is_null() || mapping.is_null() {
            return Err(invalid());
        }
        unsafe {
            let property = self.kind.property(&name.to_string()?).ok_or_else(invalid)?;
            *index = property;
            *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        }
        Ok(())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.properties.len() as u32)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        self.properties
            .get(index as usize)
            .cloned()
            .ok_or_else(bounds)
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(index as usize).cloned().ok_or_else(bounds)
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}
fn effect(
    kind: Kind,
    properties: Vec<IPropertyValue>,
    sources: Vec<IGraphicsEffectSource>,
) -> IGraphicsEffect {
    Effect {
        name: Mutex::new(HSTRING::new()),
        kind,
        properties,
        sources,
    }
    .into()
}
pub(crate) fn blur_brush(
    compositor: &Compositor,
    amount: f32,
    tint: [f32; 4],
) -> Result<CompositionEffectBrush> {
    if !amount.is_finite() || !(0.0..=250.0).contains(&amount) {
        return Err(invalid());
    }
    let backdrop = CompositionEffectSourceParameter::Create(&HSTRING::from("backdrop"))?;
    let gaussian = effect(
        Kind::Gaussian,
        vec![
            PropertyValue::CreateSingle(amount)?.cast()?,
            PropertyValue::CreateUInt32(1)?.cast()?, // BALANCED
            PropertyValue::CreateUInt32(0)?.cast()?, // SOFT
        ],
        vec![backdrop.cast()?],
    );
    let flood = effect(
        Kind::Flood,
        vec![PropertyValue::CreateSingleArray(&tint)?.cast()?],
        vec![],
    );
    let composite = effect(
        Kind::Composite,
        vec![PropertyValue::CreateUInt32(0)?.cast()?],
        vec![gaussian.cast()?, flood.cast()?],
    ); // SOURCE_OVER
    let brush = compositor.CreateEffectFactory(&composite)?.CreateBrush()?;
    brush.SetSourceParameter(
        &HSTRING::from("backdrop"),
        &compositor.CreateBackdropBrush()?,
    )?;
    Ok(brush)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effect_property_indices_match_direct2d() {
        assert_eq!(Kind::Gaussian.property("BlurAmount"), Some(0));
        assert_eq!(Kind::Gaussian.property("Optimization"), Some(1));
        assert_eq!(Kind::Gaussian.property("BorderMode"), Some(2));
        assert_eq!(Kind::Flood.property("Color"), Some(0));
        assert_eq!(Kind::Composite.property("Mode"), Some(0));
        assert_eq!(Kind::Flood.property("BlurAmount"), None);
    }
}
