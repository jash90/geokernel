//! Writes the perspective.

use super::{ExportError, Xml};
use crate::layout::Layout;
use crate::options::Tag;
use crate::toolbar::Toolbars;

/// A perspective with nothing but definitions of toolbars, and the bars of
/// the program.
pub(super) fn toolbars(xml: &mut Xml, toolbars: &Toolbars) -> Result<(), ExportError> {
    xml.open("perspectives", &[])?;
    xml.open("perspective", &[("id", "tmp")])?;
    xml.open("panes", &[])?;
    xml.close("panes");
    xml.open("views", &[])?;
    hidden_panels(xml, toolbars, &[])?;
    xml.close("views");
    program_bars(xml, toolbars)?;
    xml.close("perspective");
    xml.close("perspectives");
    Ok(())
}

/// Panels that are not among `written`, for their definitions.
pub(super) fn hidden_panels(
    xml: &mut Xml,
    toolbars: &Toolbars,
    written: &[&str],
) -> Result<(), ExportError> {
    for (id, definition) in toolbars.panels() {
        let id = id.to_string();
        if written.contains(&id.as_str()) {
            continue;
        }
        xml.tag(
            "view",
            &[
                ("id", id.as_str()),
                ("toolbar", definition),
                ("visible", "false"),
                ("inframe", "false"),
                ("stylebar", "false"),
                ("location", "1"),
                ("size", "300"),
                ("window", "100,100,600,400"),
            ],
        )?;
    }
    Ok(())
}

/// The bars of the window as the program has them, the toolbar with the
/// definition of the window.
pub(super) fn program_bars(xml: &mut Xml, toolbars: &Toolbars) -> Result<(), ExportError> {
    for (name, attributes) in crate::bars::PROGRAM {
        let mut attributes = attributes.to_vec();
        if let (true, Some(definition)) = (*name == "toolbar", toolbars.general()) {
            attributes.insert(1, ("items", definition));
        }
        xml.tag(name, &attributes)?;
    }
    Ok(())
}

pub(super) fn write(xml: &mut Xml, layout: &Layout) -> Result<(), ExportError> {
    let flag = |on| if on { "true" } else { "false" };
    xml.open("perspectives", &[])?;
    xml.open("perspective", &[("id", "tmp")])?;
    xml.open("panes", &[])?;
    for pane in &layout.panes {
        let way: Vec<_> = pane
            .location
            .iter()
            .map(|&second| if second { "1" } else { "0" })
            .collect();
        xml.tag(
            "pane",
            &[
                ("location", &way.join(",")),
                ("divider", &pane.divider.to_string()),
                ("orientation", if pane.vertical { "0" } else { "1" }),
            ],
        )?;
    }
    xml.close("panes");
    xml.open("views", &[])?;
    for panel in &layout.panels {
        let way: Vec<_> = panel.location.iter().map(u8::to_string).collect();
        let window = panel.window.map(|n| n.to_string()).join(",");
        let (id, size) = (panel.id.to_string(), panel.size.to_string());
        let way = way.join(",");
        let mut attributes = vec![("id", id.as_str())];
        if let Some(toolbar) = &panel.toolbar {
            attributes.push(("toolbar", toolbar));
        }
        attributes.extend([
            ("visible", flag(panel.visible)),
            ("inframe", flag(panel.in_frame)),
            ("stylebar", flag(panel.style_bar)),
            ("location", &way),
            ("size", &size),
        ]);
        if let Some(tab) = &panel.tab {
            attributes.push(("tab", tab));
        }
        attributes.push(("window", &window));
        if let Some(plane) = &panel.plane {
            attributes.push(("plane", plane));
        }
        xml.tag("view", &attributes)?;
    }
    xml.close("views");
    for bar in &layout.bars {
        super::options::write(xml, bar)?;
    }
    // a perspective without a bar hides it in the reference
    missing_bars(xml, &layout.bars)?;
    xml.close("perspective");
    xml.close("perspectives");
    Ok(())
}

/// The bars of the window that `bars` do not have.
pub(super) fn missing_bars(xml: &mut Xml, bars: &[Tag]) -> Result<(), ExportError> {
    for (name, attributes) in crate::bars::PROGRAM {
        if !bars.iter().any(|bar| bar.name() == *name) {
            xml.tag(name, attributes)?;
        }
    }
    Ok(())
}
