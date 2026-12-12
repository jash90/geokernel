// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoParseToNumberOrFunction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The objects a parsed text names become inputs of the command that
//! parses it (`updateReferences`), so that it follows them.

use super::strings::parse_nested;
use crate::expr::parse::{parse_argument, Parser};
use crate::expr::Node;
use crate::kernel::Kind;

/// Reads the objects named in the text of `ParseToNumber(text)`: a string
/// literal or the current content of a text object. A text that names
/// other objects later is read when the definition is parsed again (a
/// reload); the value itself is parsed at every update.
pub(super) fn read_references(p: &mut Parser<'_>, args: &[u32]) {
    let &[arg] = args else { return };
    // A text that parses a text naming itself would read itself without
    // end; as with its value, only so many levels are followed.
    let depth = READ_NESTING.with(std::cell::Cell::get);
    if depth >= MAX_READ_NESTING {
        return;
    }
    READ_NESTING.with(|n| n.set(depth + 1));
    read_named(p, arg);
    READ_NESTING.with(|n| n.set(depth));
}

/// How deep the texts of nested `ParseToNumber` calls are read for their
/// references (the same bound as their values, `MAX_PARSE_NESTING`).
const MAX_READ_NESTING: u32 = 8;

thread_local! {
    static READ_NESTING: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn read_named(p: &mut Parser<'_>, arg: u32) {
    let text = match p.nodes[arg as usize] {
        Node::Text => p.literal_text(arg).map(str::to_owned),
        Node::Obj(id) if p.kind(id) == Kind::Text => p.construction().text(id).map(str::to_owned),
        _ => None,
    };
    // a text that names itself is read only so deep
    let parse = |text: String| parse_nested(|| parse_argument(p.construction(), &text).ok());
    let Some(parsed) = text.and_then(parse) else {
        return;
    };
    for id in parsed.parents {
        p.read(id, true);
    }
}

#[cfg(test)]
mod tests {
    use crate::kernel::{Construction, Value};
    use crate::script::load;

    #[test]
    fn a_parsed_number_follows_the_objects_its_text_names() {
        let mut c = load(
            "a = 2\nt = UnicodeToLetter(97) + \" + 1\"\nn = ParseToNumber(t)\n\
             m = ParseToNumber(\"7 + a\")\nu = ParseToNumber(\"/\")\nv = ParseToNumber(\"7\")",
        )
        .unwrap();
        let value = |c: &Construction, name: &str| c.value(c.id(name).unwrap());
        assert_eq!(value(&c, "n"), Value::Number(3.0));
        assert_eq!(value(&c, "m"), Value::Number(9.0));
        assert_eq!(value(&c, "u"), Value::Undefined);
        assert_eq!(value(&c, "v"), Value::Number(7.0));
        c.set_number(c.id("a").unwrap(), 5.0).unwrap();
        assert_eq!(value(&c, "n"), Value::Number(6.0));
        assert_eq!(value(&c, "m"), Value::Number(12.0));
    }
}
