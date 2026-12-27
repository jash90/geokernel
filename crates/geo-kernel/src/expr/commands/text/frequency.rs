// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/CmdFrequencyTable.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/statistics/AlgoFrequencyTable.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{format_number, format_number_with_template, rounding, Ctx, Node, Ty, MAX_TEXT_BYTES};
use crate::algo::charts::{BarLabel, FrequencySource};
use crate::expr::commands::list::FrequencyLabel;
use crate::kernel::text::TextRounding;

pub(super) fn valid_types(args: &[Ty]) -> bool {
    use Ty::{Bool, List, Num};
    matches!(
        args,
        [List(_) | Num(_)]
            | [Bool, List(_)]
            | [List(_), List(_) | Num(_)]
            | [Bool, List(_), List(_) | Num(_)]
            | [List(_), List(_), Bool]
            | [List(_), List(_), Bool, Num(_)]
            | [Bool, List(_), List(_), Bool]
            | [Bool, List(_), List(_), Bool, Num(_)]
    )
}

struct Rows {
    body: String,
    rounding: Option<TextRounding>,
    intervals: bool,
    latex: bool,
    escape: bool,
}

impl Rows {
    fn number(&self, x: f64) -> String {
        match self.rounding {
            Some(rounding) if x != std::f64::consts::PI => {
                rounding::number(x, self.latex, rounding)
            }
            _ => format_number_with_template(x, self.latex),
        }
    }

    fn interval(&mut self, a: f64, b: f64, last: bool) {
        self.intervals = true;
        self.body.push_str(&self.number(a));
        self.body.push_str(if last {
            r"\text{ \leq x \leq }"
        } else {
            r"\text{ \leq x < }"
        });
        self.body.push_str(&self.number(b));
    }

    fn count(&mut self, height: f64) -> Option<()> {
        self.body.push('&');
        self.body.push_str(&self.number(height));
        self.body.push_str(r"\\ ");
        (self.body.len() <= MAX_TEXT_BYTES).then_some(())
    }

    fn finish(self, heading: &str) -> Option<String> {
        let first = if self.intervals { "Interval" } else { "Value" };
        let mut table = format!(r"\begin{{array}}{{c|c}}{first}&\text{{{heading}}} \\\hline ");
        let end = r"\end{array}";
        if table.len() + self.body.len() + end.len() > MAX_TEXT_BYTES {
            return None;
        }
        table.push_str(&self.body);
        table.push_str(end);
        Some(if self.escape {
            super::format::escape_percent(table)
        } else {
            table
        })
    }
}

pub(super) fn evaluate<const M: bool>(
    ctx: &Ctx<'_, M>,
    first: u32,
    args: &[u32],
) -> Option<String> {
    let initial = ctx.e.frequency_template == Some(crate::expr::FrequencyTemplate::Initial);
    // Text applied directly to an unlabelled table passes down its
    // own number template. GeoText still escapes percent signs.
    let embedded_text = matches!(
        ctx.node(ctx.e.root),
        Node::TextCmd(super::TextOp::Display, ..)
    );
    let escape = !initial && ctx.text_latex_override != Some(false);
    let mut rows = Rows {
        body: String::new(),
        rounding: ctx.text_rounding,
        intervals: false,
        latex: escape && (!embedded_text || ctx.text_latex()),
        escape,
    };
    if let &[arg] = args {
        if matches!(ctx.e.tys[arg as usize], Ty::Num(_)) {
            let Node::Obj(id) = ctx.node(arg) else {
                return None;
            };
            let chart = ctx.c.chart(id)?;
            let source = chart.frequency.as_ref()?;
            let heading = match source {
                FrequencySource::Histogram(histogram) => {
                    let bins = histogram.rows();
                    let n = bins.len();
                    if !ctx.lists?.charge(n as u64) {
                        return None;
                    }
                    for (i, (left, right, height)) in bins.enumerate() {
                        rows.interval(left, right, i + 1 == n);
                        rows.count(height)?;
                    }
                    if histogram.density() {
                        "Frequency"
                    } else {
                        "Count"
                    }
                }
                FrequencySource::Bars(labels) => {
                    if !ctx.lists?.charge(labels.len() as u64) {
                        return None;
                    }
                    for (label, height) in labels {
                        match label {
                            BarLabel::Number(value) => rows.body.push_str(&format_number(*value)),
                            BarLabel::Angle(value) => {
                                rows.body.push_str(&super::format_angle_in(*value, None))
                            }
                            BarLabel::Text(text) => {
                                ctx.bounded_text(text.as_str().len())?;
                                rows.body.push_str(text.as_str());
                            }
                        }
                        rows.count(*height)?;
                    }
                    "Count"
                }
            };
            return rows.finish(heading);
        }
    }
    let relative = ctx.frequency_rows(first, args.len() as u32, |label, count| {
        match label {
            FrequencyLabel::Number(v) => rows.body.push_str(&rows.number(v)),
            FrequencyLabel::Text(s) => {
                ctx.bounded_text(s.len())?;
                rows.body.push_str(&String::from_utf16(s).ok()?);
            }
            FrequencyLabel::Interval(a, b, last) => rows.interval(a, b, last),
        }
        rows.count(count)
    })?;
    rows.finish(if relative {
        "Relative Frequency"
    } else {
        "Frequency"
    })
}
