//! The styles of single bars and slices when a file is inserted and when a
//! fill puts other objects into the cells of charts.

use super::chart_parts_tests::{opened, pictures, recorded, restored, saved, tags_of};
use super::chart_redefinition_tests::{copies, styled};
use super::Workbench;
use geo_kernel::kernel::image::encode_png;
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

type Pictures = BTreeMap<String, Vec<(usize, Vec<u8>)>>;

/// The pictures of the parts of every chart, by its label.
fn all(wb: &Workbench) -> Pictures {
    let c = wb.construction();
    let labels = c.charts().map(|(id, _)| c.label(id).to_owned());
    let shown = labels.map(|label| (label.clone(), pictures(wb, &label)));
    shown.filter(|(_, pictures)| !pictures.is_empty()).collect()
}

/// The recorded file 7 with another picture as its `bar.png`. The one of a
/// slice stays the one the file 2 has too.
fn other_file() -> Vec<u8> {
    let recorded = recorded(7);
    let mut from = zip::ZipArchive::new(Cursor::new(recorded)).unwrap();
    let mut to = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..from.len() {
        let mut entry = from.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == "bar.png" {
            bytes = encode_png(2, 1, &[7; 6]).unwrap();
        }
        let options = zip::write::SimpleFileOptions::default();
        to.start_file(name, options).unwrap();
        to.write_all(&bytes).unwrap();
    }
    to.finish().unwrap().into_inner()
}

/// Both files number their first picture `fill1` in the journal.
#[test]
fn inserting_a_file_keeps_the_pictures_of_the_bars_of_both() {
    let [target, source] = [&recorded(2), &other_file()].map(|file| opened(file));
    let [old, new] = [&target, &source].map(all);
    let first = |pictures: &Pictures| pictures["bars"][0].1.clone();
    assert_ne!(first(&old), first(&new));
    for wb in [&target, &source] {
        assert!(wb.construction().has_image_asset("fill1"));
    }
    for overwrite in [false, true] {
        let mut wb = opened(&recorded(2));
        let mut copy = source.copy_for_insert().unwrap().unwrap();
        wb.insert_objects(&mut copy, overwrite).unwrap();
        let mut both = old.clone();
        for (label, pictures) in &new {
            let label = if overwrite {
                label.clone()
            } else {
                format!("{label}_{{1}}")
            };
            both.insert(label, pictures.clone());
        }
        assert_eq!(all(&wb), both, "{overwrite}: inserted");
        let tags = saved(&wb);
        for (label, expected) in tags_of(&recorded(7)) {
            let label = if overwrite {
                label
            } else {
                format!("{label}_{{1}}")
            };
            assert_eq!(tags[&label], expected, "{overwrite}: {label}");
        }
        assert!(wb.undo());
        assert_eq!(all(&wb), old, "{overwrite}: undone");
        assert!(wb.redo());
        assert_eq!(all(&wb), both, "{overwrite}: redone");
        let file = wb.export_ggb(None).unwrap();
        for (how, wb) in [
            ("restored", restored(&wb)),
            ("reopened", opened(&file)),
            ("restored from a file", restored(&opened(&file))),
        ] {
            assert_eq!(all(&wb), both, "{overwrite}: {how}");
        }
    }
}

/// `CmdFillCells` removes the objects of its cells, so what it puts there has
/// none of their styles.
#[test]
fn a_fill_leaves_no_style_of_the_charts_in_its_cells() {
    let named = |mut tags: BTreeMap<String, Vec<String>>| {
        tags.retain(|_, tags| !tags.is_empty());
        tags
    };
    let expected = named(tags_of(&recorded(24)));
    assert_eq!(expected.keys().collect::<Vec<_>>(), ["bars"]);
    let (wb, lines) = styled(24);
    let before = saved(&wb);
    assert_eq!(before.len(), 4);
    for (copy, mut wb) in copies(wb).into_iter().enumerate() {
        let depth = wb.undo_depth().0;
        for line in &lines {
            wb.run_line(line).unwrap();
        }
        let mut back = Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        for wb in [&wb, &back, &opened(&wb.export_ggb(None).unwrap())] {
            assert_eq!(named(saved(wb)), expected, "{copy}");
        }
        // a fill from a list takes two steps
        while wb.undo_depth().0 > depth {
            assert!(wb.undo());
        }
        assert_eq!(saved(&wb), before, "{copy}: undone");
    }
}
