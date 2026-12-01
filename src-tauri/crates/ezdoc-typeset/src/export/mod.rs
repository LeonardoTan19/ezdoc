//! Stateless exporters turning a `CompiledDocument` into bytes or strings per format.
//! No I/O: writing files and protocol responses belongs to the adapter layer.

pub mod pdf;
pub mod svg;
