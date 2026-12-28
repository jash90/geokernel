//! Hostile input: archives that lie about their sizes, decompression bombs,
//! documents with too many items, and a great many lines that the kernel
//! rejects or whose saved values disagree. Each case is an error or a result
//! within a time bound, never a panic and never an unbounded allocation.
//! Where work must grow linearly with the input, the test counts allocations
//! (a counting global allocator, installed only in this test binary, counts
//! those of the test's own thread) instead of timing it.

use geo_import::archive::{MAX_XML_BYTES, MAX_ZIP_ENTRIES};
use geo_import::xml::MAX_ITEMS;
use geo_import::{import, ImportError};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io::Write;
use std::time::{Duration, Instant};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn note() {
    // `try_with`: the thread-local storage may be gone while a thread exits.
    if ON.try_with(Cell::get).unwrap_or(false) {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
    }
}

// SAFETY: every method forwards to `System` with the same arguments; the
// counters are plain thread-local cells without destructors, so touching
// them cannot allocate or recurse.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The result of `f` and the allocations it makes on this thread.
fn allocations<T>(f: impl FnOnce() -> T) -> (T, u64) {
    COUNT.with(|c| c.set(0));
    ON.with(|o| o.set(true));
    let out = f();
    ON.with(|o| o.set(false));
    (out, COUNT.with(Cell::get))
}

const BOUND: Duration = Duration::from_secs(30);

/// The wall-clock bound of the 50,000-item import. A debug build takes about
/// 17 s on a developer machine and 34 to 47 s on loaded hosted macOS and
/// Windows runners (CI runs of 2026-11-23); an importer whose work grew
/// quadratically would take minutes at this size.
const IMPORT_BOUND: Duration = Duration::from_secs(120);

const SMALL: &str = "<geogebra><construction><element type=\"point\" label=\"A\">\
                     <coords x=\"1\" y=\"2\" z=\"1\"/></element></construction></geogebra>";

fn zip_with(entries: &[(&str, &[u8])], method: zip::CompressionMethod) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        let options = zip::write::SimpleFileOptions::default().compression_method(method);
        for (name, data) in entries {
            w.start_file(*name, options).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    out
}

/// Overwrites the little-endian `u32` at `field` bytes after every header
/// that starts with `signature`.
fn patch_u32(bytes: &mut [u8], signature: [u8; 4], field: usize, value: u32) {
    let mut n = 0;
    for i in 0..bytes.len().saturating_sub(field + 4) {
        if bytes[i..i + 4] == signature {
            bytes[i + field..i + field + 4].copy_from_slice(&value.to_le_bytes());
            n += 1;
        }
    }
    assert!(n > 0);
}

const LOCAL: [u8; 4] = *b"PK\x03\x04";
const CENTRAL: [u8; 4] = *b"PK\x01\x02";

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed())
}

#[test]
fn a_deflate_bomb_stops_at_the_declared_size() {
    // 8 MiB of zeros deflates to a few KiB; the headers claim 1 KiB.
    let zeros = vec![b' '; 8 << 20];
    let mut zip = zip_with(
        &[("geogebra.xml", &zeros)],
        zip::CompressionMethod::Deflated,
    );
    assert!(zip.len() < 100_000, "the archive is small: {}", zip.len());
    patch_u32(&mut zip, LOCAL, 22, 1024);
    patch_u32(&mut zip, CENTRAL, 24, 1024);
    let (r, took) = timed(|| import(&zip));
    assert!(
        matches!(&r, Err(ImportError::Zip(m)) if m.contains("larger")),
        "{r:?}"
    );
    assert!(took < BOUND);
}

#[test]
fn a_declared_size_over_the_limit_is_refused_without_unpacking() {
    let mut zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Deflated,
    );
    patch_u32(&mut zip, CENTRAL, 24, (MAX_XML_BYTES + 1) as u32);
    let (r, took) = timed(|| import(&zip));
    assert_eq!(r, Err(ImportError::TooLarge));
    assert!(took < Duration::from_secs(1));
}

#[test]
fn sizes_that_lie_the_other_way_are_errors() {
    let mut zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Deflated,
    );
    // Claims more than the data holds.
    patch_u32(&mut zip, CENTRAL, 24, SMALL.len() as u32 + 100);
    assert!(matches!(import(&zip), Err(ImportError::Zip(_))));
    // A compressed size that runs past the end of the file.
    let mut zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Stored,
    );
    patch_u32(&mut zip, CENTRAL, 20, 1 << 30);
    assert!(matches!(import(&zip), Err(ImportError::Zip(_))));
}

#[test]
fn a_zip_with_too_many_entries_is_refused() {
    let names: Vec<String> = (0..=MAX_ZIP_ENTRIES).map(|i| format!("f{i}")).collect();
    let mut entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
    entries.push(("geogebra.xml", SMALL.as_bytes()));
    let zip = zip_with(&entries, zip::CompressionMethod::Stored);
    let (r, took) = timed(|| import(&zip));
    assert!(matches!(r, Err(ImportError::TooManyEntries(n)) if n == MAX_ZIP_ENTRIES + 2));
    assert!(took < BOUND);
    // Exactly the limit is fine (the construction is the last entry).
    let mut entries: Vec<(&str, &[u8])> = names
        .iter()
        .take(MAX_ZIP_ENTRIES - 1)
        .map(|n| (n.as_str(), &b""[..]))
        .collect();
    entries.push(("geogebra.xml", SMALL.as_bytes()));
    assert_eq!(entries.len(), MAX_ZIP_ENTRIES);
    let zip = zip_with(&entries, zip::CompressionMethod::Stored);
    assert_eq!(import(&zip).unwrap().script, ["A = (1, 2)"]);
}

#[test]
fn damaged_archives_are_errors() {
    let zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Deflated,
    );
    assert_eq!(import(&zip).unwrap().script, ["A = (1, 2)"]);
    // Every truncation and every single flipped byte: an error or an import,
    // never a panic.
    for len in 0..zip.len() {
        let _ = import(&zip[..len]);
    }
    for i in 0..zip.len() {
        let mut copy = zip.clone();
        copy[i] ^= 0xFF;
        let _ = import(&copy);
    }
    // A bad checksum is caught.
    let mut copy = zip.clone();
    patch_u32(&mut copy, CENTRAL, 16, 0x1234_5678);
    assert!(matches!(import(&copy), Err(ImportError::Zip(m)) if m.contains("checksum")));
    // A method the reader does not know.
    let mut copy = zip.clone();
    for i in 0..copy.len() - 12 {
        if copy[i..i + 4] == CENTRAL {
            copy[i + 10] = 12;
        }
    }
    assert!(matches!(import(&copy), Err(ImportError::Zip(m)) if m.contains("method")));
    // An archive without the construction.
    let other = zip_with(
        &[("other.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Stored,
    );
    assert_eq!(import(&other), Err(ImportError::MissingXml));
}

#[test]
fn xml_at_and_over_the_size_limit() {
    let mut big = vec![b' '; MAX_XML_BYTES as usize + 1];
    let head = b"<geogebra><construction/></geogebra>";
    big[..head.len()].copy_from_slice(head);
    let (r, took) = timed(|| import(&big[..MAX_XML_BYTES as usize]));
    assert!(r.unwrap().script.is_empty());
    assert!(took < BOUND, "{took:?}");
    assert_eq!(import(&big), Err(ImportError::TooLarge));
}

fn points(n: usize) -> String {
    let mut s = String::from("<geogebra><construction>");
    for i in 0..n {
        s.push_str(&format!(
            "<element type=\"point\" label=\"P{i}\"><coords x=\"{i}\" y=\"1\" z=\"1\"/></element>"
        ));
    }
    s.push_str("</construction></geogebra>");
    s
}

#[test]
fn more_items_than_the_limit_are_refused() {
    let (r, took) = timed(|| import(points(MAX_ITEMS + 1).as_bytes()));
    assert_eq!(r, Err(ImportError::TooManyItems));
    assert!(took < BOUND, "{took:?}");
}

#[test]
fn tens_of_thousands_of_items_are_imported_in_bounded_time() {
    let xml = points(50_000);
    let (r, took) = timed(|| import(xml.as_bytes()));
    assert_eq!(r.unwrap().script.len(), 50_000);
    assert!(took < IMPORT_BOUND, "{took:?}");
}

/// The bytes of text an import result holds.
fn held(r: &geo_import::Imported) -> usize {
    r.script.iter().map(String::len).sum::<usize>()
        + r.skipped
            .iter()
            .map(|s| s.label.len() + s.kind.len() + s.reason.len())
            .sum::<usize>()
        + r.hidden.iter().map(String::len).sum::<usize>()
        + r.notes.iter().map(String::len).sum::<usize>()
        + r.mismatched
            .iter()
            .map(|m| m.label.len() + m.saved.len() + m.computed.len())
            .sum::<usize>()
}

fn outputs(n: usize) -> String {
    let mut s = String::from("<output");
    for i in 0..n {
        s.push_str(&format!(" a{i}=\"o{i}\""));
    }
    s.push_str("/>");
    s
}

const AB: &str = "<element type=\"point\" label=\"A\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
                  <element type=\"point\" label=\"B\"><coords x=\"4\" y=\"0\" z=\"1\"/></element>";

fn wrap(body: &str) -> String {
    format!("<geogebra><construction>{AB}{body}</construction></geogebra>")
}

#[test]
fn a_wide_command_with_a_huge_argument_holds_memory_in_proportion_to_the_input() {
    use geo_import::xml::{MAX_ARGUMENTS, MAX_ATTRIBUTE_BYTES};
    // One argument that is not a label, as long as an attribute may be, and
    // as many output labels as a command may list.
    let arg = "1+".repeat(MAX_ATTRIBUTE_BYTES / 2);
    assert_eq!(arg.len(), MAX_ATTRIBUTE_BYTES);
    for name in ["Line", "Intersect"] {
        let input = format!("<input a0=\"{arg}\" a1=\"B\"/>");
        let xml = wrap(&format!(
            "<command name=\"{name}\">{input}{}</command>",
            outputs(MAX_ARGUMENTS)
        ));
        let (r, took) = timed(|| import(xml.as_bytes()).unwrap());
        assert_eq!(r.skipped.len(), MAX_ARGUMENTS, "{name}");
        assert!(
            held(&r) < 2 * xml.len(),
            "{name}: {} of {}",
            held(&r),
            xml.len()
        );
        assert!(took < BOUND, "{name}: {took:?}");
    }
    // One output over the limit, and one attribute over the limit, are errors.
    let xml = wrap(&format!(
        "<command name=\"Line\"><input a0=\"A\" a1=\"B\"/>{}</command>",
        outputs(MAX_ARGUMENTS + 1)
    ));
    assert!(matches!(
        import(xml.as_bytes()),
        Err(ImportError::TooManyArguments(_))
    ));
    let xml = wrap(&format!(
        "<element type=\"point\" label=\"{}\"/>",
        "x".repeat(MAX_ATTRIBUTE_BYTES + 1)
    ));
    assert_eq!(import(xml.as_bytes()), Err(ImportError::AttributeTooLong));
}

#[test]
fn saved_polygon_region_parameters_share_the_attribute_limit() {
    let padded = " ".repeat(geo_import::xml::MAX_ATTRIBUTE_BYTES);
    let xml = wrap(&format!(
        r#"<element type="point" label="P"><coords x="0" y="0" z="1"
        geokernelRegion="1 2 0.25 0.25{padded}"/></element>"#
    ));
    assert_eq!(import(xml.as_bytes()), Err(ImportError::AttributeTooLong));
}

#[test]
fn many_inputs_and_many_outputs_of_a_single_command() {
    // 10000 label arguments, 10000 outputs; the kernel has no such command,
    // so every output is skipped with one short reason.
    let mut input = String::from("<input");
    for _ in 0..10_000 {
        input.push_str(&format!(" a{}=\"A\"", input.matches(" a").count()));
    }
    input.push_str("/>");
    let xml = wrap(&format!(
        "<command name=\"Frob\">{input}{}</command>",
        outputs(10_000)
    ));
    let (r, took) = timed(|| import(xml.as_bytes()).unwrap());
    assert_eq!(r.skipped.len(), 10_000);
    // each skipped output keeps its label, its kind and one short reason
    assert!(held(&r) < 8 * xml.len(), "{} of {}", held(&r), xml.len());
    assert!(took < BOUND, "{took:?}");
}

#[test]
fn outputs_count_toward_the_item_limit() {
    // 25 commands of 10000 outputs are 250000 outputs: over MAX_ITEMS.
    let mut body = String::new();
    for k in 0..25 {
        let out: String = (0..10_000).map(|i| format!(" a{i}=\"o{k}_{i}\"")).collect();
        body.push_str(&format!(
            "<command name=\"Frob\"><input a0=\"A\"/><output{out}/></command>"
        ));
    }
    assert_eq!(
        import(wrap(&body).as_bytes()),
        Err(ImportError::TooManyItems)
    );
}

#[test]
fn an_element_with_a_million_attributes_is_read_in_linear_time() {
    // The label is the last attribute; a duplicate check on every attribute
    // would be quadratic.
    let mut attrs = String::new();
    for i in 0..300_000 {
        attrs.push_str(&format!(" k{i}=\"v\""));
    }
    let xml = wrap(&format!("<element type=\"vector\"{attrs} label=\"v\"/>"));
    let (r, took) = timed(|| import(xml.as_bytes()).unwrap());
    assert_eq!(r.skipped.len(), 1);
    assert!(took < BOUND, "{took:?}");
}

#[test]
fn deep_nesting_is_refused_at_once() {
    // A saved file nests five levels. Wrappers around a tag would otherwise
    // be read as if they were not there, a million deep.
    let depth = 200_000;
    let xml = format!(
        "<geogebra><construction>{}{}</construction></geogebra>",
        "<a>".repeat(depth),
        "</a>".repeat(depth)
    );
    let (r, took) = timed(|| import(xml.as_bytes()));
    assert_eq!(r.unwrap_err(), geo_import::ImportError::TooDeep);
    assert!(took < BOUND, "{took:?}");
    // The limit itself is read.
    let nested = |levels: usize| {
        format!(
            "<geogebra><construction>{}<element type=\"point\" label=\"A\">\
             <coords x=\"1\" y=\"2\" z=\"1\"/></element>{}</construction></geogebra>",
            "<a>".repeat(levels),
            "</a>".repeat(levels)
        )
    };
    let limit = geo_import::xml::MAX_DEPTH;
    // The root, the construction and the element take three levels.
    assert_eq!(
        import(nested(limit - 3).as_bytes()).unwrap().script.len(),
        1
    );
    assert_eq!(
        import(nested(limit - 2).as_bytes()).unwrap_err(),
        geo_import::ImportError::TooDeep
    );
}

#[test]
fn the_style_expressions_of_a_document_share_one_budget() {
    use geo_import::convert::StyleExpressions;
    let c = geo_kernel::script::load("a = 2").unwrap();
    // Each evaluation is charged, and the budget is for all of them.
    let mut expressions = StyleExpressions::with_budget(1_000);
    let mut accepted = 0;
    while expressions.number(&c, "a + 1").is_ok() {
        accepted += 1;
        assert!(accepted < 1_000, "the budget never runs out");
    }
    assert!(accepted > 1);
    assert!(expressions.work() >= 1_000);
    let reason = expressions.number(&c, "a + 1").unwrap_err();
    assert!(reason.contains("evaluation budget"), "{reason}");
    // The same holds for the channels of a dynamic colour.
    let colour = geo_import::export::DynamicColor {
        red: "a".into(),
        green: "a / 2".into(),
        blue: "1 - a".into(),
        alpha: None,
        space: 0,
    };
    assert!(expressions.dynamic_color(&c, &colour).is_err());
    assert!(StyleExpressions::default()
        .dynamic_color(&c, &colour)
        .is_ok());
    // A style command has to fit an individual evaluation as well.
    assert!(StyleExpressions::default()
        .number(&c, "Sum(Sequence(k, k, 1, 1000000))")
        .is_err());
    // An expression without a value right now is still arithmetic.
    assert!(StyleExpressions::default().number(&c, "sqrt(-a)").is_ok());
}

#[test]
fn point_presentation_shares_the_document_expression_budget() {
    use geo_import::convert::StyleExpressions;
    let construction = geo_kernel::script::load("A = (1, 2)\nL = {1, 2}\nLength = 7").unwrap();
    let anchor = "(x(A) + 1, y(A))";
    let increment = "Length[L]";
    let budget = (anchor.len() + increment.len()) as u64;
    let mut expressions = StyleExpressions::with_budget(budget);
    assert!(expressions.point(&construction, anchor).is_ok());
    assert_eq!(
        expressions
            .point_increment(&construction, increment)
            .unwrap(),
        (increment.to_owned(), vec![construction.id("L").unwrap()])
    );
    assert_eq!(expressions.work(), budget);
    assert!(expressions.point(&construction, anchor).is_err());
    assert!(expressions
        .point_increment(&construction, increment)
        .is_err());
    let mut expressions = StyleExpressions::default();
    assert!(expressions.point(&construction, "(unknown, 1)").is_err());
    let combined = "Length[L] + Sum[L]";
    assert_eq!(
        expressions
            .point_increment(&construction, combined)
            .unwrap(),
        (combined.to_owned(), vec![construction.id("L").unwrap()])
    );
}

#[test]
fn weighted_steps_charge_each_frequency_and_both_class_boundaries() {
    use geo_import::convert::StyleExpressions;
    let c = geo_kernel::script::load("L = Sequence(1, 256)\nF = Sequence(1, 255)").unwrap();
    for (source, allowance, reads) in [
        ("Product[L, L]", 300, 512),
        ("Sum[L, L]", 300, 512),
        ("Product[L, F]", 600, 765),
        ("Sum[L, F]", 600, 765),
    ] {
        let bytes = source.len() as u64;
        let mut limited = StyleExpressions::with_budget(bytes + allowance);
        let reason = limited.point_increment(&c, source).unwrap_err();
        assert!(reason.contains("evaluation budget"), "{source}: {reason}");
        let mut full = StyleExpressions::default();
        full.point_increment(&c, source).unwrap();
        assert!(full.work() >= bytes + reads, "{source}");
        let mut exact = StyleExpressions::with_budget(full.work());
        exact.point_increment(&c, source).unwrap();
    }
}

#[test]
fn point_list_increments_charge_list_evaluation_to_the_style_budget() {
    use geo_import::convert::StyleExpressions;
    let c = geo_kernel::script::load("L = Sequence(1, 256)\nB = {true, false}\nn = 2").unwrap();
    let length = "Length[L] + n";
    let sum = "Sum[L]";
    let mut measured = StyleExpressions::default();
    assert!(measured.point_increment(&c, length).is_ok());
    let before_sum = measured.work();
    assert!(measured.point_increment(&c, sum).is_ok());
    assert!(measured.work() >= before_sum + sum.len() as u64 + 256);

    let mut limited = StyleExpressions::with_budget(before_sum + sum.len() as u64 + 128);
    assert!(limited.point_increment(&c, length).is_ok());
    let reason = limited.point_increment(&c, sum).unwrap_err();
    assert!(reason.contains("evaluation budget"), "{reason}");

    let mut exact = StyleExpressions::with_budget(measured.work());
    assert!(exact.point_increment(&c, length).is_ok());
    assert!(exact.point_increment(&c, sum).is_ok());
    assert!(exact.number(&c, "n").is_err());

    // A frequency operand may read the same list again. Both scans
    // must fit the shared style allowance, without expanding frequencies.
    let weighted = "Mean[L, L]";
    let mut short = StyleExpressions::with_budget(weighted.len() as u64 + 256);
    assert!(short
        .point_increment(&c, weighted)
        .unwrap_err()
        .contains("evaluation budget"));
    let mut full = StyleExpressions::default();
    let (source, lists) = full.point_increment(&c, weighted).unwrap();
    assert_eq!(source, weighted);
    assert_eq!(lists, [c.id("L").unwrap()]);
    assert!(full.work() >= weighted.len() as u64 + 512);

    let mut expressions = StyleExpressions::default();
    assert!(expressions.number(&c, length).is_ok());
    assert!(expressions.number(&c, sum).is_ok());
    for (inline, result) in [
        ("Sum[Sequence(1, 256)]", 32896.0),
        ("Length[{1, 2}] + 1", 3.0),
    ] {
        let (saved, inputs) = expressions.point_increment(&c, inline).unwrap();
        assert_eq!(saved, inline);
        assert!(inputs.is_empty());
        assert_eq!(
            geo_kernel::expr::point_increment_value(&c, &saved),
            Some(result)
        );
    }
    // A boolean list counts its true values. It cannot provide two
    // weights for all 256 elements of L.
    let (source, lists) = expressions.point_increment(&c, "Sum[B]").unwrap();
    assert_eq!(lists, [c.id("B").unwrap()]);
    assert_eq!(
        geo_kernel::expr::point_increment_value(&c, &source),
        Some(1.0)
    );
    let mut tiny = StyleExpressions::with_budget("Sum[B]".len() as u64 + 1);
    assert!(tiny
        .point_increment(&c, "Sum[B]")
        .unwrap_err()
        .contains("evaluation budget"));
    // CmdSum chooses TextFold for all texts. The XML reader stores
    // NaN for the result. A text and a number have no common fold.
    for source in [r#"Sum[{"a", "b"}]"#, r#"Product[{"a","b"}]"#] {
        let (step, inputs) = expressions.point_increment(&c, source).unwrap();
        assert_eq!(step, "NaN");
        assert!(inputs.is_empty());
        assert!(geo_kernel::expr::point_increment_value(&c, &step)
            .unwrap()
            .is_nan());
    }
    // Mismatched frequency counts produce a live undefined
    // value. Both list references survive XML export.
    let (saved, inputs) = expressions.point_increment(&c, "Sum[L, B]").unwrap();
    assert_eq!(saved, "Sum[L, B]");
    assert_eq!(inputs, [c.id("L").unwrap(), c.id("B").unwrap()]);
    assert!(geo_kernel::expr::point_increment_value(&c, &saved)
        .unwrap()
        .is_nan());
    for unsupported in [
        "Sum[{\"a\", 1}]",
        "Product[{\"a\", 1}]",
        "Sum[Sequence(k, k, 1, 1000000)]",
        "If(L == L, Length[L], n)",
        "If(true, Length[L], SetValue(n, 7))",
    ] {
        assert!(
            expressions.point_increment(&c, unsupported).is_err(),
            "{unsupported}"
        );
    }
    assert_eq!(c.arithmetic_value("n"), Some(2.0));
}

#[test]
fn point_list_increment_sum_with_shadow_requires_explicit_command_brackets() {
    use geo_import::convert::StyleExpressions;

    let c = geo_kernel::script::load("L = Sequence(1, 256)\nE = {}\nB = {true, false}\nSum = 7")
        .unwrap();
    let mut expressions = StyleExpressions::default();
    let sum = "Sum[L]";
    assert_eq!(
        expressions.point_increment(&c, sum).unwrap(),
        (sum.to_owned(), vec![c.id("L").unwrap()])
    );
    assert!(expressions.work() >= sum.len() as u64 + 256);
    assert_eq!(
        expressions.point_increment(&c, "Sum[E]").unwrap(),
        ("Sum[E]".to_owned(), vec![c.id("E").unwrap()])
    );
    // Pinned GeoGebra reads these as commands even with Sum = 7.
    for (source, label, expected) in [("Sum[L, 2]", "L", 3.0), ("Sum[B]", "B", 1.0)] {
        let (saved, inputs) = expressions.point_increment(&c, source).unwrap();
        assert_eq!(saved, source);
        assert_eq!(inputs, [c.id(label).unwrap()]);
        assert_eq!(
            geo_kernel::expr::point_increment_value(&c, &saved),
            Some(expected)
        );
    }
    assert_eq!(
        expressions.point_increment(&c, "Sum(L)").unwrap(),
        ("NaN".to_owned(), Vec::new())
    );
    let (saved, inputs) = expressions.point_increment(&c, "Sum[L, B]").unwrap();
    assert_eq!(saved, "Sum[L, B]");
    assert_eq!(inputs, [c.id("L").unwrap(), c.id("B").unwrap()]);
    assert!(geo_kernel::expr::point_increment_value(&c, &saved)
        .unwrap()
        .is_nan());
    for unsupported in ["Sum [L]", "Sum[Sum]"] {
        assert!(
            expressions.point_increment(&c, unsupported).is_err(),
            "{unsupported}"
        );
    }

    let mut limited = StyleExpressions::with_budget(sum.len() as u64 + 128);
    let reason = limited.point_increment(&c, sum).unwrap_err();
    assert!(reason.contains("evaluation budget"), "{reason}");
}

#[test]
fn shadowed_point_list_length_arithmetic_spends_the_style_budget() {
    use geo_import::convert::StyleExpressions;

    let c = geo_kernel::script::load("L = {1, 2}\nLength = 7").unwrap();
    let length = "Length[L]";
    let arithmetic = "-(Length[L] + 1)";
    let mut measured = StyleExpressions::default();
    let parsed = measured.point_increment(&c, arithmetic).unwrap();
    assert_eq!(parsed, (arithmetic.to_owned(), vec![c.id("L").unwrap()]));
    assert!(measured.work() > arithmetic.len() as u64);

    let mut limited = StyleExpressions::with_budget((length.len() + arithmetic.len()) as u64);
    assert!(limited.point_increment(&c, length).is_ok());
    let reason = limited.point_increment(&c, arithmetic).unwrap_err();
    assert!(reason.contains("evaluation budget"), "{reason}");

    let mut exact = StyleExpressions::with_budget(length.len() as u64 + measured.work());
    assert!(exact.point_increment(&c, length).is_ok());
    assert_eq!(exact.point_increment(&c, arithmetic).unwrap(), parsed);
    assert!(exact.point_increment(&c, length).is_err());

    let mut expressions = StyleExpressions::default();
    for src in ["Length(L) + 1", "Length(L)"] {
        assert_eq!(
            expressions.point_increment(&c, src).unwrap(),
            ("NaN".to_owned(), Vec::new()),
            "{src}"
        );
    }
    assert!(expressions.point_increment(&c, "Length [L] + 1").is_err());
    assert!(expressions.number(&c, "Length[L] + 1").is_err());
    assert!(c.arithmetic_value("Length(L) + 1").is_none());
}

#[test]
fn nested_chart_image_tags_count_toward_the_item_limit() {
    let chart = |count| {
        let tags = r#"<tag key="barImage" barNumber="1" value="tile.png"/>"#.repeat(count);
        format!(
            r#"<geogebra><construction><element type="piechart" label="pie"><tags>{tags}</tags></element></construction></geogebra>"#
        )
    };
    assert!(geo_import::xml::parse(&chart(MAX_ITEMS - 2)).is_ok());
    assert!(matches!(
        geo_import::xml::parse(&chart(MAX_ITEMS - 1)),
        Err(ImportError::TooManyItems)
    ));
}

#[test]
fn rejected_lines_are_not_rescanned() {
    // Every refused line costs the work of that line only: 12000 refusals
    // must create nothing and keep the construction as it was, which is what
    // makes the work linear (there is no rebuild any more).
    let mut body = String::new();
    for i in 0..12_000 {
        body.push_str(&format!(
            "<command name=\"Frobnicate\"><input a0=\"A\" a1=\"B\"/><output a0=\"M{i}\"/></command>"
        ));
    }
    let (r, took) = timed(|| import(wrap(&body).as_bytes()).unwrap());
    assert_eq!(r.skipped.len(), 12_000);
    assert_eq!(r.script.len(), 2);
    assert!(took < BOUND, "{took:?}");
}

#[test]
fn thousands_of_mismatching_values_stay_in_the_script() {
    let mut body = String::new();
    for i in 0..12_000 {
        body.push_str(&format!(
            "<command name=\"Midpoint\"><input a0=\"A\" a1=\"B\"/><output a0=\"M{i}\"/></command>\
             <element type=\"point\" label=\"M{i}\"><coords x=\"9\" y=\"9\" z=\"1\"/></element>"
        ));
    }
    let (r, took) = timed(|| import(wrap(&body).as_bytes()).unwrap());
    assert_eq!(r.mismatched.len(), 12_000);
    assert_eq!(r.script.len(), 12_002);
    assert!(took < BOUND, "{took:?}");
}

/// A file with `n` triangles on the same three points.
fn polygons(n: usize) -> String {
    let mut body = String::from(
        "<element type=\"point\" label=\"C\"><coords x=\"0\" y=\"3\" z=\"1\"/></element>",
    );
    for i in 0..n {
        // the sides of a triangle are named after the opposite vertex
        body.push_str(&format!(
            "<command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/>\
             <output a0=\"p{i}\"/></command>"
        ));
    }
    wrap(&body)
}

#[test]
fn twenty_thousand_polygons() {
    // The work of importing polygons grows linearly with their number: twice
    // the polygons, about twice the allocations. Every triangle names three
    // sides (`a_{n}`, `b_{n}`, `c_{n}`), so a label search that starts over
    // for each new object instead of at `Construction::label_hint`, or any
    // rescan of the construction per line, makes it quadratic, and the
    // label search allocates each candidate it tries. Allocations do not
    // depend on the speed of the machine, unlike the time bound this
    // replaces. The quadratic term already dominates at a few thousand
    // polygons, so the ratio is taken there, where a regression fails within
    // about a minute (the quadratic import of 4000 polygons is slow, not the
    // check). Then the full size must still import, under two guards that
    // are generous on purpose so no machine trips them: at most 1000
    // allocations a polygon (about 100 today), and done within ten minutes,
    // which catches a hang or quadratic work that does not allocate.
    let (half, a) = allocations(|| import(polygons(2_000).as_bytes()).unwrap());
    let (full, b) = allocations(|| import(polygons(4_000).as_bytes()).unwrap());
    assert_eq!(half.script.len(), 2_003);
    assert_eq!(full.script.len(), 4_003);
    let ratio = b as f64 / a as f64;
    assert!(
        ratio < 2.5,
        "2000 polygons: {a} allocations, 4000: {b} (ratio {ratio:.2}, linear is 2)"
    );
    const N: usize = 20_000;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let xml = polygons(N);
        let _ = tx.send(allocations(|| import(xml.as_bytes()).unwrap().script.len()));
    });
    let (lines, n) = rx
        .recv_timeout(Duration::from_secs(600))
        .unwrap_or_else(|e| panic!("{N} polygons: no import within ten minutes ({e})"));
    assert_eq!(lines, N + 3);
    assert!(
        n <= 1000 * N as u64,
        "{N} polygons: {n} allocations, over 1000 a polygon"
    );
}

/// An archive with a comment, built by hand around a stored entry.
fn with_comment(comment: &[u8]) -> Vec<u8> {
    let mut zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Stored,
    );
    let n = zip.len();
    // the comment length is the last two bytes of the 22-byte end record
    zip[n - 2..].copy_from_slice(&(comment.len() as u16).to_le_bytes());
    zip.extend_from_slice(comment);
    zip
}

#[test]
fn archives_with_comments_and_fake_end_records() {
    assert_eq!(
        import(&with_comment(b"hello")).unwrap().script,
        ["A = (1, 2)"]
    );
    // a fake end-of-central-directory signature inside the comment
    let mut fake = b"xx".to_vec();
    fake.extend_from_slice(b"PK\x05\x06");
    fake.extend_from_slice(&[0u8; 30]);
    assert_eq!(import(&with_comment(&fake)).unwrap().script, ["A = (1, 2)"]);
    // a comment as long as a comment may be
    let long = vec![b'x'; 0xFFFF];
    assert_eq!(import(&with_comment(&long)).unwrap().script, ["A = (1, 2)"]);
}

// A small archive that uses ZIP64 for the entry and optionally the directory.
fn zip64(method: zip::CompressionMethod, directory: bool, size: Option<u64>) -> Vec<u8> {
    let mut zip = zip_with(&[("geogebra.xml", SMALL.as_bytes())], method);
    let legacy_end = zip.len() - 22;
    let central = u32::from_le_bytes(zip[legacy_end + 16..legacy_end + 20].try_into().unwrap());
    let mut footer = zip.split_off(legacy_end);
    let mut fields = Vec::new();
    fields.extend_from_slice(&1u16.to_le_bytes()); // ZIP64 extra field
    fields.extend_from_slice(&24u16.to_le_bytes());
    for (field, replacement) in [(24, size), (20, None), (42, None)] {
        let start = central as usize + field;
        let original = u32::from_le_bytes(zip[start..start + 4].try_into().unwrap());
        zip[start..start + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        fields.extend_from_slice(&replacement.unwrap_or(original as u64).to_le_bytes());
    }
    let extra_len = central as usize + 30;
    zip[extra_len..extra_len + 2].copy_from_slice(&(fields.len() as u16).to_le_bytes());
    zip.extend_from_slice(&fields);
    let end = zip.len() as u64;
    let central_size = end - central as u64;
    if directory {
        zip.extend_from_slice(b"PK\x06\x06");
        zip.extend_from_slice(&44u64.to_le_bytes());
        zip.extend_from_slice(&[45, 0, 45, 0]); // ZIP version 4.5
        zip.extend_from_slice(&[0; 8]); // disk numbers
        for field in [1, 1, central_size, central as u64] {
            zip.extend_from_slice(&field.to_le_bytes());
        }
        zip.extend_from_slice(b"PK\x06\x07");
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&end.to_le_bytes());
        zip.extend_from_slice(&1u32.to_le_bytes());
        footer[8..20].fill(0xff);
    } else {
        footer[12..16].copy_from_slice(&(central_size as u32).to_le_bytes());
    }
    zip.extend_from_slice(&footer);
    zip
}

#[test]
fn zip64_documents_within_the_import_limits_open() {
    for method in [
        zip::CompressionMethod::Stored,
        zip::CompressionMethod::Deflated,
    ] {
        for directory in [false, true] {
            let bytes = zip64(method, directory, None);
            assert_eq!(import(&bytes).unwrap().script, ["A = (1, 2)"]);
        }
    }
}

#[test]
fn zip64_does_not_bypass_the_import_limits() {
    let bytes = zip64(
        zip::CompressionMethod::Deflated,
        true,
        Some(MAX_XML_BYTES + 1),
    );
    assert!(matches!(import(&bytes), Err(ImportError::TooLarge)));

    let mut bytes = zip64(zip::CompressionMethod::Stored, true, None);
    let end = bytes.len() - 22 - 20 - 56;
    let count = (MAX_ZIP_ENTRIES + 1) as u64;
    for field in [24, 32] {
        bytes[end + field..end + field + 8].copy_from_slice(&count.to_le_bytes());
    }
    assert!(matches!(
        import(&bytes),
        Err(ImportError::TooManyEntries(n)) if n == MAX_ZIP_ENTRIES + 1
    ));
}

#[test]
fn zip64_markers_without_extended_fields_are_refused() {
    let zip = zip_with(
        &[("geogebra.xml", SMALL.as_bytes())],
        zip::CompressionMethod::Stored,
    );
    for field in [20, 24, 42] {
        let mut copy = zip.clone();
        patch_u32(&mut copy, CENTRAL, field, 0xFFFF_FFFF);
        assert!(
            matches!(import(&copy), Err(ImportError::Zip(m)) if m.contains("zip64")),
            "field {field}"
        );
    }
    // entry count and directory offset markers of the end record
    let mut copy = zip.clone();
    let n = copy.len();
    copy[n - 12..n - 8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    assert!(matches!(import(&copy), Err(ImportError::Zip(m)) if m.contains("zip64")));
}

#[test]
fn mixed_list_steps_keep_the_numeric_type_of_the_selected_element() {
    use geo_kernel::{expr::point_increment_value, script::load};
    // A GeoPoint with incrementY read by the pinned Desktop XML loader.
    // These are the three live samples, before the next XML read.
    let mut c = load("n = 2\nA = (0,0)\nL = {n, \"a\", 3}\nR = {1, (n, 2), 3}\nB = {n, true, 3}\nT = {\"a\", n, 3}\nF = {n, x^2, 3}\nS = {true, n > 1, false}\nK = {1,2,3}").unwrap();
    let cases: &[(&str, [f64; 3])] = &[
        ("Length(L)", [3.0, 3.0, 3.0]),
        ("Mean(L)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Max(L)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Length(R)", [3.0, 3.0, 3.0]),
        ("Sum(R)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Sum(R,1)", [f64::NAN; 3]),
        ("Sum(F,1)", [f64::NAN; 3]),
        ("Product(R)", [f64::NAN; 3]),
        ("Product(F)", [f64::NAN; 3]),
        ("Sum(If(n>1,K,L))", [6., f64::NAN, 6.]),
        ("Sum(If(n>1,K,L))+1", [7., f64::NAN, 7.]),
        ("Sum(If(n>1,K,L),1)", [1., 1., 1.]),
        ("Product(If(n>1,K,R))", [6., f64::NAN, 6.]),
        ("Length(B)", [3.0, 3.0, 3.0]),
        ("Sum(B)", [6.0, 5.0, 7.0]),
        ("Mean(B)", [2.0, 1.6666666666666667, 2.3333333333333335]),
        ("Length(T)", [3.0, 3.0, 3.0]),
        ("Length(F)", [3.0, 3.0, 3.0]),
        ("Sum(F)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Length(S)", [3.0, 3.0, 3.0]),
        ("Sum(S)", [2.0, 1.0, 2.0]),
        (
            "Mean(S)",
            [0.6666666666666666, 0.3333333333333333, 0.6666666666666666],
        ),
        ("Element(L,n)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Element(T,n)", [2.0, f64::NAN, 3.0]),
        ("Element(B,n)", [1.0, 1.0, 3.0]),
        ("Element(R,n)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Element(F,n)", [f64::NAN, f64::NAN, f64::NAN]),
        ("Element(S,n)", [1.0, 1.0, 0.0]),
        ("If(n>1,Length(L),Sum(K))", [3.0, 6.0, 3.0]),
        ("Sum(Take(L,1,1))", [2.0, 1.0, 3.0]),
        ("Sum(First(B,n))", [3.0, 1.0, 7.0]),
        ("Length(Unique(R))", [3.0, 3.0, 3.0]),
        ("Sum(If(n>1,K,B))", [6.0, 5.0, 6.0]),
        ("Product(B)", [6.0, 3.0, 9.0]),
    ];
    let mut expressions = geo_import::convert::StyleExpressions::default();
    let mut failures = Vec::new();
    let mut sources = Vec::new();
    for &(src, expected) in cases {
        match expressions.point_increment(&c, src) {
            Ok((saved, ids)) => {
                if matches!(
                    src,
                    "Sum(R)"
                        | "Sum(F)"
                        | "Sum(R,1)"
                        | "Sum(F,1)"
                        | "Product(R)"
                        | "Product(F)"
                        | "Element(L,n)"
                        | "Element(R,n)"
                        | "Element(F,n)"
                ) {
                    assert_eq!(saved, "NaN", "{src}");
                    assert!(ids.is_empty());
                } else {
                    assert_ne!(saved, "NaN", "{src}");
                    assert!(!ids.is_empty(), "{src}");
                }
                sources.push((saved, expected))
            }
            Err(err) => failures.push(format!("n=2 {src} import: {err}")),
        }
    }
    for rejected in [
        "Sum(L)",
        "Sum(T)",
        "Sum(Join(L,K))",
        "Sum(L,1)",
        "Sum(L)+1",
        "Sum(K)+Sum(L)",
        "If(n>1,Sum(K),Sum(L))",
        "Sum(If(n<2,K,L))",
        "Product(L)",
        "Sum(First(L,n))",
    ] {
        assert!(
            expressions.point_increment(&c, rejected).is_err(),
            "{rejected}"
        );
    }
    for (column, n) in [2.0, 1.0, 3.0].into_iter().enumerate() {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for (src, expected) in &sources {
            let value = point_increment_value(&c, src);
            let want = expected[column];
            if !value.is_some_and(|v| {
                (v - want).abs() <= 1e-9 || (v == want) || (v.is_nan() && want.is_nan())
            }) {
                failures.push(format!("n={n} {src}: expected {want}, got {value:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_xml_reader_binds_conditions_and_folds_before_the_first_change() {
    use geo_kernel::script::load;
    // The pinned Desktop XML reader evaluates n = 2, 1, 3 and then
    // writes and reads the construction once more at n = 3.
    let script="n = 2\nA = (0,0)\nL = {n, \"a\", 3}\nR = {1, (n, 2), 3}\nB = {n, true, 3}\nT = {\"a\", n, 3}\nF = {n, x^2, 3}\nS = {true, n > 1, false}\nK = {1,2,3}\nV = {(1,1),(n,2),(4,5)}\nW = {\"a\",\"b\",\"c\"}\nU = {x,x^2,n x}";
    let cases: &[(&str, [f64; 4])] = &[
        ("If(n>1,3,Element(L,n))", [3.0, f64::NAN, 3.0, 3.0]),
        ("If(n>1,Element(T,n),0)", [2.0, 0.0, 3.0, 3.0]),
        ("Sum(If(n>1,K,L))+1", [7.0, f64::NAN, 7.0, 7.0]),
        ("Length(If(n>1,K,W))", [3.0; 4]),
        ("Sum(If(n>1,K,W))", [6.0, f64::NAN, 6.0, 6.0]),
        ("Sum(If(n>1,K,V))", [6.0, f64::NAN, 6.0, 6.0]),
        ("Product(If(n>1,K,U))", [6.0, f64::NAN, 6.0, 6.0]),
        ("Element(If(n>1,K,V),n)", [2.0, f64::NAN, 3.0, 3.0]),
        ("n+Element(T,n)", [4.0, f64::NAN, 6.0, 6.0]),
        ("Element(T,n)", [2.0, f64::NAN, 3.0, 3.0]),
        ("Sum({Element(T,n),1})", [3.0, f64::NAN, 4.0, 4.0]),
        ("If(n==2,n,\"a\")", [2.0, f64::NAN, f64::NAN, f64::NAN]),
        ("Sum(If(n==2,K,W))", [6.0, f64::NAN, f64::NAN, f64::NAN]),
        (
            "Sum({If(n==2,1,\"a\"),n})",
            [3.0, f64::NAN, f64::NAN, f64::NAN],
        ),
        ("Element(If(n==2,K,T),n)", [2.0, f64::NAN, 3.0, 3.0]),
        (
            "If(n==1,x(Element(V,n)),Element(T,n))",
            [2.0, 1.0, 3.0, 3.0],
        ),
        (
            "If(n==2,Sum(K),Sum(W))",
            [6.0, f64::NAN, f64::NAN, f64::NAN],
        ),
        ("If(n>1,3,Sum(W))", [3.0, f64::NAN, 3.0, 3.0]),
        ("If(n>1,3,Product(W,2))", [3.0, f64::NAN, 3.0, 3.0]),
        ("If(n>1,Sum(K),Element(L,n))", [6.0, f64::NAN, 6.0, 6.0]),
        (
            "Sum({If(n==1,1,\"a\"),n,3})",
            [f64::NAN, 5.0, f64::NAN, f64::NAN],
        ),
        ("If(n==2,0,Element(L,n))+1", [1.0, f64::NAN, f64::NAN, 4.0]),
    ];
    for &(src, expected) in cases {
        let mut c = load(script).unwrap();
        let a = c.id("A").unwrap();
        let n = c.id("n").unwrap();
        let mut expressions = geo_import::convert::StyleExpressions::default();
        let (saved, _) = expressions.point_increment(&c, src).unwrap();
        assert_ne!(saved, "NaN", "{src}");
        let mut style = c.appearance(a).clone();
        style
            .file_tags
            .insert("incrementY".into(), vec![("val".into(), saved.clone())]);
        c.set_appearance(a, style).unwrap();
        for (stage, number) in [2., 1., 3., 3.].into_iter().enumerate() {
            if stage == 3 {
                c.reload_anonymous_placements();
            } else if stage != 0 {
                c.set_number(n, number).unwrap();
            }
            let v = c.vertical_increment(a, &saved);
            let want = expected[stage];
            assert!(
                v.is_some_and(|x| (x - want).abs() <= 1e-9 || (x.is_nan() && want.is_nan())),
                "{src} at {stage}: expected {want}, got {v:?}"
            );
        }
    }

    let c = load(script).unwrap();
    let mut expressions = geo_import::convert::StyleExpressions::default();
    for src in [
        "If(n>1,Element(L,n),1)",
        "If(n<2,Element(L,n),1)",
        "If(n>1,Element(R,n),3)",
        "If(n>1,Element(F,n),3)",
        "If(n>1,Element(V,n),1)",
        "If(n>1,0,Element(R,n))",
        "If(n>1,Element(T,n),Element(R,n))",
        "If(n<2,Element(T,n),Element(R,n))",
        "If(n>1,4,Sum(F))",
        "Sum(W,n)",
        "Product(W,2)",
        "Sum(R,1)",
        "Sum(F,1)",
        "n+Element(L,n)",
        "Element(L,n)",
        "If(n==2,\"a\",n)",
        "If(n==2,Sum(W),Sum(K))",
        "If(n==1,Sum(W),Sum(K))",
        "If(n==1,Sum(V),Sum(K))",
        "If(n==1,Sum(W))",
        "If(n>1,3,Element(F,n))",
        "If(n>1,3,Sum(F))",
        "If(n>1,3,Element(R,n))",
        "Sum(W,0)",
        "Product(W,0)",
        "Sum(If(n==2,W,K))",
    ] {
        let (name, parents) = expressions.point_increment(&c, src).unwrap();
        assert_eq!(name, "NaN", "{src}");
        assert!(parents.is_empty(), "{src}");
    }
    for src in [
        "If(n>1,Sum(K),Sum(L))",
        "Sum(If(n<2,K,L))+1",
        "Sum(L,1)",
        "Sum({n,\"a\",3})",
        "Sum(Join(L,K))",
        "Product(Join(L,K))",
        "Sum(Join(L,K))+1",
        "If(n>1,1,Product(Join(L,K)))",
        "If(n==2,Sum(K),Sum(T))",
        "If(n==2,Sum(K),Sum(L))",
        "Sum({If(n==1,\"a\",1),n,3})",
    ] {
        assert!(expressions.point_increment(&c, src).is_err(), "{src}");
    }
}

#[test]
fn the_xml_reader_keeps_the_element_template_through_nested_operations() {
    // Desktop XML reads at three starting indices. The last column is
    // the value after re-reading at the final index. None means that
    // the reader no longer accepts the expression at that index.
    const NA: f64 = f64::NAN;
    let base = |n: f64| {
        let mut c = geo_kernel::script::load("n = 3\nA = (0,0)\nL = {n, \"a\", 3}\nR = {1, (n, 2), 3}\nB = {n, true, 3}\nT = {\"a\", n, 3}\nF = {n, x^2, 3}\nS = {true, n > 1, false}\nK = {1,2,3}\nV = {(1,1),(n,2),(4,5)}\nW = {\"a\",\"b\",\"c\"}\nU = {x,x^2,n x}\nD = {(1,2),n,3}\nE = {1,2,(n,2)}\nH = {1,2,3,(1,1)}\nJ = {1,\"a\",(n,2)}\nI = {1,(n,2),\"a\"}").unwrap();
        c.set_number(c.id("n").unwrap(), n).unwrap();
        c
    };
    let changes = |stages: [f64; 3], cases: &[(&str, [f64; 3], Option<f64>)]| {
        for &(src, expected, reopened) in cases {
            let mut c = base(stages[0]);
            let a = c.id("A").unwrap();
            let n = c.id("n").unwrap();
            let mut expressions = geo_import::convert::StyleExpressions::default();
            let (saved, _) = expressions
                .point_increment(&c, src)
                .unwrap_or_else(|e| panic!("{src} {e}"));
            let mut style = c.appearance(a).clone();
            style
                .file_tags
                .insert("incrementY".into(), vec![("val".into(), saved.clone())]);
            c.set_appearance(a, style).unwrap();
            let check = |value: Option<f64>, want: f64| {
                assert!(
                    value
                        .is_some_and(|x| (x - want).abs() <= 1e-9 || (x.is_nan() && want.is_nan())),
                    "{src} expected {want}, got {value:?}"
                );
            };
            for (index, want) in expected.into_iter().enumerate() {
                if index != 0 {
                    c.set_number(n, stages[index]).unwrap();
                }
                check(c.vertical_increment(a, &saved), want);
            }
            if let Some(want) = reopened {
                c.reload_anonymous_placements();
                check(c.vertical_increment(a, &saved), want);
            } else {
                assert!(expressions.point_increment(&c, src).is_err(), "{src}");
            }
        }
    };
    changes(
        [2., 1., 3.],
        &[
            ("If[n==2,0,Element[L,n]+1]", [0.0, NA, NA], Some(4.0)),
            ("If[n<2,Element[T,n],0]+1", [1.0, NA, 1.0], Some(1.0)),
            ("If[n>1,Element[T,n],0]+1", [3.0, 1.0, 4.0], Some(4.0)),
            ("If[n>1,Element[T,n]+1,0]", [3.0, 0.0, 4.0], Some(4.0)),
            ("If[n==2,0,L(n)+1]", [0.0, NA, NA], Some(4.0)),
            ("If[n==2,0,2 Element[L,n]]", [0.0, NA, NA], Some(6.0)),
            ("If[n==2,0,Element[L,n]-1]", [0.0, NA, NA], Some(2.0)),
            ("If[n==2,0,Element[L,n]*1]", [0.0, NA, NA], Some(3.0)),
            ("If[n==2,0,Length(Element[L,n])]", [0.0, NA, NA], None),
            (
                "If[n==2,0,If[n==1,Element[L,n],9]]",
                [0.0, NA, NA],
                Some(9.0),
            ),
            ("If[n>1,Element[T,n],0]*3", [6.0, 0.0, 9.0], Some(9.0)),
            ("If[n>1,Element[T,n],1]+1", [3.0, 2.0, 4.0], Some(4.0)),
            ("If[n>1,2,x(Element[R,n])]", [2.0, 1.0, 2.0], Some(2.0)),
            ("If[n==2,0,Element[R,n]]", [NA, NA, NA], Some(NA)),
            ("If[n==2,0,Element[F,n]]", [NA, NA, NA], Some(NA)),
            ("If[n==2,0,Element[L,n]+n]+1", [1.0, NA, NA], Some(7.0)),
            ("If[n>1,Element[T,n],1]^2", [4.0, 1.0, 9.0], Some(9.0)),
            (
                "If[n==2,0,If(n==1,2,Element(L,n))]+2",
                [2.0, 4.0, NA],
                Some(5.0),
            ),
            ("Length(Element[L,n])", [1.0, NA, NA], None),
            (
                "Length(If(n==2,Element[L,n],\"ok\"))",
                [1.0, 2.0, 2.0],
                None,
            ),
            ("Sum[If[n==2,K,L]]+1", [7.0, NA, NA], None),
            (
                "If[n>1,1,Element(L,n)]+If[n==2,0,Element(T,n)]",
                [1.0, NA, 4.0],
                Some(4.0),
            ),
        ],
    );
    changes(
        [1., 2., 3.],
        &[
            ("If[n<2,Element[L,n],0]+1", [2.0, 1.0, 1.0], Some(1.0)),
            ("If[n<2,Element[L,n],0]", [1.0, 0.0, 0.0], Some(0.0)),
            ("If[n<2,Element[L,n],0]*2", [2.0, 0.0, 0.0], Some(0.0)),
            ("If[n==1,Element[L,n],2]+1", [2.0, 3.0, 3.0], Some(3.0)),
            ("If[n<2,0,Element[T,n]+1]", [0.0, NA, NA], Some(4.0)),
            (
                "If[n==1,Element[L,n],Element[T,n]]+2",
                [3.0, NA, NA],
                Some(5.0),
            ),
            ("If[n==1,2,Element[T,n]]+3", [5.0, NA, NA], Some(6.0)),
        ],
    );
    changes(
        [3., 1., 2.],
        &[
            ("Element(R,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(R,n))", [3.0, 1.0, 2.0], Some(2.0)),
            ("y(Element(R,n))", [0.0, 0.0, 2.0], Some(2.0)),
            ("If(n>1,2,Element(R,n))", [NA, NA, NA], Some(NA)),
            ("R(n)", [3.0, 1.0, NA], Some(NA)),
            ("Element(D,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(D,n))", [3.0, 1.0, 2.0], None),
            ("y(Element(D,n))", [0.0, 2.0, 0.0], None),
            ("If(n>1,2,Element(D,n))", [NA, NA, NA], Some(NA)),
            ("D(n)", [3.0, NA, 2.0], Some(2.0)),
            ("Element(E,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(E,n))", [3.0, 1.0, 2.0], Some(2.0)),
            ("y(Element(E,n))", [2.0, 0.0, 0.0], Some(0.0)),
            ("If(n>1,2,Element(E,n))", [NA, NA, NA], Some(NA)),
            ("E(n)", [NA, NA, NA], Some(NA)),
            ("Element(H,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(H,n))", [3.0, 1.0, 2.0], Some(2.0)),
            ("y(Element(H,n))", [0.0, 0.0, 0.0], Some(0.0)),
            ("If(n>1,2,Element(H,n))", [NA, NA, NA], Some(NA)),
            ("H(n)", [3.0, 1.0, 2.0], Some(2.0)),
            ("Element(J,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(J,n))", [3.0, 1.0, NA], None),
            ("y(Element(J,n))", [2.0, 0.0, NA], None),
            ("If(n>1,2,Element(J,n))", [NA, NA, NA], Some(NA)),
            ("J(n)", [NA, NA, NA], Some(NA)),
            ("Element(I,n)", [NA, NA, NA], Some(NA)),
            ("If(n>1,2,Element(I,n))", [2.0, NA, 2.0], Some(NA)),
            ("I(n)", [NA, NA, NA], Some(NA)),
            ("Element(F,n)", [NA, NA, NA], Some(NA)),
            ("x(Element(F,n))", [NA, NA, NA], Some(NA)),
            ("If(n>1,2,Element(F,n))", [NA, NA, NA], Some(NA)),
            ("F(n)", [3.0, 1.0, NA], Some(NA)),
            ("Element(T,n)", [3.0, NA, 2.0], Some(2.0)),
            ("If(n>1,2,Element(T,n))", [2.0, NA, 2.0], Some(2.0)),
            ("T(n)", [3.0, NA, 2.0], Some(2.0)),
            ("Element(L,n)", [3.0, 1.0, NA], Some(NA)),
            ("If(n>1,2,Element(L,n))", [2.0, 1.0, 2.0], Some(2.0)),
            ("L(n)", [3.0, 1.0, NA], Some(NA)),
        ],
    );
    for (n, src) in [
        (2., "If[n==2,0,Element[L,n]/2]"),
        (2., "If[n==2,0,abs(Element[L,n])]"),
        (2., "If[n==2,0,Sum({Element[L,n],1})]"),
        (3., "x(Element(I,n))"),
        (3., "y(Element(I,n))"),
        (3., "y(Element(F,n))"),
        (3., "x(Element(T,n))"),
        (3., "y(Element(T,n))"),
        (3., "x(Element(L,n))"),
        (3., "y(Element(L,n))"),
    ] {
        let mut expressions = geo_import::convert::StyleExpressions::default();
        assert!(expressions.point_increment(&base(n), src).is_err(), "{src}");
    }
}

#[test]
fn nonnumeric_statistic_inputs_remain_live_even_when_their_result_is_undefined() {
    use geo_kernel::{expr::point_increment_value, script::load};
    let mut c =
        load("n = 2\nV = {(1,1),(n,2),(4,5)}\nW = {\"a\",\"b\",\"c\"}\nU = {x,x^2,n x}").unwrap();
    let mut expressions = geo_import::convert::StyleExpressions::default();
    for op in [
        "Min",
        "Max",
        "Mean",
        "Median",
        "SD",
        "SampleSD",
        "Variance",
        "SampleVariance",
        "MAD",
        "Q1",
        "Q3",
        "SigmaXX",
    ] {
        for label in ["V", "W", "U"] {
            let src = format!("{op}({label})");
            let (saved, parents) = expressions.point_increment(&c, &src).unwrap();
            assert_eq!(parents, [c.id(label).unwrap()], "{src}");
            for (n, squares) in [(2., 21.), (1., 18.), (3., 26.)] {
                c.set_number(c.id("n").unwrap(), n).unwrap();
                let value = point_increment_value(&c, &saved);
                if src == "SigmaXX(V)" {
                    assert_eq!(value, Some(squares));
                } else {
                    assert!(value.is_some_and(f64::is_nan), "{src} {value:?}");
                }
            }
        }
    }
}

#[test]
fn mixed_list_steps_choose_a_new_result_type_only_on_file_read() {
    use geo_kernel::{
        expr::{point_increment_value, validate_live_point_increment, PointIncrement},
        script::load,
    };
    let mut c = load("n = 2\nA = (0,0)\nK = {1,2,3}\nL = {n,\"a\",3}\nT = {\"a\",n,3}\nV = {(1,1),(n,2),(4,5)}\nW = {\"a\",\"b\",\"c\"}\nU = {x,x^2,n x}").unwrap();
    let mut expressions = geo_import::convert::StyleExpressions::default();
    for src in [
        "Sum(V)",
        "Product(V)",
        "Element(V,n)",
        "Element(W,n)",
        "Element(U,n)",
        "Sum(U)",
        "Product(U)",
        "Sum(W)",
        "Product(W)",
    ] {
        assert_eq!(
            expressions
                .point_increment(&c, src)
                .unwrap_or_else(|e| panic!("{src} {e}")),
            ("NaN".to_owned(), Vec::new()),
            "{src}"
        );
    }
    let cases = [
        ("Element(T,n)", [2., 3.]),
        ("Sum(If(n>1,K,L))", [6., 6.]),
        ("Sum(If(n>1,K,V))", [6., 6.]),
        ("Product(If(n>1,K,V))", [6., 6.]),
        ("Sum(If(n>1,K,U))", [6., 6.]),
        ("Sum(If(n>1,K,W))", [6., 6.]),
        ("Element(If(n>1,K,V),n)", [2., 3.]),
    ];
    for (src, want) in cases {
        c.set_number(c.id("n").unwrap(), 2.).unwrap();
        let (saved, inputs) = expressions
            .point_increment(&c, src)
            .unwrap_or_else(|e| panic!("{src} {e}"));
        assert_eq!(saved, src);
        assert_eq!(point_increment_value(&c, src), Some(want[0]), "{src}");
        c.set_number(c.id("n").unwrap(), 1.).unwrap();
        assert!(
            point_increment_value(&c, src).is_some_and(|x| x.is_nan()),
            "{src}"
        );
        assert!(
            matches!(validate_live_point_increment(&c,src,2048),
            Ok(Some(PointIncrement::ListExpression(lists))) if lists==inputs),
            "{src}"
        );
        let after_read = expressions.point_increment(&c, src);
        if src.contains(",L)") {
            assert!(after_read.is_err(), "{src}");
        } else {
            assert_eq!(after_read.unwrap(), ("NaN".to_owned(), Vec::new()), "{src}");
        }
        c.set_number(c.id("n").unwrap(), 3.).unwrap();
        assert_eq!(point_increment_value(&c, src), Some(want[1]), "{src}");
    }
    for invalid in ["Sum(U,x)", "Product(U,x)", "Sum(U,y)", "Sum(U,t)"] {
        assert!(
            expressions.point_increment(&c, invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn explicit_command_brackets_only_invoke_named_functions_inside_zip() {
    let c = geo_kernel::script::load("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nA = (0,0)").unwrap();
    let mut expressions = geo_import::convert::StyleExpressions::default();
    // Desktop omits the entire tag, including for a nested invalid
    // command. Sequence and Zip do not bind the same way.
    for src in [
        "f[n]",
        "L[n]",
        "Length[f[L]]",
        "Sum[f[L]]",
        "If[IsDefined[f[x]],1,2]",
        "Length[Sequence[f[k], k, 1, 3]]",
        "Sum(Sequence(f[k], k, 1, n))",
        "Length(Sequence(f[k], k, 1, n))",
        "Length[w*L]",
        "Length[q*L]",
        "If[IsDefined[w],n,1]",
    ] {
        assert!(expressions.point_increment(&c, src).is_err(), "{src}");
    }
    for (src, want) in [
        ("f(n)", 6.0),
        ("L(n)", 2.0),
        ("Element[L,n]", 2.0),
        ("Length[Zip[f[k], k, L]]", 3.0),
        ("Sum[Zip[f[k], k, L]]", 78.0),
        ("Length[Zip[f(k), k, L]]", 3.0),
        ("Length(Sequence(f(k), k, 1, n))", 2.0),
        ("Length[f(L)]", 3.0),
    ] {
        let (saved, _) = expressions
            .point_increment(&c, src)
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(
            geo_kernel::expr::point_increment_value(&c, &saved),
            Some(want),
            "{src}"
        );
    }
}

#[test]
fn the_fold_of_a_list_in_a_point_step_keeps_its_class_until_the_next_read() {
    use geo_import::convert::StyleExpressions;
    use geo_kernel::expr::{validate_live_point_increment, PointIncrement};
    // The pinned Desktop reader saw L = {2,n,8} first at n = 2.
    // The second read was at n = 1, when the other branch won.
    const NA: f64 = f64::NAN;
    for (src, want, freeze) in [
        ("Sum(If(n>1,L,x*L))", [12., NA, NA, NA], true),
        ("Sum(If(n>1,L,x^0*L))", [12., NA, NA, NA], true),
        ("Sum(If(n>1,L,x^0+L))", [12., NA, NA, NA], true),
        ("Sum(If(n>1,L,f*L))", [12., NA, NA, NA], true),
        ("Sum(If(n>1,L,x*L))^0", [1., NA, NA, NA], true),
        ("IsDefined(Sum(If(n>1,L,x*L)))", [1., 0., 1., 1.], false),
        ("IsDefined(Sum(If(n>1,x*L,L)))", [1., 1., 1., 0.], false),
        ("Mean(If(n>1,L,x*L))", [4., NA, NA, 13. / 3.], false),
        ("Length(If(n>1,L,x*L))", [3.; 4], false),
        ("If(n>1,3,Mean(x*L))", [3., NA, NA, 3.], false),
        ("Mean(x^0*L)", [NA; 4], false),
    ] {
        let mut c =
            geo_kernel::script::load("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nA = (0,0)").unwrap();
        let a = c.id("A").unwrap();
        let n = c.id("n").unwrap();
        let mut reader = StyleExpressions::default();
        let (mut saved, inputs) = reader
            .point_increment(&c, src)
            .unwrap_or_else(|e| panic!("{src} {e}"));
        assert_eq!(saved, src);
        assert!(inputs.contains(&c.id("L").unwrap()));
        for (i, want) in want.into_iter().enumerate() {
            if i == 1 || i == 3 {
                c.set_number(n, if i == 1 { 1. } else { 3. }).unwrap();
            }
            if i == 2 {
                assert!(
                    matches!(validate_live_point_increment(&c,src,2048),Ok(Some(PointIncrement::ListExpression(ref ids))) if *ids==inputs),
                    "{src}"
                );
                let after = reader.point_increment(&c, src).unwrap();
                assert_eq!(
                    after,
                    if freeze {
                        ("NaN".to_owned(), Vec::new())
                    } else {
                        (src.to_owned(), inputs.clone())
                    },
                    "{src}"
                );
                saved = after.0;
            }
            if i == 0 || i == 2 {
                let mut style = c.appearance(a).clone();
                style
                    .file_tags
                    .insert("incrementY".into(), vec![("val".into(), saved.clone())]);
                c.set_appearance(a, style).unwrap();
                c.reload_anonymous_placements();
            }
            let got = c.vertical_increment(a, &saved);
            assert!(
                got.is_some_and(|x| (x - want).abs() <= 1e-9 || (x.is_nan() && want.is_nan())),
                "{src} at {i}: expected {want} got {got:?}"
            );
        }
    }
}

#[test]
fn weighted_steps_keep_incompatible_operands_and_charge_their_reads() {
    let c = geo_kernel::script::load("L = Sequence(1,256)\nB = {true,false}").unwrap();
    let mut reader = geo_import::convert::StyleExpressions::default();
    for op in [
        "Mean",
        "SD",
        "SampleSD",
        "Variance",
        "SampleVariance",
        "MAD",
        "Median",
        "Min",
        "Max",
        "SigmaXX",
        "Product",
        "Q1",
        "Q3",
    ] {
        let src = format!("{op}[L,B]");
        let (saved, inputs) = reader.point_increment(&c, &src).unwrap();
        assert_eq!(inputs, [c.id("L").unwrap(), c.id("B").unwrap()]);
        assert_eq!(saved, src);
        let got = geo_kernel::expr::point_increment_value(&c, &src).unwrap();
        if matches!(op, "Q1" | "Q3") {
            assert_eq!(got, 0.0, "{src}");
        } else {
            assert!(got.is_nan(), "{src} {got}");
        }
    }
    for src in [
        r#"Sum[L, {"a","b"}]"#,
        r#"Product[L,{"a","b"}]"#,
        r#"Sum[L, {1, "b"}]"#,
        "Sum[L, {(1,2), (3,4)}]",
    ] {
        let (saved, inputs) = reader.point_increment(&c, src).unwrap();
        assert_eq!(saved, src);
        assert_eq!(inputs, [c.id("L").unwrap()]);
        assert!(
            geo_kernel::expr::point_increment_value(&c, src)
                .unwrap()
                .is_nan(),
            "{src}"
        );
    }
}

#[test]
fn coordinate_calls_in_steps_distinguish_functions_from_numeric_and_point_folds() {
    // Desktop 112919f. A function of x makes x(...) multiplication.
    // The XML reader stores a literal NaN in this case. A point with
    // undefined coordinates retains the expression and its parents.
    const NA: f64 = f64::NAN;
    let init = || {
        geo_kernel::script::load("n = 2\nA = (0,0)\nL = {n,\"a\",3}\nR = {1,(n,2),3}\nF = {n,x^2,3}\nK = {n,1,3}\nU = {x,x^2,n x}\nf(x) = n x\ng(x) = x^3\nb = n>1\nh(x,y) = x+y\nO = {h,1}\nP = {f,h}\nQ = {1,h}").unwrap()
    };
    let base = init();
    let mut reader = geo_import::convert::StyleExpressions::default();
    for src in [
        "x(If(n>1,f,f))",
        "x(If(n>1,3,f))",
        "x(If(n>1,f,3))",
        "x(If(n>1,f))",
        "x(Sum(F))",
        "x(Sum(U))",
        "x(Product(F))",
        "x(Product(U))",
        "x(f+1)",
        "x(f+g)",
        "x(f*f)",
        "x(If(n>1,f,g)+1)",
        "x(If(b,x,x^2))",
        "x(Element(F,n))",
        "x(Element(U,n))",
        "x(If(b,Element(F,n),f))",
        "x(If(b,Element(F,n),n))",
        "x(Sum(If(b,U,F)))",
        "x(Sum(Sequence(x^k,k,1,3)))",
        "x(Derivative(f))",
        "x(Integral(f))",
        "x(NDerivative(f))",
        "x(f')",
        "x(f(x))",
        "x(x)",
        "y(y)",
        "x(x+y)",
        "y(x+y)",
        "x(Sum(F,n))",
        "x(Sum(U,n))",
        "x(Product(U,n))",
        "x(Product(F,n))",
        "x(If(b,f,g))",
        "x(If(b,n,g))",
        "x(If(b,If(n>2,f(g(x)),Element(R,n)),n))",
        "x(Sum(F,1))",
        "x(Sum(F,2))",
        "x(Product(F,1))",
        "x(Product(F,2))",
        "x(Sum(If(b,F,K)))",
        "x(Product(If(b,F,U)))",
        "x(Sum(Join(F,K)))",
        "x(Sum(Reverse(F)))",
        "x(If(b,Element(F,1),f))",
        "x(If(b,Element(F,2),n))",
        "x(If(b,Element(U,n),n))",
        "x(If(b,Element(F,n),Element(R,n)))",
        "x(If(b,f,Element(R,n)))",
        // The surviving heading, including the selected branch of If.
        "y(y+1)",
        "y(If(b,y,f))",
        "x(If(b,3,f)+y)",
        "x(If(b,y,f))+x",
        "x(If(b,x,y))",
        "x(If(n>2,y,x))",
        "x(If(b,If(n>2,y,f(x)),y))",
        "x(If(b,y+f,1))",
        "x(If(b,y,y+x))",
        "x(Sum({n,z,3}))",
        "x(Sum({1,n,t}))",
        "x(Sum({x,n,y}))",
        "y(Sum({y,n,x}))",
        "y(Sum({f,y,n}))",
        "y(Sum({y,f,n}))",
        "x(n)+f+y",
        "y(n)+f+y",
        "x(n)+If(b,f,n)+y",
        "x(n)+Sum({1,n,z})+y",
        // The selected list supplies the formal even when both branches have one.
        "Sum({x, 2x}, 0)",
        "y(Sum({y})+1)",
        "Sum({y})",
        "Sum({f})",
        "y(Sum(If(false,{x,1},{y,1})))",
        "y(Sum(If(true,{y,1},{y,1})))",
        "x(Sum(If(true,{x,1},{y,1})))",
        "x(Sum(If(false,{y,1},{x,1})))",
        "y(Sum(If(b,{y,n,x},{x,n,y})))",
        "x(Sum(If(n>2,{y,n,x},{x,n,y})))",
        "x(Sum(If(b,{x,1},{n,1})))",
        "If(IsDefined(Sum(If(b,{x,2},K))),1,0)+y(If(IsDefined(Sum({n,y,3})),x,y))",
        "If(IsDefined(Sum(If(b,{x,2},K))),1,0)+x(If(IsDefined(Sum({n,y,3})),y,x))",
        "If(IsDefined(Sum(If(b,{x,2},K))),1,0)+y(If(IsDefined(Sum({y,n,x})),x,y))",
        "x(Sum({f}))",
        "x(Sum({f,g}))",
        "x(Product({f,g}))",
        "Sum({f,n})",
        "x(Product({f,n}))",
        "Product({x,f})",
        "y(Sum(If(b,{y},{f})))",
        "x(Sum(If(b,{z,2},{t,n})))",
        "Product(If(b,{z,2},{t,n}))",
        "y(Sum(If(b,{y,n,x},{f})))",
        // The variables in a conditional and a two-variable function affect the fold.
        "x(If(x<1,1,2))",
        "x(If(true,x,Sum({y,1})))",
        "x(If(x<1,x,y))",
        "y(If(x<1,x,y))",
        "x(If(x<1,y,1))",
        "y(If(x<1,y,1))",
        "x(If(y<1,x,y))",
        "y(If(y<1,x,y))",
        "Sum(O)",
        "x(Sum(O))",
        "y(Sum(O))",
        "x(Sum(P))",
        "y(Sum(P))",
        "x(Sum({h,n}))",
        "y(Sum({h,n}))",
        "x(Sum({h,f}))",
        "y(Sum({h,f}))",
        "Sum({h,x})",
        "x(Sum({h,x}))",
        "y(Sum({h,x}))",
        // An undefined nested fold can have variables or no heading yet.
        "x(n)+y+Sum({x,x})",
        "x(n)+x+Sum({x,x})",
        "x(n)+If(b,x,y)+y",
        "Sum({5,y})",
        "Sum({Sum({5,y})})",
        "Sum({Sum({5,y}),1})",
        "Sum({Sum({5,y}),x})",
        "Sum({Sum({5,y}),x})+1",
        "x(Sum({Sum({5,y}),x}))",
        "If(b,Sum({5,y}),3)",
        "x(Sum({x,Sum({5,y}),1}))",
    ] {
        let (saved, parents) = reader
            .point_increment(&base, src)
            .unwrap_or_else(|e| panic!("{src} {e}"));
        assert_eq!(saved, "NaN", "{src}");
        assert!(parents.is_empty(), "{src}");
    }
    for src in [
        "y(If(n>1,f,f))",
        "y(If(n>1,3,f))",
        "y(If(n>1,f,3))",
        "y(If(n>1,f))",
        "x(If(n>1,3))",
        "y(If(n>1,3))",
        "x(If(n>1,3,7))",
        "y(If(n>1,3,7))",
        "y(Sum(F))",
        "y(Sum(U))",
        "y(Product(F))",
        "y(Product(U))",
        "y(f+1)",
        "y(f+g)",
        "y(f*f)",
        "y(If(n>1,f,g)+1)",
        "y(If(b,x,x^2))",
        "y(Element(F,n))",
        "y(Element(U,n))",
        "y(If(b,Element(F,n),f))",
        "y(If(b,Element(F,n),n))",
        "y(Sum(If(b,U,F)))",
        "x(Sum(K))",
        "y(Sum(K))",
        "y(Sum(Sequence(x^k,k,1,3)))",
        "y(Derivative(f))",
        "y(Integral(f))",
        "y(NDerivative(f))",
        "y(f')",
        "x(f(n))",
        "y(f(n))",
        "y(f(x))",
        "y(x)",
        "x(y)",
        "x(Sum(K,n))",
        "y(Sum(L,n))",
        "y(Sum(F,1))",
        "y(Sum(F,2))",
        "y(Product(F,1))",
        "y(Product(F,2))",
        "x(Sum(If(b,K,F)))",
        "y(Sum(If(b,K,F)))",
        "x(Sum(If(b,K,U)))",
        "y(Sum(If(b,K,U)))",
        "y(Sum(If(b,F,K)))",
        "y(Product(If(b,F,U)))",
        "x(Sum(L))",
        "y(Sum(L))",
        "y(Sum(Join(F,K)))",
        "y(Sum(Reverse(F)))",
        "x(Sum(First(F,1)))",
        "y(Sum(First(F,1)))",
        "y(If(b,Element(F,1),f))",
        "y(If(b,Element(F,2),n))",
        "y(If(b,Element(U,n),n))",
        "y(If(b,Element(F,n),Element(R,n)))",
        "y(If(b,f,Element(R,n)))",
        // A variable local to a command cannot bind a sibling call.
        "x(y+1)",
        "x(n+y)",
        "x(z+1)",
        "x(t+1)",
        "x(If(b,y,f))",
        "x(If(b,y,f)+y)",
        "y(If(b,f,y))",
        "y(If(b,x,y))",
        "y(If(n>2,y,x))",
        "y(If(b,If(n>2,y,f(x)),y))",
        "y(If(b,y+f,1))",
        "x(Sum({n,y,3}))",
        "y(Sum({n,y,3}))",
        "x(Sum({1,x^2,(n,3)}))",
        "Sum({(n,2),x,n})",
        "Product({(n,2),x,n})",
        "y(Sum({x,n,y}))",
        "x(Sum({y,n,x}))",
        "x(Sum({n,f,y}))",
        "x(n)+f",
        "x(n)+If(b,x,y)",
        "y(n)+If(b,y,f)",
        "y(n)+Sum({y,1,2})",
        "x(n)+Sum({n,y,3})+x",
        "y(n)+Sum({n,y,3})+y",
        "Sum({n,y,3})+x",
        "Product({n,y,3})+x",
        // The other branch's heading cannot bind the coordinate.
        "x(Sum({y}) + 1)",
        "x(y + 1)",
        "x(Sum(If(false,{x,1},{y,1})))",
        "x(Sum(If(true,{y,1},{y,1})))",
        "y(Sum(If(true,{x,1},{y,1})))",
        "y(Sum(If(false,{y,1},{x,1})))",
        "x(Sum(If(b,{y,n,x},{x,n,y})))",
        "y(Sum(If(n>2,{y,n,x},{x,n,y})))",
        "y(Sum(If(b,{x,1},{n,1})))",
        "x(Sum(If(b,{n,y},{x,1})))",
        "y(Sum(If(b,{n,y},{x,1})))",
        "x(Sum(If(n>2,{x,1},{n,y})))",
        "y(Sum(If(n>2,{x,1},{n,y})))",
        "If(IsDefined(Sum(If(b,{x,2},K))),1,0)+x(If(IsDefined(Sum({n,y,3})),x,y))",
        "If(IsDefined(Sum(If(b,{x,2},K))),1,0)+x(If(IsDefined(Sum({y,n,x})),x,y))",
        "y(Sum(If(b,{f},{y})))",
        "x(Sum(If(b,{y},{f})))",
        "x(Product(If(b,{y},{x})))",
        "x(Sum(If(b,{y,n,x},{f})))",
        // The variables in a conditional and a two-variable function affect the fold.
        "Sum(y)",
        "Product(y)",
        "y(If(x<1,1,2))",
        "y(If(true,x,Sum({y,1})))",
        "x(Sum(Q))",
        "y(Sum(Q))",
        "x(Sum({n,h}))",
        "y(Sum({n,h}))",
        // An undefined nested fold can have variables or no heading yet.
        "x(n)+Sum({x,x})",
        "x(n)+If(b,y,f)+y",
        "Sum(If(x>2,{x},{1}))",
        "Length(If(x>2,{x},{1}))",
        "If(IsDefined(Sum(If(x>2,{x},{1}))),1,0)",
        "Sum(If(x>2,{1},{x}))",
        "Length(If(y>2,{1},{x}))",
        "x(Sum(If(y>2,{1},{x})))",
        "Sum({5,y})+1",
        "Sum({Sum({5,y})})+1",
        "x(Sum({Sum({5,y})}))",
        "Sum({Sum({5,y}),1})+1",
        "If(b,Sum({5,y}),3)+1",
        "If(b,Sum({5,y}),3)+1+x(A)",
    ] {
        assert!(reader.point_increment(&base, src).is_err(), "{src}");
    }
    for (src, want) in [
        ("x(If(b,(n,2),(4,7)))", [2.0, 4.0, 3.0, 3.0]),
        ("y(If(b,(n,2),(4,7)))", [2.0, 7.0, 2.0, 2.0]),
        ("x(Sum(R))", [NA, NA, NA, NA]),
        ("y(Sum(R))", [NA, NA, NA, NA]),
        ("x((Sum(K,n),0))", [3.0, 1.0, 7.0, 7.0]),
        ("y((0,Product(K,n)))", [2.0, 1.0, 9.0, 9.0]),
        ("y(If(b,(1,n),(n,4)))", [2.0, 4.0, 3.0, 3.0]),
        ("y(Sum(R,n))", [NA, NA, NA, NA]),
        ("x(Element(R,n))", [2.0, 1.0, 3.0, 3.0]),
        ("y(Element(R,n))", [2.0, 0.0, 0.0, 0.0]),
        ("x(Element(R,2))", [2.0, 1.0, 3.0, 3.0]),
        ("y(Element(R,2))", [2.0, 2.0, 2.0, 2.0]),
        ("x((Element(K,n),0))", [1.0, 1.0, 3.0, 3.0]),
        ("y((0,f(g(n))))", [16.0, 1.0, 81.0, 81.0]),
        ("x((g(f(n)),0))", [64.0, 1.0, 729.0, 729.0]),
        ("x(If(b,If(n>2,(n,1),(4,n)),(5,n)))", [4.0, 5.0, 3.0, 3.0]),
        ("y(If(b,If(n>2,(n,1),(4,n)),(5,n)))", [2.0, 1.0, 1.0, 1.0]),
        ("y(If(b,Element(R,2),n))", [2.0, 0.0, 2.0, 2.0]),
        ("x(If(b,Element(R,n),f))", [2.0, NA, 3.0, 3.0]),
        ("y(If(b,Element(R,n),f))", [2.0, NA, 0.0, 0.0]),
        // An incomplete multivariable fold still exists as a list item.
        ("If(IsDefined(Sum({n,y,3})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({x,y})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({x,n,y})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Product({y,n,x})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({1,z^2,n})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("Length({Sum({n,y,3})})", [1.0, 1.0, 1.0, 1.0]),
        // A multivariable fold needs a prefix of functions on each edit.
        ("Sum({})", [0.0, 0.0, 0.0, 0.0]),
        ("Product({})", [NA, NA, NA, NA]),
        ("If(IsDefined(Sum({f})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({y})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Product({})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Product({f})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({f,n})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Product({x,f})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum(If(b,{y},{x}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Product(If(b,{z,2},{t,n}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Product(If(b,{n,y},{x,1}))),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,n,x},{f}))),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Product(If(b,{y,n,x},{f}))),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},{x,f}))),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{x,2},{y,1}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},{x,2}))),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,y},{y,1}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{x,n,f},{y,1}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y, x^2},{y,1}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y},{y,1}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},{1}))),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,K,{y,1}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum(U)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum(If(b,U,{y,1}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},U))),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,F,{y,1}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum({y,2},1)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({y,2},0)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({y,2},n)),1,0)", [0.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({y,n,x},1)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({y,n,x},n)),1,0)", [0.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({n,y},1)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({n,y},3)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({y,f},1)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({y,f},n)),1,0)", [1.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({x,f},3)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({x,0/0})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({x,1/n},n)),1,0)", [1.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({y,f,0/0},2)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum({y,f,0/0},n)),1,0)", [1.0, 1.0, 0.0, 0.0]),
        (
            "If(IsDefined(Sum(If(b,{y,n},{x,y}),3)),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,n},{x,y}),n)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{x,1},{y,n}),2)),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},{f}))),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum(If(b,{y,1},{f}),n)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        // The variables in a conditional and a two-variable function affect the fold.
        (
            "If(IsDefined(Sum({If(true,x,y),1})),1,2)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({If(true,x,Sum({y,1})),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(true,x,Sum({y,y})),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(b,x,Sum({n,y})),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(n>2,x,Sum({y,n,x})),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(b,Sum({y,1}),x),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(n>2,Sum({y,1}),x),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(b,x,y),1})),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({If(b,y,x),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({If(b,2,x),1})),1,0)+x(A)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({If(n>2,y,y+x),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        ("If(IsDefined(Sum(F)+1),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum(If(b,F,K))+1),1,0)+x(A)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum(If(b,U,F))),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum(If(b,{x,1},{y,1}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Product(If(b,F,K))+n),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum(O)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(O,1)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum(O,n)),1,0)", [0.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(P)),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum(P,n)),1,0)", [1.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(Q)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(Q,1)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({h,n},n)),1,0)", [0.0, 1.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({h,x})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        ("If(IsDefined(Sum(If(b,O,K))),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(If(b,O,K),n)),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(If(b,P,F))),1,0)", [1.0, 0.0, 1.0, 1.0]),
        ("If(IsDefined(Sum(If(b,P,F),n)),1,0)", [1.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum(If(b,P,O))),1,0)", [1.0, 0.0, 1.0, 1.0]),
        ("If(IsDefined(Sum(If(b,P,O),n)),1,0)", [1.0, 1.0, 0.0, 0.0]),
        // An undefined nested fold can have variables or no heading yet.
        ("Sum({1,2})+Length({3,4})", [5.0, 5.0, 5.0, 5.0]),
        ("If(IsDefined(Sum({5,y})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        ("If(IsDefined(Sum({Sum({5,y})})),1,0)", [0.0, 0.0, 0.0, 0.0]),
        (
            "If(IsDefined(Sum({Sum({5,y}),1})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({Sum({5,y}),x})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y}),3)),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,3,Sum({5,y}))),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y}),x)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,x,Sum({5,y}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y}),y)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({Sum({5,y}),x,y})),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({1,Sum({5,y}),x})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({y,5}),3)),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({y,5}),x)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,x,Sum({y,5}))),1,0)",
            [1.0, 0.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum({Sum({y,5})})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum({x,Sum({y,5})})),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({Sum({y,5}),x,y})),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(Sum({1,Sum({y,5}),x})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({y,y}),3)),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        (
            "If(IsDefined(If(b,x,Sum({y,y}))),1,0)",
            [1.0, 1.0, 1.0, 1.0],
        ),
        ("If(IsDefined(Sum({Sum({y,y})})),1,0)", [1.0, 1.0, 1.0, 1.0]),
        (
            "If(IsDefined(Sum({Sum({y,y}),1,x})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y,x}),3)),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y,x}),x)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(If(b,Sum({5,y,x}),y)),1,0)",
            [0.0, 1.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({Sum({5,y,x})})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
        (
            "If(IsDefined(Sum({x,Sum({5,y,x})})),1,0)",
            [0.0, 0.0, 0.0, 0.0],
        ),
    ] {
        let mut c = init();
        let a = c.id("A").unwrap();
        let n = c.id("n").unwrap();
        let (saved, _) = reader
            .point_increment(&c, src)
            .unwrap_or_else(|e| panic!("{src} {e}"));
        assert_ne!(saved, "NaN", "{src}");
        let mut look = c.appearance(a).clone();
        look.file_tags
            .insert("incrementY".into(), vec![("val".into(), saved.clone())]);
        c.set_appearance(a, look).unwrap();
        for (stage, expected) in want.into_iter().enumerate() {
            match stage {
                1 => {
                    c.set_number(n, 1.).unwrap();
                }
                2 => {
                    c.set_number(n, 3.).unwrap();
                }
                3 => c.reload_anonymous_placements(),
                _ => {}
            }
            let actual = c.vertical_increment(a, &saved);
            assert!(
                actual.is_some_and(
                    |v| (v - expected).abs() <= 1e-9 || v.is_nan() && expected.is_nan()
                ),
                "{src}, stage {stage}: expected {expected}, got {actual:?}"
            );
        }
    }
}
