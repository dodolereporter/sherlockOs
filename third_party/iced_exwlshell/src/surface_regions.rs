use std::any::Any;

use exwlshellev::{InputRectangle, RegionAction, blur::BlurRegion};
use iced_core::{
    Rectangle,
    widget::{Id, Operation},
};

use crate::error::RegionActionCastError;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlurRegions(pub Vec<BlurRegion>);

/// The opacity of the blur a glass of the surface declares with its `BlurRegions`, from 0 to
/// 1: the glass fades (SherlockOS patch, `SHERLOCKOS.md`). A glass that declares none is whole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurOpacity(pub f32);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputRegionActions(pub Vec<RegionAction>);

#[derive(Default)]
pub(crate) struct SurfaceRegionsCollector {
    pub(crate) blur: Vec<BlurRegion>,
    pub(crate) input: Vec<RegionAction>,
    /// The opacities declared, laid over one another.
    opacity: Option<f32>,
}

impl SurfaceRegionsCollector {
    /// The opacity of the blur behind the surface: those of its glasses laid over one another,
    /// as two translucent layers are; whole when none was declared.
    pub(crate) fn opacity(&self) -> f32 {
        self.opacity.unwrap_or(1.0)
    }

    /// Whether a glass declared an opacity, with a blur region or without one yet.
    pub(crate) fn has_opacity(&self) -> bool {
        self.opacity.is_some()
    }
}

pub trait IntoRegionAction {
    fn to_add(self) -> Result<RegionAction, RegionActionCastError>;
    fn to_subtract(self) -> Result<RegionAction, RegionActionCastError>;
}

impl IntoRegionAction for Rectangle {
    fn to_add(self) -> Result<RegionAction, RegionActionCastError> {
        if self.width < 0. {
            return Err(RegionActionCastError::IllegelWidth);
        }
        if self.height < 0. {
            return Err(RegionActionCastError::IllegelHeight);
        }
        Ok(RegionAction::Add(InputRectangle {
            x: self.x as _,
            y: self.y as _,
            width: self.width.ceil() as _,
            height: self.height.ceil() as _,
        }))
    }
    fn to_subtract(self) -> Result<RegionAction, RegionActionCastError> {
        if self.width < 0. {
            return Err(RegionActionCastError::IllegelWidth);
        }
        if self.height < 0. {
            return Err(RegionActionCastError::IllegelHeight);
        }
        Ok(RegionAction::Subtract(InputRectangle {
            x: self.x as _,
            y: self.y as _,
            width: self.width.ceil() as _,
            height: self.height.ceil() as _,
        }))
    }
}

impl Operation for SurfaceRegionsCollector {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if let Some(BlurRegions(regions)) = state.downcast_ref::<BlurRegions>() {
            self.blur.extend_from_slice(regions);
        }
        if let Some(BlurOpacity(opacity)) = state.downcast_ref::<BlurOpacity>() {
            let opacity = opacity.clamp(0.0, 1.0);
            let under = self.opacity.unwrap_or(0.0);
            self.opacity = Some(1.0 - (1.0 - under) * (1.0 - opacity));
        }
        if let Some(InputRegionActions(actions)) = state.downcast_ref::<InputRegionActions>() {
            self.input.extend(actions);
        }
    }
}

/// Where the opacity of the blur behind each surface goes, at each redraw, before its commit.
static BLUR_OPACITY_SINK: std::sync::OnceLock<BlurOpacitySink> = std::sync::OnceLock::new();

/// Receives the surface and the opacity of the blur behind it, at each redraw of a surface with
/// glass, before the commit of that frame.
pub type BlurOpacitySink = fn(&wayland_client::protocol::wl_surface::WlSurface, f32);

pub(crate) fn set_blur_opacity_sink(sink: BlurOpacitySink) {
    let _ = BLUR_OPACITY_SINK.set(sink);
}

pub(crate) fn blur_opacity_sink() -> Option<BlurOpacitySink> {
    BLUR_OPACITY_SINK.get().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacities_lay_over_one_another() {
        let mut collector = SurfaceRegionsCollector::default();
        assert_eq!(collector.opacity(), 1.0);
        let bounds = Rectangle::default();
        collector.custom(None, bounds, &mut BlurOpacity(0.5));
        assert_eq!(collector.opacity(), 0.5);
        collector.custom(None, bounds, &mut BlurOpacity(0.5));
        assert_eq!(collector.opacity(), 0.75);
    }
}
