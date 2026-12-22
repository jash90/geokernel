//! Built-in widget icon names. These paths address application resources,
//! so loading one never reads from the filesystem or from the network.

use crate::export::FillImage;
use geo_kernel::kernel::image::RasterAsset;
use std::sync::{Arc, OnceLock};

struct Icon {
    name: &'static str,
    path: &'static str,
    asset: OnceLock<Option<Arc<RasterAsset>>>,
}

const fn icon(name: &'static str, path: &'static str) -> Icon {
    Icon {
        name,
        path,
        asset: OnceLock::new(),
    }
}

static ICONS: [Icon; 25] = [
    icon("pause", "M9 5V19M15 5V19"),
    icon("play", "M8 5L19 12L8 19Z"),
    icon("stop", "M6 6H18V18H6Z"),
    icon("replay", "M5 10A7 7 0 1 1 7 17M5 4V10H11"),
    icon("skip_next", "M5 5L15 12L5 19ZM18 5V19"),
    icon("skip_previous", "M19 5L9 12L19 19ZM6 5V19"),
    icon(
        "loop",
        "M4 10V6H18L15 3M18 6L15 9M20 14V18H6L9 15M6 18L9 21",
    ),
    icon(
        "zoom_in",
        "M14 14L20 20M16 10A6 6 0 1 1 4 10A6 6 0 0 1 16 10M7 10H13M10 7V13",
    ),
    icon(
        "zoom_out",
        "M14 14L20 20M16 10A6 6 0 1 1 4 10A6 6 0 0 1 16 10M7 10H13",
    ),
    icon("close", "M6 6L18 18M6 18L18 6"),
    icon("arrow_upward", "M5 12L12 5L19 12M12 5V19"),
    icon("arrow_downward", "M5 12L12 19L19 12M12 19V5"),
    icon("arrow_backward", "M12 5L5 12L12 19M5 12H19"),
    icon("arrow_forward", "M12 5L19 12L12 19M19 12H5"),
    icon("fast_forward", "M4 6L12 12L4 18ZM13 6L21 12L13 18Z"),
    icon("fast_rewind", "M20 6L12 12L20 18ZM11 6L3 12L11 18Z"),
    icon("zoom_to_fit", "M4 9V4H9M15 4H20V9M20 15V20H15M9 20H4V15"),
    icon(
        "center_view",
        "M12 3V8M12 16V21M3 12H8M16 12H21M17 12A5 5 0 1 1 7 12A5 5 0 0 1 17 12",
    ),
    icon("help", "M8 8A4 4 0 0 1 16 8C16 11 12 11 12 15M12 18V19"),
    icon(
        "settings",
        "M4 7H20M4 12H20M4 17H20M8 5V9M16 10V14M11 15V19",
    ),
    icon("undo", "M9 5L4 10L9 15M4 10H15A5 5 0 0 1 15 20"),
    icon("redo", "M15 5L20 10L15 15M20 10H9A5 5 0 0 0 9 20"),
    icon("remove", "M5 12H19"),
    icon("add", "M5 12H19M12 5V19"),
    icon("check_mark", "M5 12L10 17L19 7"),
];

/// Draws a native replacement for a known resource name.
pub fn asset(name: &str) -> Option<Arc<RasterAsset>> {
    let path = name.strip_prefix(FillImage::INTERNAL_ROOT)?;
    let icon = if path == "/common/icons/svg/web/matDesignIcons/av/plusMenu/add.svg" {
        ICONS.iter().find(|icon| icon.name == "add")?
    } else {
        let name = path
            .strip_prefix("/common/icons/svg/common/")?
            .strip_suffix(".svg")?;
        ICONS
            .iter()
            .find(|icon| icon.name == name && name != "add")?
    };
    icon.asset
        .get_or_init(|| {
            let path = icon.path;
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#000"><path d="{path}" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            );
            RasterAsset::decode_icon(svg.into_bytes()).ok().map(Arc::new)
        })
        .clone()
}
