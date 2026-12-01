//! Writes the construction protocol settings.

use super::{flag, ExportError, Xml};
use crate::protocol::{NavigationBar, ProtocolSettings, COLUMNS};

impl ProtocolSettings {
    pub(super) fn in_gui(&self) -> bool {
        self.columns.is_some() || self.options.is_some() || self.shown_bar().is_some()
    }

    /// The bar, unless no view shows it: then nothing of it is saved.
    fn shown_bar(&self) -> Option<&NavigationBar> {
        self.navigation.as_ref().filter(|bar| !bar.views.is_empty())
    }

    pub(super) fn write(&self, xml: &mut Xml) -> Result<(), ExportError> {
        if let Some(columns) = &self.columns {
            let names: [String; COLUMNS] = std::array::from_fn(|i| format!("col{i}"));
            let attributes: [(&str, &str); COLUMNS] =
                std::array::from_fn(|i| (names[i].as_str(), flag(columns[i])));
            xml.tag("consProtColumns", &attributes)?;
        }
        if let Some(options) = &self.options {
            xml.tag(
                "consProtocol",
                &[
                    ("useColors", flag(options.use_colors)),
                    ("addIcons", flag(options.add_icons)),
                    ("showOnlyBreakpoints", flag(options.only_breakpoints)),
                ],
            )?;
        }
        if let Some(bar) = self.shown_bar() {
            let views: Vec<String> = bar.views.iter().map(i32::to_string).collect();
            let delay = bar.play_delay.to_string();
            let step = bar.step.map(|step| step.to_string());
            let views = views.join(" ");
            let mut attributes = vec![
                ("id", views.as_str()),
                ("playButton", flag(bar.play_button)),
                ("playDelay", &delay),
                ("protButton", flag(bar.protocol_button)),
            ];
            if let Some(step) = &step {
                attributes.push(("consStep", step));
            }
            xml.tag("consProtNavigationBar", &attributes)?;
        }
        Ok(())
    }
}
