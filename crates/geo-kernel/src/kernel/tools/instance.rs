//! Each invocation evaluates its body in a separate construction. The host
//! only stores the algorithm's input edges and its published outputs.

use super::{OutputLook, RunLook, Tool};
use crate::algo::{arc::ArcData, conic_nd::ConicData, polygon::PolygonDef};
use crate::expr;
use crate::kernel::locus::LocusData;
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::script::tools::{converted, expand};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const COPIED_INPUT: u32 = u32::MAX;

#[derive(Default)]
pub(in crate::kernel) struct Instances {
    by_id: BTreeMap<u32, Instance>,
    by_output: BTreeMap<Id, u32>,
    latest: BTreeMap<u32, BTreeSet<(u64, u32)>>,
    computation: u64,
    next: u32,
    epoch: u64,
    pub(super) input_names: BTreeMap<Id, String>,
    pub(super) replaced_conditions: BTreeSet<Id>,
    copies: BTreeMap<Id, InputCopy>,
}

struct Instance {
    tool: Arc<Tool>,
    inputs: Arc<[Id]>,
    local: Construction,
    local_inputs: Vec<Id>,
    outputs: Vec<Id>,
    published: Vec<Id>,
    records: Vec<OutputRecord>,
    epoch: u64,
    computation: u64,
    looks: Vec<[Option<f64>; 5]>,
    defined: bool,
}

#[derive(Default)]
struct InputCopy {
    value: Option<Value>,
    conic: Option<ConicData>,
    arc: Option<ArcData>,
    locus: Option<LocusData>,
    record: OutputRecord,
}

#[derive(Default)]
struct OutputRecord {
    list: Option<Vec<expr::Slot>>,
    function: Option<Box<expr::Entry>>,
    vertices: Option<Vec<Option<(f64, f64)>>>,
}

impl OutputRecord {
    fn copy(local: &Construction, output: Id) -> Self {
        let list = (local.kind(output) == Kind::List)
            .then(|| expr::portable_tool_list(local, output))
            .flatten();
        let function = expr::portable_tool_function(local, output).map(Box::new);
        let vertices = matches!(local.kind(output), Kind::Polygon | Kind::PolyLine)
            .then(|| local.vertices(output).collect());
        Self {
            list,
            function,
            vertices,
        }
    }
}

impl Construction {
    pub(crate) fn run_tool(&mut self, tool: &Arc<Tool>, inputs: &[Id]) -> Result<Vec<Id>, String> {
        let layer = self.drawing_layers().max().unwrap_or(0);
        let (local, local_inputs, outputs) = self.build_tool_construction(tool, inputs)?;
        self.reserve_tool_lines(local.tool_lines)?;
        let signature = self.store_list(inputs).map_err(|error| error.to_string())?;
        let key = self.tool_instances.next;
        self.tool_instances.next = key.checked_add(1).ok_or("too many tool calls")?;
        let specs: Vec<_> = outputs.iter().map(|&id| local.kind(id)).collect();
        let records = outputs
            .iter()
            .map(|&id| OutputRecord::copy(&local, id))
            .collect();
        let mut instance = Instance {
            tool: tool.clone(),
            inputs: inputs.into(),
            local,
            local_inputs,
            outputs,
            published: Vec::new(),
            records,
            epoch: self.tool_instances.epoch,
            computation: 0,
            looks: Vec::new(),
            defined: true,
        };
        let initial = self
            .tool_instances
            .last(tool.uid)
            .map(|instance| instance.looks.clone());
        instance.copy_looks();
        let values = instance.looks.clone();
        self.tool_instances.computed(key, &mut instance);
        self.tool_instances.by_id.insert(key, instance);
        let mut published = Vec::with_capacity(specs.len());
        for (index, kind) in specs.into_iter().enumerate() {
            let label = format!("\0tool{}", self.len());
            let output = u32::try_from(index).expect("bounded tool output");
            let id = self
                .add(
                    &label,
                    Def::ToolOutput {
                        kind,
                        inputs: signature,
                        invocation: key,
                        output,
                    },
                )
                .map_err(|error| error.to_string())?;
            self.tool_instances.by_output.insert(id, key);
            let mut style = self.drawing_style(id);
            style.layer = layer;
            self.set_drawing_style(id, style);
            let look = &tool.outputs[index].look;
            let previous = initial
                .as_ref()
                .and_then(|values| values.get(index).copied())
                .unwrap_or_else(|| saved_look(look));
            let snapshot = if tool.copy_captions && self.value(id).is_defined() {
                values[index]
            } else {
                previous
            };
            self.copy_tool_look(id, snapshot, look.space);
            published.push(id);
        }
        self.tool_instances
            .by_id
            .get_mut(&key)
            .expect("a new tool instance")
            .published
            .clone_from(&published);
        Ok(published)
    }

    fn build_tool_construction(
        &self,
        tool: &Arc<Tool>,
        inputs: &[Id],
    ) -> Result<(Self, Vec<Id>, Vec<Id>), String> {
        let mut local = Self::new();
        local.tools = self.tools.clone();
        local.tool_scope = self.tool_scope.clone();
        local.set_file_labels(true);
        local.locus_view = self.locus_view;
        local.view_state = self.view_state;
        local.set_second_view(self.second_view());
        let mut copied = Vec::with_capacity(inputs.len());
        let mut ports = Vec::with_capacity(inputs.len());
        for &input in inputs {
            let slot = local.copy_tool_input(self, input)?;
            ports.push(slot);
            let index = copied.len();
            let id = converted(&mut local, tool.inputs[index].test, slot)?;
            let label = self.label(input);
            let name = self.name_in_tool(input).unwrap_or(label);
            if !name.starts_with('\0') {
                local.tool_instances.input_names.insert(id, name.to_owned());
            }
            copied.push(id);
        }
        let outputs = expand(&mut local, tool, &copied)?;
        // `AlgoMacro` computes every algorithm of the tool again.
        local.restore_locus_drivers();
        Ok((local, ports, outputs))
    }

    fn copy_tool_input(&mut self, source: &Self, id: Id) -> Result<Id, String> {
        let label = format!("\0tp{}", self.len());
        let kind = source.kind(id);
        let value = source.stored_value(id);
        if let Some(def) = scalar_input(kind, value) {
            let initial = match def {
                Def::Angle(n) if !n.is_finite() => Def::Angle(0.0),
                Def::Number(n) if !n.is_finite() => Def::Number(0.0),
                def => def,
            };
            let id = self
                .add(&label, initial)
                .map_err(|error| error.to_string())?;
            self.values[id.index()] = self.store_point_coordinates(id.index(), value);
            self.defs[id.index()] = def;
            return Ok(id);
        }
        if matches!(kind, Kind::Polygon | Kind::PolyLine) && value.is_defined() {
            let mut points = Vec::new();
            for point in source.vertices(id).take(super::MAX_BODY_LINES + 1) {
                if points.len() >= super::MAX_BODY_LINES {
                    return Err("the tool input has too many vertices".into());
                }
                let (x, y) = point.unwrap_or((f64::NAN, f64::NAN));
                let label = format!("\0tp{}", self.len());
                let point = self
                    .add(&label, Def::FreePoint { x: 0.0, y: 0.0 })
                    .map_err(|error| error.to_string())?;
                self.values[point.index()] =
                    self.store_point_coordinates(point.index(), Value::Point { x, y });
                points.push(point);
            }
            return self
                .add_with_list(&format!("\0tp{}", self.len()), &points, |list| {
                    Def::Polygon(if kind == Kind::Polygon {
                        PolygonDef::Polygon(list)
                    } else {
                        PolygonDef::PolyLine(list)
                    })
                })
                .map_err(|error| error.to_string());
        }
        if kind == Kind::ImplicitCurve {
            let coefficients = source
                .implicit_coefficients(id)
                .unwrap_or_default()
                .to_vec();
            return self
                .add_implicit_coefficients(&label, coefficients)
                .map_err(|error| error.to_string());
        }
        if matches!(kind, Kind::Function | Kind::FunctionNVar) {
            use crate::kernel::text::ValueTemplate;
            if let Some((body, variables)) = source
                .template_value_string(id, ValueTemplate::Xml)
                .zip(source.function_variable(id))
            {
                let body = body.replace('[', "(").replace(']', ")");
                if kind == Kind::FunctionNVar {
                    let variables: Vec<_> = variables.split(',').map(str::trim).collect();
                    return crate::expr::define_system_function(self, &label, &body, &variables);
                }
                return crate::expr::define_function(self, &label, &body, variables);
            }
        }
        if let Some(definition) = self.tool_input_source(source, id, kind) {
            let checkpoint = self.checkpoint();
            if let Ok(Some(copy)) = crate::script::define_after_label(self, &label, &definition) {
                if self.kind(copy) == kind {
                    return Ok(copy);
                }
            }
            self.discard_since(checkpoint);
        }

        self.add_input_copy(
            &label,
            kind,
            value,
            InputCopy {
                conic: source.conic_fields(id),
                arc: source.arc(id),
                locus: source.locus(id).cloned(),
                record: OutputRecord::copy(source, id),
                ..InputCopy::default()
            },
        )
    }

    /// One constant-size carrier for a private presentation construction.
    /// No source expression, list, tool body or parent is imported.
    pub(crate) fn add_geometry_snapshot(
        &mut self,
        label: &str,
        kind: Kind,
        value: Value,
        conic: Option<ConicData>,
    ) -> Result<Id, String> {
        debug_assert!(matches!(kind, Kind::Line | Kind::Circle | Kind::Conic));
        self.add_input_copy(
            label,
            kind,
            value,
            InputCopy {
                conic,
                ..InputCopy::default()
            },
        )
    }

    fn add_input_copy(
        &mut self,
        label: &str,
        kind: Kind,
        value: Value,
        mut data: InputCopy,
    ) -> Result<Id, String> {
        let inputs = self.store_list(&[]).map_err(|error| error.to_string())?;
        let copy = self
            .add(
                label,
                Def::ToolOutput {
                    kind,
                    inputs,
                    invocation: COPIED_INPUT,
                    output: 0,
                },
            )
            .map_err(|error| error.to_string())?;
        self.values[copy.index()] = value;
        data.value = Some(value);
        self.tool_instances.copies.insert(copy, data);
        Ok(copy)
    }

    fn tool_input_source(&self, source: &Self, id: Id, kind: Kind) -> Option<String> {
        use crate::kernel::text::ValueTemplate;
        match kind {
            Kind::Text | Kind::List => source.object_literal(id, false),
            Kind::Curve => {
                let Value::Curve { start, end } = source.value(id) else {
                    return None;
                };
                let pair = source.template_value_string(id, ValueTemplate::Xml)?;
                let pair = pair.strip_prefix('(')?.strip_suffix(')')?;
                let parameter = source.curve_parameter(id)?;
                Some(format!("Curve({pair}, {parameter}, {start}, {end})"))
            }
            _ => None,
        }
    }

    pub(in crate::kernel) fn tool_output_value(
        &self,
        invocation: u32,
        output: u32,
    ) -> Option<Value> {
        let instance = self.tool_instances.by_id.get(&invocation)?;
        instance.defined.then(|| {
            instance
                .local
                .stored_value(instance.outputs[output as usize])
        })
    }

    pub(crate) fn tool_source(&self, id: Id) -> Option<(&Self, Id)> {
        let Def::ToolOutput {
            invocation, output, ..
        } = *self.defs.get(id.index())?
        else {
            return None;
        };
        let instance = self.tool_instances.by_id.get(&invocation)?;
        instance
            .defined
            .then(|| (&instance.local, instance.outputs[output as usize]))
    }

    pub(crate) fn copy_conic_part_for_tool(&mut self, id: Id) {
        if let Some(copy) = self.tool_instances.copies.get_mut(&id) {
            copy.arc = copy.arc.map(ArcData::conditional_copy);
        }
    }

    pub(in crate::kernel) fn copied_conic(&self, id: Id) -> Option<ConicData> {
        self.tool_instances.copies.get(&id)?.conic
    }

    pub(in crate::kernel) fn copied_arc(&self, id: Id) -> Option<ArcData> {
        self.tool_instances.copies.get(&id)?.arc
    }

    pub(crate) fn copied_locus(&self, id: Id) -> Option<&LocusData> {
        self.tool_instances.copies.get(&id)?.locus.as_ref()
    }

    pub(in crate::kernel) fn begin_tool_update(&mut self) -> u64 {
        self.tool_instances.epoch += 1;
        self.tool_instances.epoch
    }

    pub(in crate::kernel) fn update_tool_output(
        &mut self,
        id: Id,
        invocation: u32,
        output: u32,
        epoch: u64,
    ) {
        if let Some(copy) = self.tool_instances.copies.get(&id) {
            self.values[id.index()] = copy.value.unwrap_or(Value::Undefined);
            return;
        }
        let Some(mut instance) = self.tool_instances.by_id.remove(&invocation) else {
            return;
        };
        let recompute = instance.epoch != epoch;
        if recompute {
            let deadline = expr::deadline_from(expr::work_done());
            instance.defined =
                expr::with_work_deadline(deadline, || self.refresh_tool_instance(&mut instance));
            if instance.defined {
                for (record, &output) in instance.records.iter_mut().zip(&instance.outputs) {
                    *record = OutputRecord::copy(&instance.local, output);
                }
                instance.copy_looks();
                self.tool_instances.computed(invocation, &mut instance);
            }
            instance.epoch = epoch;
        }
        let output = output as usize;
        let value = if instance.defined {
            instance.local.stored_value(instance.outputs[output])
        } else {
            Value::Undefined
        };
        self.values[id.index()] = self.store_point_coordinates(id.index(), value);

        if instance.tool.copy_captions && value.is_defined() {
            let look = &instance.tool.outputs[output].look;
            let snapshot = instance.looks[output];
            self.copy_tool_look(id, snapshot, look.space);
        }
        self.tool_instances.by_id.insert(invocation, instance);
    }

    fn refresh_tool_instance(&mut self, instance: &mut Instance) -> bool {
        if instance
            .inputs
            .iter()
            .zip(&instance.local_inputs)
            .all(|(&from, &to)| {
                self.kind(from) == instance.local.kind(to)
                    && scalar_input(self.kind(from), self.stored_value(from)).is_some()
            })
        {
            let local = &mut instance.local;
            let mut dirty = std::mem::take(&mut local.dirty);
            dirty.fit(local.len());
            for (&from, &to) in instance.inputs.iter().zip(&instance.local_inputs) {
                let value = self.stored_value(from);
                let def = scalar_input(self.kind(from), value).expect("a scalar tool input");
                local.defs[to.index()] = def;
                local.values[to.index()] = local.store_point_coordinates(to.index(), value);
                for child in local.children(to) {
                    dirty.insert(local.evaluation_rank(child));
                }
            }
            if local.view_state != self.view_state || local.locus_view != self.locus_view {
                local.view_state = self.view_state;
                local.locus_view = self.locus_view;
                for &id in &local.view_readers {
                    dirty.insert(local.evaluation_rank(Id(id)));
                }
            }
            local.last_update_requires_replay = false;
            local.propagate_dirty(dirty, 0);
            self.last_update_requires_replay |= local.last_update_requires_replay;
            return true;
        }

        let Ok((mut local, ports, outputs)) =
            self.build_tool_construction(&instance.tool, &instance.inputs)
        else {
            return false;
        };
        for (&old, &new) in instance.outputs.iter().zip(&outputs) {
            if let Some(state) = instance
                .local
                .path_state(old)
                .and_then(|state| local.follow_path_from(new, state))
            {
                let _ = local.restore_path_state(new, state);
            }
        }
        instance.local = local;
        instance.local_inputs = ports;
        instance.outputs = outputs;
        true
    }

    pub(in crate::kernel) fn discard_tool_instances_since(&mut self, len: usize) {
        let discarded = self.tool_instances.by_output.split_off(&Id(len));
        for (_, invocation) in discarded {
            let removed = self
                .tool_instances
                .by_id
                .get(&invocation)
                .is_some_and(|instance| instance.published.iter().all(|id| id.index() >= len));
            if removed {
                self.tool_instances.remove(invocation);
            }
        }
        self.tool_instances.copies.split_off(&Id(len));
        self.tool_instances.input_names.split_off(&Id(len));
        self.tool_instances.replaced_conditions.split_off(&Id(len));
    }

    pub(in crate::kernel) fn replace_tool_instance(&mut self, new: Id, old: Id) {
        if let Some(key) = self.tool_instances.by_output.remove(&old) {
            self.tool_instances.remove(key);
        }
        if let Some(key) = self.tool_instances.by_output.remove(&new) {
            self.tool_instances.by_output.insert(old, key);
            let instance = self
                .tool_instances
                .by_id
                .get_mut(&key)
                .expect("a staged tool");
            if let Some(output) = instance.published.iter_mut().find(|id| **id == new) {
                *output = old;
            }
        }
    }

    pub(in crate::kernel) fn move_tool_point(
        &mut self,
        id: Id,
        invocation: u32,
        output: u32,
        x: f64,
        y: f64,
    ) -> Result<usize, Error> {
        let Some(mut instance) = self.tool_instances.by_id.remove(&invocation) else {
            return Err(Error::UnknownObject);
        };
        let local = instance.outputs[output as usize];
        let result =
            if instance.local.path_state(local).is_some() && instance.local.is_movable(local) {
                instance.local.move_point(local, x, y)
            } else {
                Err(Error::NotFree(self.label(id).to_owned()))
            };
        if let Ok(changes) = result {
            for (record, &output) in instance.records.iter_mut().zip(&instance.outputs) {
                *record = OutputRecord::copy(&instance.local, output);
            }
            let mut dirty = std::mem::take(&mut self.dirty);
            dirty.fit(self.len());
            for (&host, &local) in instance.published.iter().zip(&instance.outputs) {
                let value = instance.local.stored_value(local);
                self.values[host.index()] = self.store_point_coordinates(host.index(), value);
                for child in self.children(host) {
                    dirty.insert(self.evaluation_rank(child));
                }
            }
            self.tool_instances.by_id.insert(invocation, instance);
            Ok(changes + self.propagate_dirty(dirty, 0))
        } else {
            self.tool_instances.by_id.insert(invocation, instance);
            result
        }
    }

    fn tool_record(&self, id: Id) -> Option<&OutputRecord> {
        let Def::ToolOutput {
            invocation, output, ..
        } = *self.defs.get(id.index())?
        else {
            return None;
        };
        if invocation == COPIED_INPUT {
            return Some(&self.tool_instances.copies.get(&id)?.record);
        }
        let instance = self.tool_instances.by_id.get(&invocation)?;
        instance.defined.then(|| &instance.records[output as usize])
    }

    pub(crate) fn tool_list_slots(&self, id: Id) -> Option<&[expr::Slot]> {
        self.tool_record(id)?.list.as_deref()
    }

    pub(crate) fn tool_vertices(&self, id: Id) -> Option<&[Option<(f64, f64)>]> {
        self.tool_record(id)?.vertices.as_deref()
    }

    pub(crate) fn tool_function_entry(&self, id: Id) -> Option<&expr::Entry> {
        self.tool_record(id)?.function.as_deref()
    }

    pub(in crate::kernel) fn tool_reads_view(&self, def: Def) -> bool {
        let Def::ToolOutput { invocation, .. } = def else {
            return false;
        };
        self.tool_instances
            .by_id
            .get(&invocation)
            .is_some_and(|instance| {
                !instance.local.view_readers.is_empty() || instance.local.has_loci()
            })
    }

    fn copied_tool_look(&self, local: Id, look: &OutputLook) -> [Option<f64>; 5] {
        let sampled = self.tool_look_values(look);
        let mut values = std::array::from_fn(|i| sampled.get(i).and_then(|v| v.parse().ok()));
        if let Some(nested) = self.tool_looks.get(&local) {
            for (value, inherited) in values.iter_mut().zip(nested.snapshot) {
                *value = inherited.or(*value);
            }
        }
        values
    }
}

impl Instance {
    fn copy_looks(&mut self) {
        self.looks.clear();
        self.looks.extend(
            self.outputs
                .iter()
                .zip(&self.tool.outputs)
                .map(|(&id, output)| self.local.copied_tool_look(id, &output.look)),
        );
    }
}

impl Instances {
    fn last(&self, tool: u32) -> Option<&Instance> {
        let (_, key) = self.latest.get(&tool)?.last()?;
        self.by_id.get(key)
    }

    fn computed(&mut self, key: u32, instance: &mut Instance) {
        let order = self.latest.entry(instance.tool.uid).or_default();
        order.remove(&(instance.computation, key));
        self.computation += 1;
        instance.computation = self.computation;
        order.insert((instance.computation, key));
    }

    fn remove(&mut self, key: u32) {
        if let Some(instance) = self.by_id.remove(&key) {
            let uid = instance.tool.uid;
            if let Some(order) = self.latest.get_mut(&uid) {
                order.remove(&(instance.computation, key));
                if order.is_empty() {
                    self.latest.remove(&uid);
                }
            }
        }
    }
}

impl RunLook {
    pub(super) fn copied(snapshot: [Option<f64>; 5], space: u8) -> Self {
        Self {
            space,
            snapshot,
            edited_condition: false,
            edited_color: false,
        }
    }
}

fn saved_look(look: &OutputLook) -> [Option<f64>; 5] {
    std::array::from_fn(|i| look.initial.get(i)?.parse().ok())
}

fn scalar_input(kind: Kind, value: Value) -> Option<Def> {
    let n = match value {
        Value::Number(n) => n,
        _ => f64::NAN,
    };
    Some(match kind {
        Kind::Point => match value {
            Value::Point { x, y } => Def::FreePoint { x, y },
            _ => Def::FreePoint { x: 0.0, y: 0.0 },
        },
        Kind::Number => Def::Number(n),
        Kind::Angle => Def::Angle(n),
        Kind::Boolean => Def::Boolean(value == Value::Bool(true)),
        _ => return None,
    })
}
