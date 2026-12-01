//! Optional presentation overrides and numeric expressions owned by color channels.

use super::{Construction, Id};
use crate::expr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub caption: Option<String>,
    pub label_mode: Option<i32>,
    pub fixed: Option<bool>,
    pub auxiliary: Option<bool>,
    pub selection_allowed: Option<bool>,
    pub tooltip: Option<i32>,
    pub point_size: Option<i32>,
    pub point_style: Option<i32>,
    pub line_type: Option<i32>,
    pub line_opacity: Option<i32>,
    pub fill_opacity: Option<f64>,
    pub fill: Option<FillStyle>,
    pub text_background: Option<[u8; 4]>,
    pub angle_radius: Option<i32>,
    pub right_angle: Option<bool>,
    pub label_offset: [Option<i32>; 2],
    pub segment_ends: [Option<u8>; 2],
    pub vector_arrow: Option<bool>,
    pub decoration: Option<u8>,
    pub slider_track_color: Option<[u8; 3]>,
    pub image_background: Option<bool>,
    pub image_interpolate: Option<bool>,
    pub playback: Option<Playback>,
    /// Whether the object leaves a trace.
    pub trace: Option<bool>,
    pub input_rounding: Option<super::control::NumberRounding>,
    /// The selected element of a drop-down list, from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_index: Option<i32>,
    /// `<ordering val=>`, the order of the whiteboard's layer manager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordering: Option<f64>,
    /// Element tags a file saved that have no field of their own, kept for
    /// a snapshot. `file_tags` edits them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_tags: Option<SavedTags>,
    /// `<algebra labelVisible=>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub algebra_label: Option<bool>,
    /// `<fixedSize val=>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed_size: Option<bool>,
    /// The `<animation>` a file saved for an object that is no slider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_animation: Option<SavedAnimation>,
    /// Whether an intersection point draws only the parts of its lines
    /// near it (`<showTrimmed>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_trimmed: Option<bool>,
    /// Whether a slope field draws arrows (`drawArrow` of `<lineStyle>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw_arrows: Option<bool>,
    /// Element tags of the file without a live field that the properties
    /// window edited, by name: the attributes in effect, none when the
    /// edit removed the tag. An edit wins over the tag of the same name the
    /// file saved (`saved_tags`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub file_tags: BTreeMap<String, Vec<(String, String)>>,
    pub edited_layer: bool,
    pub edited_thickness: bool,
    pub edited_slider: bool,
    pub edited_checkbox: bool,
    pub dynamic: DynamicColor,
}

impl Appearance {
    /// Archives use code 9. Older native snapshots stored the dialog index 4.
    pub fn label_mode(&self) -> Option<i32> {
        self.label_mode.map(|mode| if mode == 4 { 9 } else { mode })
    }
}

/// The interior pattern of an object, as the fill attributes of `<objColor>`
/// save it (`fillType`, `hatchAngle`, `hatchDistance`, `fillSymbol`,
/// `inverseFill`, `image`). A dialog edit stores the whole record as it is in
/// effect.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FillStyle {
    /// 0 plain, 1 hatched, 2 cross-hatched, 3 chessboard, 4 dotted,
    /// 5 honeycomb, 6 brick, 7 weaving, 8 symbols, 9 image.
    pub pattern: u8,
    /// The angle in degrees and the distance in pixels of a hatch.
    pub hatch: Option<[i32; 2]>,
    pub symbol: Option<String>,
    pub inverse: Option<bool>,
    /// The raster asset a command gave the object (`graphicsadapter`'s file
    /// name), or the path of a built-in picture. `None` keeps the image the
    /// file saved. It stays on the object whatever the pattern is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

impl FillStyle {
    /// The index of the image fill (`FillType.IMAGE`).
    pub const IMAGE: u8 = 9;

    /// `FillType.isHatch`: every pattern but the plain fill and the image.
    pub fn is_hatch(&self) -> bool {
        self.pattern != 0 && self.pattern != Self::IMAGE
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DynamicColor {
    pub edited: bool,
    pub space: u8,
    pub channels: [Option<String>; 4],
}

/// The tags of `saved_tags`, for the `type` of element they were read for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTags {
    pub class: String,
    pub tags: Vec<SavedTag>,
}

/// One saved tag with its attributes in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTag {
    pub name: String,
    pub attributes: Vec<[String; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<SavedTag>,
}

/// The attributes of `<animation step= speed= type= playing=>` as written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedAnimation {
    pub step: Option<String>,
    pub speed: Option<String>,
    pub mode: u8,
    pub playing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    pub speed: f64,
    pub mode: u8,
    pub playing: bool,
}

pub(super) enum Channel {
    Literal(f64),
    Object(Id),
    Expression(Box<expr::Entry>),
}

impl Channel {
    pub(super) fn inputs(&self) -> &[Id] {
        match self {
            Self::Literal(_) => &[],
            Self::Object(id) => std::slice::from_ref(id),
            Self::Expression(entry) => expr::presentation_inputs(entry),
        }
    }
}

impl DynamicColor {
    /// The object's static color in the selected coordinate system.
    pub fn components(&self, rgb: [u8; 3]) -> [f64; 3] {
        let [r, g, b] = rgb.map(|v| f64::from(v) / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        let light = (max + min) * 0.5;
        let hue = if chroma == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / chroma).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / chroma + 2.0) / 6.0
        } else {
            ((r - g) / chroma + 4.0) / 6.0
        };
        match self.space {
            1 => [hue, if max == 0.0 { 0.0 } else { chroma / max }, max],
            2 => [
                hue,
                if chroma == 0.0 {
                    0.0
                } else {
                    chroma / (1.0 - (2.0 * light - 1.0).abs())
                },
                light,
            ],
            _ => [r, g, b],
        }
    }
}

static DEFAULT: Appearance = Appearance {
    caption: None,
    label_mode: None,
    fixed: None,
    auxiliary: None,
    selection_allowed: None,
    tooltip: None,
    point_size: None,
    point_style: None,
    line_type: None,
    line_opacity: None,
    fill_opacity: None,
    fill: None,
    text_background: None,
    angle_radius: None,
    right_angle: None,
    label_offset: [None; 2],
    segment_ends: [None; 2],
    vector_arrow: None,
    decoration: None,
    slider_track_color: None,
    image_background: None,
    image_interpolate: None,
    playback: None,
    trace: None,
    input_rounding: None,
    selected_index: None,
    ordering: None,
    saved_tags: None,
    algebra_label: None,
    fixed_size: None,
    saved_animation: None,
    show_trimmed: None,
    draw_arrows: None,
    file_tags: BTreeMap::new(),
    edited_layer: false,
    edited_thickness: false,
    edited_slider: false,
    edited_checkbox: false,
    dynamic: DynamicColor {
        edited: false,
        space: 0,
        channels: [None, None, None, None],
    },
};

impl Construction {
    pub fn angle_radius(&self, id: Id, angle: super::angle::AngleGeometry, scale: f64) -> f64 {
        self.appearance(id).angle_radius.map_or_else(
            || angle.radius(scale),
            |cap| angle.radius_with_cap(scale, f64::from(cap.clamp(10, 100))),
        )
    }

    pub fn appearance(&self, id: Id) -> &Appearance {
        self.appearances.get(&id).unwrap_or(&DEFAULT)
    }

    pub fn appearances(&self) -> impl Iterator<Item = (Id, &Appearance)> {
        self.appearances.iter().map(|(&id, style)| (id, style))
    }

    pub fn set_appearance(&mut self, id: Id, style: Appearance) -> Result<(), String> {
        self.set_appearance_inner(id, style, false)
    }

    /// When replaying after deletion, an invalid color source is discarded
    /// while the other presentation fields are retained.
    pub(crate) fn restore_appearance(&mut self, id: Id, style: Appearance) {
        let _ = self.set_appearance_inner(id, style, true);
    }

    fn set_appearance_inner(
        &mut self,
        id: Id,
        mut style: Appearance,
        tolerate_missing: bool,
    ) -> Result<(), String> {
        if !self.exists(id) {
            return Err("object is missing".into());
        }
        let mut changed = [const { None }; 4];
        for (i, update) in changed.iter_mut().enumerate() {
            if style.dynamic.channels[i] == self.appearance(id).dynamic.channels[i] {
                continue;
            }
            let Some(source) = style.dynamic.channels[i].as_deref() else {
                *update = Some(None);
                continue;
            };
            if let Some(channel) = self.prepare_color_channel(source) {
                *update = Some(Some(channel));
            } else if tolerate_missing {
                style.dynamic.channels[i] = None;
                *update = Some(None);
            } else {
                return Err("invalid numeric color channel".into());
            }
        }
        if changed.iter().any(Option::is_some) {
            let channels = self.appearance_channels.entry(id).or_default();
            for (channel, update) in channels.iter_mut().zip(changed) {
                if let Some(update) = update {
                    *channel = update;
                }
            }
            if channels.iter().all(Option::is_none) {
                self.appearance_channels.remove(&id);
            }
        }
        if let Some(caption) = &style.caption {
            if let Ok(index) = self.controls.binary_search_by_key(&id, |(id, _)| *id) {
                self.controls[index].1.caption.clone_from(caption);
            }
        }
        if let Some(image) = self.images.instances.get_mut(&id) {
            image.style.background = style.image_background.unwrap_or(image.style.background);
            image.style.interpolate = style.image_interpolate.unwrap_or(image.style.interpolate);
            if let Some(alpha) = style.fill_opacity {
                image.style.alpha = alpha.clamp(0.0, 1.0) as f32;
            }
            // `setFillImage` of an image changes the picture it shows. Its
            // name stays the one of its line.
            let name = style.fill.as_ref().and_then(|fill| fill.image.as_deref());
            if let Some((_, asset)) = name.and_then(|name| self.images.assets.get(name)) {
                image.asset = asset.clone();
            }
        }
        if style.playback != self.appearance(id).playback {
            if let Some(playback) = style.playback {
                use super::animation::{Animation, AnimationMode};
                // the increment is the one of the slider, also when its
                // command gave it
                let step = match self.animations.get(&id) {
                    Some(&animation) => (!animation.auto_step).then_some(animation.step),
                    None => self.read_fresh_animation(id, |_, animation| {
                        (!animation.auto_step).then_some(animation.step)
                    }),
                };
                let mode = AnimationMode::from_code(i64::from(playback.mode));
                let mut animation = Animation::saved(step, playback.speed, mode, playback.playing);
                // A speed object is not a value of the dialog: it stays
                // while the speed shown is the one the animation reads.
                if let Some(old) = self
                    .animations
                    .get(&id)
                    .filter(|animation| animation.speed == playback.speed)
                {
                    animation.speed_object = old.speed_object;
                } else if playback.speed == 1.0 && !self.animations.contains_key(&id) {
                    // The dialog shows 1 until the object first animates;
                    // it starts with the speed of its command.
                    let fresh = self.fresh_animation(id);
                    animation.speed = fresh.speed;
                    animation.speed_object = fresh.speed_object;
                }
                self.restore_animation(id, animation, playback.playing);
                if !self.has_animations() {
                    self.set_animation_running(false);
                }
            }
        }
        let rounding_changed = style.input_rounding != self.appearance(id).input_rounding;
        self.appearances.insert(id, style);
        if rounding_changed {
            self.refresh_text_rounding(id);
        }
        Ok(())
    }

    pub(super) fn prepare_color_channel(&self, source: &str) -> Option<Channel> {
        if let Ok(value) = source.parse::<f64>() {
            return value.is_finite().then_some(Channel::Literal(value));
        }
        if let Some(id) = self.id(source) {
            return self.kind(id).is_number().then_some(Channel::Object(id));
        }
        expr::presentation_number(self, source).map(Channel::Expression)
    }

    pub(super) fn channel_value(&self, channel: &Channel) -> Option<f64> {
        match channel {
            Channel::Literal(value) => Some(*value),
            Channel::Object(id) => self.number(*id),
            Channel::Expression(entry) => expr::presentation_value(self, entry),
        }
    }

    fn color_channel(&self, channel: Option<&Channel>) -> Option<f64> {
        let value = self.channel_value(channel?)?;
        value.is_finite().then(|| {
            let x = value.rem_euclid(2.0);
            x.min(2.0 - x)
        })
    }

    /// The channels that colour `id` and their colour space.
    fn color_channels(&self, id: Id) -> Option<(&[Option<Channel>; 4], u8)> {
        match self.tool_looks.get(&id) {
            Some(look) if look.channels.iter().any(Option::is_some) => {
                Some((&look.channels, look.space))
            }
            _ => Some((
                self.appearance_channels.get(&id)?,
                self.appearance(id).dynamic.space,
            )),
        }
    }

    pub fn dynamic_fill_opacity(&self, id: Id) -> Option<f64> {
        self.color_channel(self.color_channels(id)?.0[3].as_ref())
    }

    pub fn dynamic_color(&self, id: Id, rgb: [u8; 3]) -> Option<[u8; 3]> {
        let (channels, space) = self.color_channels(id)?;
        if channels[..3].iter().all(Option::is_none) {
            return None;
        }
        let dynamic = DynamicColor {
            space,
            ..DynamicColor::default()
        };
        let base = dynamic.components(rgb);
        let [x, y, z] =
            std::array::from_fn(|i| self.color_channel(channels[i].as_ref()).unwrap_or(base[i]));
        let rgb = match space {
            1 | 2 => {
                let chroma = if space == 1 {
                    z * y
                } else {
                    (1.0 - (2.0 * z - 1.0).abs()) * y
                };
                let hue = (x * 6.0).rem_euclid(6.0);
                let mid = chroma * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
                let rgb = match hue as u8 {
                    0 => [chroma, mid, 0.0],
                    1 => [mid, chroma, 0.0],
                    2 => [0.0, chroma, mid],
                    3 => [0.0, mid, chroma],
                    4 => [mid, 0.0, chroma],
                    _ => [chroma, 0.0, mid],
                };
                let offset = if space == 1 {
                    z - chroma
                } else {
                    z - chroma * 0.5
                };
                rgb.map(|c| c + offset)
            }
            _ => [x, y, z],
        };
        // `GeoElement.getObjectColor` cuts an RGB channel off,
        // `GColor.newColorHSB` rounds it in floats and `newColorHSL` takes
        // 256 steps.
        Some(rgb.map(|v| match space {
            1 => (v as f32 * 255.0 + 0.5) as u8,
            2 => (256.0 * v).min(255.0) as u8,
            _ => (255.0 * v) as u8,
        }))
    }
}
