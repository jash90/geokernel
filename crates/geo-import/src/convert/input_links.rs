//! The links of the input boxes of older files (`<linkedGeo exp=>`).

use super::Converter;
use crate::xml::Element;
use geo_kernel::kernel::Def;
use geo_kernel::script::saved::Property;
use std::collections::BTreeMap;

impl Converter {
    /// `MyXMLHandler.processLinkedGeoList`: once the whole construction is
    /// read, an input box that only its element made is linked to the object
    /// its `<linkedGeo>` names, which may come later in the file. The box
    /// keeps its place and stays free (`GeoInputBox.setLinkedGeo`); a name of
    /// no object leaves it unlinked, as `lookupLabel` does.
    pub(super) fn link_input_boxes(&mut self, elements: &BTreeMap<&str, &Element>) {
        for (&label, el) in elements {
            let Some(linked) = el.linked_geo.as_deref() else {
                continue;
            };
            if el.kind != "textfield" || self.produced.contains(label) {
                continue;
            }
            let (Some(id), Some(_)) = (self.kernel.id(label), self.kernel.id(linked)) else {
                continue;
            };
            if !matches!(self.kernel.def(id), Def::InputBox(None)) {
                continue;
            }
            let property = Property::InputBoxLink {
                label: label.to_owned(),
                linked: linked.to_owned(),
            };
            if property.apply(&mut self.kernel).is_ok() {
                self.out.script.push(property.to_string());
            }
        }
    }
}
