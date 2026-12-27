// Resource names and chooser order follow GeoGebra, commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/FillingPanelD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/util/ImageManagerD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/util/GuiResourcesD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Preset pictures for the filling panel, SetImage and saved files.
//! The artwork is Google Material Icons (Apache 2.0). See
//! assets/material-icons/README.md. These names are never file paths to open.

use geo_kernel::kernel::image::RasterAsset;
use std::sync::{Arc, OnceLock};

pub struct Icon {
    /// Name accepted by SetImage.
    pub name: &'static str,
    /// Resource name written to a construction.
    pub path: &'static str,
    svg: &'static [u8],
    asset: OnceLock<Option<Arc<RasterAsset>>>,
}

impl Icon {
    pub fn asset(&self) -> Option<Arc<RasterAsset>> {
        self.raster().cloned()
    }

    fn raster(&self) -> Option<&Arc<RasterAsset>> {
        self.asset
            .get_or_init(|| {
                RasterAsset::decode_icon(self.svg.to_vec())
                    .ok()
                    .map(Arc::new)
            })
            .as_ref()
    }
}

macro_rules! icon {
    ($name:literal, $path:literal, $asset:literal) => {
        Icon {
            name: $name,
            path: concat!("/org/geogebra/common/icons/svg/", $path, ".svg"),
            svg: include_bytes!(concat!("../assets/material-icons/", $asset, ".svg")),
            asset: OnceLock::new(),
        }
    };
}

/// FillingPanelD.createImagePanel, following the empty selection.
pub static ICONS: [Icon; 25] = [
    icon!("play", "common/play", "play_arrow"),
    icon!("pause", "common/pause", "pause"),
    icon!("stop", "common/stop", "stop"),
    icon!("fast_rewind", "common/fast_rewind", "fast_rewind"),
    icon!("fast_forward", "common/fast_forward", "fast_forward"),
    icon!("skip_previous", "common/skip_previous", "skip_previous"),
    icon!("skip_next", "common/skip_next", "skip_next"),
    icon!("loop", "common/loop", "loop"),
    icon!("replay", "common/replay", "replay"),
    icon!("undo", "common/undo", "undo"),
    icon!("redo", "common/redo", "redo"),
    icon!("arrow_up", "common/arrow_upward", "arrow_upward"),
    icon!("arrow_down", "common/arrow_downward", "arrow_downward"),
    icon!("arrow_back", "common/arrow_backward", "arrow_back"),
    icon!("arrow_forward", "common/arrow_forward", "arrow_forward"),
    icon!("remove", "common/remove", "remove"),
    icon!("add", "web/matDesignIcons/av/plusMenu/add", "add"),
    icon!("check_mark", "common/check_mark", "check"),
    icon!("close", "common/close", "close"),
    icon!("zoom_out", "common/zoom_out", "zoom_out"),
    icon!("zoom_in", "common/zoom_in", "zoom_in"),
    icon!("zoom_to_fit", "common/zoom_to_fit", "zoom_out_map"),
    icon!("center_view", "common/center_view", "my_location"),
    icon!("help", "common/help", "help"),
    icon!("settings", "common/settings", "settings"),
];

/// Resource metadata for a widget from another construction. Desktop can
/// save images outside the preset menu. Keep the name, never fetch or open
/// it. Only a listed preset can supply pixels.
pub(crate) fn resource_name(path: &str) -> bool {
    let Some(relative) = path.strip_prefix("/org/geogebra/") else {
        return false;
    };
    (relative.starts_with("common/") || relative.starts_with("desktop/"))
        && [".svg", ".png", ".gif", ".jpg"]
            .iter()
            .any(|suffix| relative.ends_with(suffix))
        && relative.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'&'))
        })
}

pub fn find(path: &str) -> Option<&'static Icon> {
    ICONS.iter().find(|icon| icon.path == path)
}

pub fn raster(path: &str) -> Option<&'static Arc<RasterAsset>> {
    find(path)?.raster()
}

pub(crate) fn asset(path: &str) -> Option<Arc<RasterAsset>> {
    raster(path).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn desktop_picture_paths_load_distinct_tintable_symbols() {
        let mut masks = BTreeSet::new();
        for path in [
            "/org/geogebra/common/icons/svg/common/play.svg",
            "/org/geogebra/common/icons/svg/common/pause.svg",
            "/org/geogebra/common/icons/svg/common/stop.svg",
            "/org/geogebra/common/icons/svg/common/fast_rewind.svg",
            "/org/geogebra/common/icons/svg/common/fast_forward.svg",
            "/org/geogebra/common/icons/svg/common/skip_previous.svg",
            "/org/geogebra/common/icons/svg/common/skip_next.svg",
            "/org/geogebra/common/icons/svg/common/loop.svg",
            "/org/geogebra/common/icons/svg/common/replay.svg",
            "/org/geogebra/common/icons/svg/common/undo.svg",
            "/org/geogebra/common/icons/svg/common/redo.svg",
            "/org/geogebra/common/icons/svg/common/arrow_upward.svg",
            "/org/geogebra/common/icons/svg/common/arrow_downward.svg",
            "/org/geogebra/common/icons/svg/common/arrow_backward.svg",
            "/org/geogebra/common/icons/svg/common/arrow_forward.svg",
            "/org/geogebra/common/icons/svg/common/remove.svg",
            "/org/geogebra/common/icons/svg/web/matDesignIcons/av/plusMenu/add.svg",
            "/org/geogebra/common/icons/svg/common/check_mark.svg",
            "/org/geogebra/common/icons/svg/common/close.svg",
            "/org/geogebra/common/icons/svg/common/zoom_out.svg",
            "/org/geogebra/common/icons/svg/common/zoom_in.svg",
            "/org/geogebra/common/icons/svg/common/zoom_to_fit.svg",
            "/org/geogebra/common/icons/svg/common/center_view.svg",
            "/org/geogebra/common/icons/svg/common/help.svg",
            "/org/geogebra/common/icons/svg/common/settings.svg",
        ] {
            let image = asset(path).expect(path);
            assert!(Arc::ptr_eq(&image, &asset(path).unwrap()));
            assert_eq!(image.size(), [24, 24]);
            let painted = image.button_svg_pixels([23, 118, 219]).expect(path);
            let mut opaque = false;
            for (plain, pixel) in image
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(painted.as_chunks::<4>().0)
            {
                assert_eq!(plain[3], pixel[3], "{path}");
                if pixel[3] == 255 {
                    opaque = true;
                    assert_eq!(&pixel[..3], &[23, 118, 219], "{path}");
                }
            }
            assert!(opaque, "{path}");
            assert!(masks.insert(painted), "{path}");
        }
        let play = asset("/org/geogebra/common/icons/svg/common/play.svg").unwrap();
        assert_eq!(play.rgba()[(12 * 24 + 11) * 4 + 3], 255);
    }

    #[test]
    fn other_resource_names_are_passive_metadata_only() {
        let path = "/org/geogebra/common/icons/svg/web/toolIcons/mode_point.svg";
        assert!(resource_name(path));
        assert!(asset(path).is_none());
        assert!(ICONS.iter().all(|icon| resource_name(icon.path)));
        for path in [
            "/org/geogebra/common/../other.svg",
            "/org/geogebra/common//other.svg",
            "/org/geogebra/common/other.svg?x",
            "/org/geogebra/common/other.html",
            "/org/geogebra/common/images/%2e%2e/item.svg",
            "/org/geogebra.local/common/icons/test.svg",
            "https://example.org/test.svg",
        ] {
            assert!(!resource_name(path), "{path}");
        }
    }

    #[test]
    fn an_unknown_resource_is_never_an_external_file() {
        for path in [
            "/org/geogebra/common/icons/svg/common/add.svg",
            "/org/geogebra/common/icons/svg/common/pause.svg?cache",
            "/org/geogebra/common/icons/svg/common/../play.svg",
            "play.svg",
            "https://example.org/play.svg",
        ] {
            assert!(asset(path).is_none());
        }
    }
}
