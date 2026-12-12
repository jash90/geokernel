//! Office equations from the HTML clipboard (`GlobalKeyDispatcherD.tryPasteEquation`).

use geo_app_core::workbench::Workbench;
use quick_xml::{events::Event, Reader, XmlVersion};

const MAX_XML_BYTES: usize = 64 * 1024;
const MAX_DEPTH: usize = 48;

#[cfg(windows)]
pub(crate) fn paste(wb: &mut Workbench) -> bool {
    let Some(xml) = arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get().html())
        .ok()
        .and_then(|html| office_document(&html))
        .and_then(windows_xsl::transform)
    else {
        return false;
    };
    paste_mathml(wb, &xml)
}

fn office_document(html: &str) -> Option<String> {
    let equation = ["m:oMathPara", "m:oMath"].into_iter().find_map(|name| {
        let start = html
            .match_indices(&format!("<{name}"))
            .find_map(|(at, tag)| {
                html[at + tag.len()..]
                    .starts_with(['>', ' ', '\r', '\n', '\t'])
                    .then_some(at)
            })?;
        let end = format!("</{name}>");
        let end = start + html[start..].find(&end)? + end.len();
        html.get(start..end)
            .filter(|equation| equation.len() <= MAX_XML_BYTES)
    })?;
    // Office HTML can put formatting tags around an equation's bare runs.
    let mut plain = String::new();
    for piece in equation.split_inclusive('>') {
        if let Some((text, tag)) = piece.split_once('<') {
            plain.push_str(text);
            let name = tag
                .trim_start_matches('/')
                .split([' ', '\t', '\r', '\n', '>'])
                .next()?;
            if matches!(name, "i" | "span") {
                continue;
            }
            plain.push('<');
            plain.push_str(tag);
        } else {
            plain.push_str(piece);
        }
    }
    let mut runs = plain.split("<m:r>");
    let mut xml = format!(
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:body><w:p>{}",
        runs.next()?,
    );
    for run in runs {
        let (body, after) = run.split_once("</m:r>")?;
        xml.push_str("<m:r>");
        if body.contains('<') {
            xml.push_str(body);
        } else {
            xml.push_str("<m:t>");
            xml.push_str(body);
            xml.push_str("</m:t>");
        }
        xml.push_str("</m:r>");
        xml.push_str(after);
    }
    xml.push_str("</w:p></w:body></w:document>");
    Some(xml)
}

#[derive(Default)]
struct Math {
    tag: Vec<u8>,
    text: String,
    children: Vec<Math>,
    open: Option<String>,
    close: Option<String>,
    separators: Option<String>,
}

fn read_math(xml: &str) -> Option<Math> {
    if xml.len() > MAX_XML_BYTES {
        return None;
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut stack = Vec::<Math>::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(event) if stack.len() < MAX_DEPTH => {
                let mut node = Math {
                    tag: event.local_name().as_ref().into(),
                    ..Math::default()
                };
                for attribute in event.attributes() {
                    let attribute = attribute.ok()?;
                    let target = match attribute.key.local_name().as_ref() {
                        "open" => &mut node.open,
                        "close" => &mut node.close,
                        "separators" => &mut node.separators,
                        _ => continue,
                    };
                    *target = Some(
                        attribute
                            .normalized_value(XmlVersion::Implicit1_0)
                            .ok()?
                            .into(),
                    );
                }
                stack.push(node);
            }
            Event::End(_) => {
                let node = stack.pop()?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else if node.tag == b"math" {
                    return Some(node);
                } else {
                    return None;
                }
            }
            Event::Text(text) => {
                if let Some(node) = stack.last_mut() {
                    node.text
                        .push_str(&text.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(reference) => {
                let node = stack.last_mut()?;
                if let Some(ch) = reference.resolve_char_ref().ok()? {
                    node.text.push(ch);
                } else {
                    node.text
                        .push_str(quick_xml::escape::resolve_predefined_entity(&reference)?);
                }
            }
            Event::Decl(_) | Event::Comment(_) => {}
            _ => return None,
        }
    }
}

impl Math {
    fn operator(&self) -> Option<&str> {
        match (self.tag.as_slice(), self.children.as_slice()) {
            (b"mo", []) => Some(self.text.trim()),
            (b"mrow" | b"mstyle", [node]) => node.operator(),
            _ => None,
        }
    }

    fn algebra_row(&self) -> Option<String> {
        let mut input = self.children.iter().peekable();
        let mut parts = Vec::new();
        while let Some(node) = input.next() {
            let bounded = matches!(node.tag.as_slice(), b"munderover" | b"msubsup");
            let term = match (bounded, node.children.as_slice()) {
                (true, [base, lower, upper]) => match base.operator() {
                    Some(operator @ ("∑" | "∫")) => {
                        // MathMLParser closes the operator after the next block.
                        let min = lower.render(false)?;
                        let max = upper.render(false)?;
                        let body = input.next()?.render(false)?;
                        match operator {
                            "∑" => {
                                let (index, start) = min.split_once('=')?;
                                format!("Sum({body}, {}, {}, {max})", index.trim(), start.trim())
                            }
                            _ => {
                                if input.peek().is_some_and(|node| {
                                    node.tag == b"mi" && matches!(node.text.trim(), "dx" | "ⅆx")
                                }) {
                                    input.next();
                                }
                                format!("Integral({body}, {min}, {max})")
                            }
                        }
                    }
                    _ => node.render(false)?,
                },
                _ => node.render(false)?,
            };
            if !term.is_empty() {
                parts.push(term);
            }
        }
        Some(parts.join(" "))
    }

    fn render(&self, tex: bool) -> Option<String> {
        if matches!(
            self.tag.as_slice(),
            b"annotation" | b"annotation-xml" | b"mspace"
        ) {
            return Some(String::new());
        }
        if !tex && matches!(self.tag.as_slice(), b"math" | b"mrow" | b"mstyle" | b"mtd") {
            return self.algebra_row();
        }
        let children: Vec<String> = self
            .children
            .iter()
            .map(|node| node.render(tex))
            .collect::<Option<_>>()?;
        let parts = children.as_slice();
        let join = || children.join(" ");
        let text = self.text.trim();
        Some(match (self.tag.as_slice(), parts, tex) {
            (b"math" | b"mrow" | b"mstyle" | b"mtd", _, _) => join(),
            (b"semantics", [math, ..], _) => math.clone(),
            (b"mn" | b"mi" | b"mo", [], _) => match text {
                "\u{2061}" | "\u{2063}" => String::new(),
                "\u{2062}" | "×" | "⋅" if !tex => "*".into(),
                "−" => "-".into(),
                "÷" if !tex => "/".into(),
                _ => text.into(),
            },
            (b"msup", [base, power], true) => format!("{{{base}}}^{{{power}}}"),
            (b"msup", [base, power], false) => format!("({base})^({power})"),
            (b"msub", [base, index], _) => format!("{base}_{{{index}}}"),
            (b"msubsup", [base, index, power], true) => format!("{base}_{{{index}}}^{{{power}}}"),
            (b"msubsup", [base, index, power], false) => format!("({base}_{{{index}}})^({power})"),
            (b"mfrac", [numerator, denominator], true) => {
                format!("\\frac{{{numerator}}}{{{denominator}}}")
            }
            (b"mfrac", [numerator, denominator], false) => format!("({numerator})/({denominator})"),
            (b"msqrt", _, true) => format!("\\sqrt{{{}}}", join()),
            (b"msqrt", _, false) => format!("sqrt({})", join()),
            (b"mroot", [base, index], true) => format!("\\sqrt[{index}]{{{base}}}"),
            (b"mroot", [base, index], false) => format!("nroot({base}, {index})"),
            (b"mfenced", _, false)
                if self.open.as_deref() == Some("|") && self.close.as_deref() == Some("|") =>
            {
                format!("abs({})", join())
            }
            (b"mfenced", _, _) => {
                let open = self.open.as_deref().unwrap_or("(");
                let close = self.close.as_deref().unwrap_or(")");
                let mut separators = self
                    .separators
                    .as_deref()
                    .unwrap_or(",")
                    .chars()
                    .filter(|ch| !ch.is_whitespace());
                let mut last = None;
                let mut body = open.to_owned();
                for (i, part) in children.iter().enumerate() {
                    if i != 0 {
                        last = separators.next().or(last);
                        body.extend(last);
                    }
                    body.push_str(part);
                }
                body.push_str(close);
                body
            }
            (b"mtr", _, false) => format!("{{{}}}", children.join(", ")),
            (b"mtable", _, false) => format!("{{{}}}", children.join(", ")),
            (b"mtr", _, true) => children.join(" & "),
            (b"mtable", _, true) => format!(
                "\\begin{{matrix}}{}\\end{{matrix}}",
                children.join(" \\\\ ")
            ),
            (b"munder", [base, index], true) => format!("{base}_{{{index}}}"),
            (b"munder", [base, _], false) => base.clone(),
            (b"mover", [base, index], true) => format!("\\overset{{{index}}}{{{base}}}"),
            (b"munderover", [base, under, over], true) => format!("{base}_{{{under}}}^{{{over}}}"),
            (b"mtext", [], true) => format!("\\text{{{}}}", text.replace(['{', '}'], "")),
            (_, _, true) if !parts.is_empty() => join(),
            _ => return None,
        })
    }
}

fn paste_mathml(wb: &mut Workbench, xml: &str) -> bool {
    let Some(math) = read_math(xml) else {
        return false;
    };
    if let Some(algebra) = math
        .render(false)
        .filter(|source| !source.trim().is_empty())
    {
        if wb.run_input_line(&algebra).is_ok() {
            return true;
        }
    }
    math.render(true)
        .filter(|source| !source.trim().is_empty())
        .is_some_and(|latex| {
            let text = geo_kernel::script::text::literal(&latex);
            wb.run_line(&format!("LaTeX({text})")).is_ok()
        })
}

#[cfg(windows)]
mod windows_xsl;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_html_wraps_bare_runs_and_keeps_xml_runs() {
        let xml = office_document("<html><m:oMathPara><m:oMath><m:r><i>1</i></m:r><m:r><m:t>2</m:t></m:r></m:oMath></m:oMathPara></html>").unwrap();
        assert!(xml.contains("<m:r><m:t>1</m:t></m:r><m:r><m:t>2</m:t></m:r>"));
        assert!(office_document("<m:oMath><m:r>missing end").is_none());
    }

    #[test]
    fn pasting_mathml_adds_an_expression_that_survives_reopen() {
        let mut wb = Workbench::default();
        let xml = "<mml:math xmlns:mml=\"http://www.w3.org/1998/Math/MathML\"><mml:mfrac><mml:msup><mml:mn>3</mml:mn><mml:mn>2</mml:mn></mml:msup><mml:mn>2</mml:mn></mml:mfrac></mml:math>";
        assert!(paste_mathml(&mut wb, xml));
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "equation.ggb")
            .unwrap();
        for wb in [wb, reopened] {
            let c = wb.construction();
            assert!(wb
                .object_ids()
                .any(|id| c.value(id) == geo_kernel::Value::Number(4.5)));
        }
    }

    #[test]
    fn pasting_office_nary_operators_evaluates_their_mathml() {
        let sum = "<math><mrow><munderover><mo>&#x2211;</mo>+                   <mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mn>3</mn></munderover>+                   <msup><mi>k</mi><mn>2</mn></msup></mrow></math>";
        let integral = "<math><mstyle><msubsup><mrow><mo>∫</mo></mrow>+                        <mn>0</mn><mn>2</mn></msubsup>+                        <mfrac><mi>x</mi><mn>2</mn></mfrac><mi>dx</mi></mstyle></math>";
        let mut wb = Workbench::default();
        assert!(paste_mathml(&mut wb, sum));
        assert!(paste_mathml(&mut wb, integral));
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "office-operators.ggb")
            .unwrap();
        assert_eq!(reopened.file_import_losses(), (0, 0));
        for wb in [wb, reopened] {
            let c = wb.construction();
            let values: Vec<_> = wb.object_ids().map(|id| c.value(id)).collect();
            assert_eq!(
                values,
                [
                    geo_kernel::Value::Number(14.0),
                    geo_kernel::Value::Number(1.0)
                ]
            );
        }
    }
}
