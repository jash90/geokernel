// The kinds, their tags and the factory styles follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/ConstructionDefaults.java
//   source/shared/common/src/main/java/org/geogebra/common/io/ConsElementXMLHandler.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The default styles of new objects (`geogebra_defaults2d.xml`).

use crate::options::Tag;
use crate::{archive, xml, ImportError};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::sync::OnceLock;

pub(crate) const FILE: &str = "geogebra_defaults2d.xml";
pub(crate) const MAX_BYTES: u64 = 1 << 20;
const MAX_TAGS: usize = 4096;

/// What the program starts with, as the reference writes it.
const FACTORY: &str = include_str!("factory_defaults.xml");

/// The default style of one kind of object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// `ConstructionDefaults.DEFAULT_*`.
    pub kind: i32,
    class: String,
    label: String,
    tags: Vec<Tag>,
}

impl Style {
    pub fn get(&self, tag: &str, key: &str) -> Option<&str> {
        self.tags.iter().find(|t| t.name == tag)?.get(key)
    }
}

/// The default styles, by the kind of the object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defaults(Vec<Style>);

impl Default for Defaults {
    fn default() -> Self {
        Self::factory().clone()
    }
}

const VAL: &[&str] = &["val"];
const XYZ: &[&str] = &["x", "y", "z", "w"];

/// The tags of a default element: what `getStyleXML` and `getXMLtags` of
/// the objects in `createDefaultGeoElements` write.
const TAGS: &[(&str, &[&str])] = &[
    ("value", VAL),
    ("file", &["name"]),
    ("inBackground", VAL),
    ("show", &["object", "label", "ev"]),
    (
        "objColor",
        &[
            "r",
            "g",
            "b",
            "alpha",
            "inverseFill",
            "hatchAngle",
            "hatchDistance",
            "fillType",
            "fillSymbol",
        ],
    ),
    ("bgColor", &["r", "g", "b", "alpha"]),
    ("borderColor", &["r", "g", "b", "alpha"]),
    ("layer", VAL),
    ("autocolor", VAL),
    ("labelOffset", &["x", "y"]),
    ("labelMode", VAL),
    ("tooltipMode", VAL),
    ("caption", VAL),
    ("animation", &["step", "speed", "type", "playing"]),
    ("fixed", VAL),
    ("auxiliary", VAL),
    ("breakpoint", VAL),
    ("selectionAllowed", VAL),
    ("trace", VAL),
    ("decoration", &["type"]),
    (
        "lineStyle",
        &["thickness", "type", "typeHidden", "opacity", "drawArrow"],
    ),
    ("eqnStyle", &["style", "parameter"]),
    ("coordStyle", &["style"]),
    ("pointSize", VAL),
    ("pointStyle", VAL),
    ("arcSize", VAL),
    ("angleStyle", VAL),
    ("allowReflexAngle", VAL),
    ("forceReflexAngle", VAL),
    ("emphasizeRightAngle", VAL),
    ("outlyingIntersections", VAL),
    ("keepTypeOnTransform", VAL),
    ("startStyle", VAL),
    ("endStyle", VAL),
    ("headStyle", VAL),
    ("simplifyCoefficients", VAL),
    ("levelOfDetailQuality", VAL),
    ("fading", VAL),
    (
        "slider",
        &[
            "min",
            "max",
            "absoluteScreenLocation",
            "width",
            "x",
            "y",
            "fixed",
            "horizontal",
            "showAlgebra",
        ],
    ),
    ("checkbox", &["fixed"]),
    ("isLaTeX", VAL),
    ("font", &["serif", "size", "sizeM", "style"]),
    ("decimals", VAL),
    ("significantfigures", VAL),
    ("coords", XYZ),
    ("eigenvectors", &["x0", "y0", "z0", "x1", "y1", "z1"]),
    ("matrix", &["A0", "A1", "A2", "A3", "A4", "A5"]),
];

/// What a template gives to the default object of the same kind
/// (`GeoElement.setVisualStyle` and its overrides). The rest stays, such as
/// whether the objects are shown, the interval of a slider, the ends of a
/// segment and the head of a vector.
const VISUAL: &[(&str, &[&str])] = &[
    ("show", &["label"]),
    ("labelMode", VAL),
    ("tooltipMode", VAL),
    ("coordStyle", &["style"]),
    ("eqnStyle", &["style", "parameter"]),
    ("objColor", &["r", "g", "b"]),
    ("bgColor", &["r", "g", "b", "alpha"]),
    (
        "lineStyle",
        &["thickness", "type", "typeHidden", "opacity", "drawArrow"],
    ),
    ("decoration", &["type"]),
    ("animation", &["step", "type"]),
    ("fixed", VAL),
    ("auxiliary", VAL),
    ("selectionAllowed", VAL),
    ("pointSize", VAL),
    ("pointStyle", VAL),
    ("arcSize", VAL),
    ("angleStyle", VAL),
    ("emphasizeRightAngle", VAL),
    ("outlyingIntersections", VAL),
    ("slider", &["fixed"]),
    ("font", &["serif", "size", "sizeM", "style"]),
    ("decimals", VAL),
    ("significantfigures", VAL),
    ("isLaTeX", VAL),
    ("inBackground", VAL),
];

/// The filling, which only the kinds of `FILLED` take over.
const FILLING: &[&str] = &[
    "alpha",
    "fillType",
    "fillSymbol",
    "hatchAngle",
    "hatchDistance",
];

/// Inequalities, conics, sectors, functions of two variables, polygons, loci,
/// images and curves: the default objects that `isFillable`. The default
/// number and the default angle are none.
const FILLED: [i32; 8] = [23, 40, 41, 65, 70, 80, 110, 3400];

impl Defaults {
    /// The styles of the program, before anybody changed them.
    pub fn factory() -> &'static Self {
        static STYLES: OnceLock<Defaults> = OnceLock::new();
        STYLES.get_or_init(|| {
            let mut styles = Defaults(Vec::new());
            styles
                .read_with(FACTORY, true)
                .expect("the embedded styles are well formed");
            styles
        })
    }

    /// The styles of a file over the program's own.
    pub fn from_file(text: &str) -> Result<Self, ImportError> {
        let mut styles = Self::default();
        styles.read(text)?;
        Ok(styles)
    }

    /// The text of `geogebra_defaults2d.xml`.
    pub fn file(&self) -> Result<String, crate::export::ExportError> {
        crate::export::options::defaults_xml(self)
    }

    pub fn is_factory(&self) -> bool {
        self == Self::factory()
    }

    pub fn style(&self, kind: i32) -> Option<&Style> {
        self.0.iter().find(|style| style.kind == kind)
    }

    pub fn styles(&self) -> impl Iterator<Item = &Style> {
        self.0.iter()
    }

    /// Sets an attribute of the default style `kind`. Answers `false` for
    /// a kind or an attribute that does not exist.
    pub fn set(&mut self, kind: i32, tag: &str, key: &str, value: String) -> bool {
        let Some((name, key)) = TAGS
            .iter()
            .find(|(name, _)| *name == tag)
            .and_then(|(name, keys)| Some((*name, *keys.iter().find(|k| **k == key)?)))
        else {
            return false;
        };
        let Some(style) = self.0.iter_mut().find(|style| style.kind == kind) else {
            return false;
        };
        style.put(name, key, Some(value));
        true
    }

    /// Gives every kind the look it has in `template`
    /// (`ConstructionDefaults.setConstructionDefaults`).
    pub fn take_visual_styles(&mut self, template: &Self) {
        for style in &mut self.0 {
            let Some(theirs) = template.style(style.kind) else {
                continue;
            };
            let bottom = style.get("layer", "val").is_none_or(|layer| layer == "0");
            let layer: &[_] = if bottom { &[("layer", VAL)] } else { &[] };
            let filled = FILLED.contains(&style.kind);
            let filling: &[_] = if filled {
                &[("objColor", FILLING)]
            } else {
                &[]
            };
            for (tag, keys) in [VISUAL, layer, filling].concat() {
                for key in keys {
                    style.put(tag, key, theirs.get(tag, key).map(str::to_owned));
                }
            }
        }
    }

    /// Takes the style of one kind back to the program's.
    pub fn reset(&mut self, kind: i32) {
        let factory = Self::factory().style(kind).cloned();
        if let (Some(style), Some(factory)) =
            (self.0.iter_mut().find(|style| style.kind == kind), factory)
        {
            *style = factory;
        }
    }

    /// Reads the styles of a file over the present ones. A tag the file
    /// leaves out keeps its value, as the default objects do in the
    /// reference.
    pub(crate) fn read(&mut self, text: &str) -> Result<(), ImportError> {
        self.read_with(text, false)
    }

    /// With `grow` every kind is taken, else only the known ones.
    fn read_with(&mut self, text: &str, grow: bool) -> Result<(), ImportError> {
        let mut reader = Reader::from_str(text);
        let mut depth = 0usize;
        let mut open: Option<(usize, usize)> = None;
        let mut tags = 0;
        loop {
            let event = reader.read_event().map_err(xml::bad)?;
            let (e, empty) = match &event {
                Event::Start(e) => (e, false),
                Event::Empty(e) => (e, true),
                Event::End(_) => {
                    depth = depth.saturating_sub(1);
                    if open.is_some_and(|(at, _)| depth <= at) {
                        open = None;
                    }
                    continue;
                }
                Event::Eof => return Ok(()),
                _ => continue,
            };
            let name = e.name();
            let name: &str = name.as_ref();
            if let Some((_, style)) = open.filter(|(at, _)| depth == at + 1) {
                if let Some((name, keys)) = TAGS.iter().find(|(tag, _)| *tag == name) {
                    let tag = Tag::read(name, keys, e)?;
                    let kept = &mut self.0[style].tags;
                    match kept.iter_mut().find(|t| t.name == tag.name) {
                        Some(kept) => *kept = tag,
                        None => kept.push(tag),
                    }
                }
            } else if name == "element" && open.is_none() {
                let head = Tag::read("element", &["type", "label", "default"], e)?;
                let kind = head
                    .get("default")
                    .and_then(|kind| kind.parse::<i32>().ok());
                if let (Some(kind), false) = (kind, empty) {
                    let known = self.0.iter().position(|style| style.kind == kind);
                    let at = match known {
                        Some(at) => Some(at),
                        None if !grow => None,
                        None => {
                            self.0.push(Style {
                                kind,
                                class: head.get("type").unwrap_or_default().to_owned(),
                                label: head.get("label").unwrap_or_default().to_owned(),
                                tags: Vec::new(),
                            });
                            Some(self.0.len() - 1)
                        }
                    };
                    open = at.map(|at| (depth, at));
                }
            }
            tags += 1;
            if tags > MAX_TAGS {
                return Err(ImportError::TooManyItems);
            }
            if !empty {
                depth += 1;
                if depth > xml::MAX_DEPTH {
                    return Err(ImportError::TooDeep);
                }
            }
        }
    }

    /// Every style with its tags, in the order of the file.
    pub(crate) fn elements(&self) -> impl Iterator<Item = (&Style, &[Tag])> {
        self.0.iter().map(|style| (style, style.tags.as_slice()))
    }

    /// The styles of the archive `bytes` over `self`; `None` when it has none.
    pub(crate) fn from_archive(
        archive: &archive::AssetArchive,
    ) -> Result<Option<Self>, ImportError> {
        let bytes = archive.defaults2d()?;
        if bytes.is_empty() {
            return Ok(None);
        }
        let text = std::str::from_utf8(&bytes).map_err(xml::bad)?;
        let mut styles = Self::factory().clone();
        styles.read(text.trim_start_matches('\u{feff}'))?;
        Ok(Some(styles))
    }
}

impl Style {
    /// Sets an attribute, or takes it out and the tag with the last one.
    fn put(&mut self, name: &'static str, key: &'static str, value: Option<String>) {
        let at = match self.tags.iter().position(|t| t.name == name) {
            Some(at) => at,
            None if value.is_none() => return,
            None => {
                self.tags.push(Tag {
                    name,
                    attributes: Vec::new(),
                });
                self.tags.len() - 1
            }
        };
        self.tags[at].set(key, value);
        if self.tags[at].attributes.is_empty() {
            self.tags.remove(at);
        }
    }

    pub(crate) fn class(&self) -> &str {
        &self.class
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_factory_styles_have_every_kind_once() {
        let factory = Defaults::factory();
        let mut kinds: Vec<_> = factory.styles().map(|style| style.kind).collect();
        kinds.sort_unstable();
        assert_eq!(
            kinds,
            [
                10, 11, 12, 13, 14, 16, 20, 21, 23, 24, 25, 30, 40, 41, 50, 52, 60, 65, 70, 71, 80,
                100, 110, 120, 130, 3400
            ]
        );
        let point = factory.style(10).unwrap();
        assert_eq!(point.get("objColor", "g"), Some("77"));
        assert_eq!(point.get("pointSize", "val"), Some("5"));
        assert!(Defaults::default().is_factory());
    }

    /// The embedded styles are those the reference writes.
    #[test]
    fn the_factory_styles_are_the_recorded_ones() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../golden/ggb/casview/casview-rows-001.ggb"
        );
        let bytes = std::fs::read(path).unwrap();
        let imported = crate::import(&bytes).unwrap();
        assert!(imported.defaults.unwrap().is_factory());
    }

    /// `golden/ggb/saved/saved-template-001.ggb` over the program's own
    /// styles gives those of `saved-template-016.ggb`.
    #[test]
    fn a_template_changes_the_default_styles_as_recorded() {
        let recorded = |case: &str| {
            let path = format!(
                "{}/../../golden/ggb/saved/saved-template-{case}.ggb",
                env!("CARGO_MANIFEST_DIR")
            );
            let bytes = std::fs::read(path).unwrap();
            crate::import(&bytes).unwrap().defaults.unwrap()
        };
        let mut styles = Defaults::default();
        styles.take_visual_styles(&recorded("001"));
        let mut different = Vec::new();
        for there in recorded("016").styles() {
            let here = styles.style(there.kind).unwrap();
            for (tag, keys) in TAGS {
                for key in *keys {
                    // GeoGebra gives these two the next colour of its turn
                    if matches!(there.kind, 60 | 3400) && *tag == "objColor" {
                        continue;
                    }
                    let (a, b) = (here.get(tag, key), there.get(tag, key));
                    // 0.35 is written back as the nearest float
                    let number = |value: Option<&str>| {
                        value.and_then(|v| v.parse::<f64>().ok()).map(|v| v as f32)
                    };
                    if a != b && (number(a).is_none() || number(a) != number(b)) {
                        different.push(format!("{} {tag} {key}: {a:?} -> {b:?}", there.kind));
                    }
                }
            }
        }
        assert_eq!(
            different,
            // the same step, which GeoGebra writes as a number
            [r#"52 animation step: Some("2°") -> Some("0.03490658503988659")"#]
        );
    }

    #[test]
    fn an_unlocked_checkbox_default_has_no_tag_in_the_file() {
        // ConstructionDefaults.getDefaultsXML at 112919f. Reading over
        // a fresh set of defaults restores the locked position.
        let mut defaults = Defaults::default();
        for locked in [false, true] {
            let value = locked.to_string();
            assert!(defaults.set(120, "checkbox", "fixed", value.clone()));
            let file = defaults.file().unwrap();
            let element = file
                .split_once(r#"default="120">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert_eq!(element.contains("<checkbox"), locked);
            assert_eq!(
                defaults.style(120).unwrap().get("checkbox", "fixed"),
                Some(value.as_str())
            );
            let read = Defaults::from_file(&file).unwrap();
            assert_eq!(
                read.style(120).unwrap().get("checkbox", "fixed"),
                Some("true")
            );
        }
    }

    #[test]
    fn a_file_changes_the_tags_it_has() {
        let mut styles = Defaults::default();
        styles
            .read(
                r#"<geogebra><defaults><element type="point" label="x" default="10">
                <pointSize val="7"/><ggbscript val="Delete(A)"/></element>
                <element type="point" default="999"><pointSize val="9"/></element>
                <element type="point" label="A"><pointSize val="8"/></element>
                </defaults></geogebra>"#,
            )
            .unwrap();
        let point = styles.style(10).unwrap();
        assert_eq!(point.get("pointSize", "val"), Some("7"));
        assert_eq!(point.get("pointStyle", "val"), Some("0"));
        assert_eq!(point.get("ggbscript", "val"), None);
        assert!(styles.style(999).is_none());
        assert!(!styles.is_factory());
        styles.reset(10);
        assert!(styles.is_factory());
    }

    #[test]
    fn a_hostile_file_is_bounded() {
        let deep = "<a>".repeat(xml::MAX_DEPTH + 2);
        assert_eq!(Defaults::default().read(&deep), Err(ImportError::TooDeep));
        let long = "<a/>".repeat(MAX_TAGS + 1);
        assert_eq!(
            Defaults::default().read(&long),
            Err(ImportError::TooManyItems)
        );
    }
}
