//! Reference renderer (`renderer`) and canonical platform-neutral projection (`projection`, `§14`).

pub mod projection;
pub mod renderer;

pub use projection::{
    build_projection, encode_projection_canonical, format_marker_ascii, pretty_print_projection,
    ProjectedBlockView, ProjectedIslandView, ProjectedStyleSpan, ProjectedWidgetView,
    RenderProjection,
};
pub use renderer::ReferenceRenderer;
