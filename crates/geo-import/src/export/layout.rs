//! Writes the perspective.

use super::{ExportError, Writer};
use crate::layout::Layout;

impl Writer<'_> {
    pub(super) fn layout(&mut self, layout: &Layout) -> Result<(), ExportError> {
        let flag = |on| if on { "true" } else { "false" };
        self.xml.open("perspectives", &[])?;
        self.xml.open("perspective", &[("id", "tmp")])?;
        self.xml.open("panes", &[])?;
        for pane in &layout.panes {
            let way: Vec<_> = pane
                .location
                .iter()
                .map(|&second| if second { "1" } else { "0" })
                .collect();
            self.xml.tag(
                "pane",
                &[
                    ("location", &way.join(",")),
                    ("divider", &pane.divider.to_string()),
                    ("orientation", if pane.vertical { "0" } else { "1" }),
                ],
            )?;
        }
        self.xml.close("panes");
        self.xml.open("views", &[])?;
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
            self.xml.tag("view", &attributes)?;
        }
        self.xml.close("views");
        for bar in &layout.bars {
            let attributes: Vec<_> = bar
                .attributes
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect();
            self.xml.tag(bar.name, &attributes)?;
        }
        self.xml.close("perspective");
        self.xml.close("perspectives");
        Ok(())
    }
}
