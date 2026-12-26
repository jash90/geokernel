use super::{command_input, failure, ExportError, Writer};
use geo_kernel::{Def, Id};

impl Writer<'_> {
    fn helper_label(&mut self) -> String {
        loop {
            self.export_helpers += 1;
            let name = format!("ggbExport_{{{}}}", self.export_helpers);
            if self.c.id(&name).is_none() {
                return name;
            }
        }
    }

    fn helper_element(&mut self, class: &str, label: &str) -> Result<(), ExportError> {
        self.xml.open(
            "element",
            &[
                ("type", class),
                ("label", label),
                ("geokernelExportHelper", "true"),
            ],
        )?;
        self.xml
            .tag("show", &[("object", "false"), ("label", "false")])?;
        self.xml.val("auxiliary", "true")?;
        self.xml.val("fixed", "true")?;
        self.xml.buffer.push_str("</element>\n");
        Ok(())
    }

    pub(super) fn export_expression_helper(
        &mut self,
        class: &str,
        expression: &str,
    ) -> Result<String, ExportError> {
        let label = self.helper_label();
        self.xml.tag(
            "expression",
            &[("label", &label), ("exp", expression), ("type", class)],
        )?;
        self.helper_element(class, &label)?;
        Ok(label)
    }

    pub(super) fn growable_intersection(
        &mut self,
        inputs: &[&str],
        outputs: &[Id],
    ) -> Result<bool, ExportError> {
        let c = self.c;
        let [first, ..] = *outputs else {
            return Ok(false);
        };
        let Def::IntersectBoundary(def) = c.def(first) else {
            return Ok(false);
        };
        let Some((parents, _)) = def.native_output_slot() else {
            return Ok(false);
        };
        let slot_of = |id| {
            let Def::IntersectBoundary(def) = c.def(id) else {
                return None;
            };
            let (inputs, slot) = def.native_output_slot()?;
            (inputs == parents).then_some(slot)
        };
        let slots = outputs
            .iter()
            .map(|&id| slot_of(id))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| failure("inconsistent intersection output slots"))?;
        let count = def
            .native_output_count(c)
            .expect("native intersection output count");
        let size = count.max(slots.iter().max().copied().unwrap_or_default() + 1);
        let mut labels = vec![None; size];
        for (&id, slot) in outputs.iter().zip(slots) {
            if labels[slot].replace(c.label(id).to_owned()).is_some() {
                return Err(failure("duplicate intersection output slot"));
            }
        }
        let mut helpers = Vec::new();
        let labels = labels
            .into_iter()
            .map(|label| {
                label.unwrap_or_else(|| {
                    // A blank output makes GeoGebra allocate a visible default
                    // point label. Use a hidden point that cannot take a user label.
                    let label = self.helper_label();
                    helpers.push(label.clone());
                    label
                })
            })
            .collect::<Vec<_>>();
        self.xml.open("command", &[("name", "Intersect")])?;
        self.xml.numbered(
            "input",
            inputs
                .iter()
                .map(|input| command_input(c, input))
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        self.xml.numbered("output", labels)?;
        self.xml.buffer.push_str("</command>\n");
        for label in &helpers {
            self.helper_element("point", label)?;
        }
        Ok(true)
    }
}
