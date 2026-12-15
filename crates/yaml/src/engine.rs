//! YAML Format Engine adhering to OCP and DIP.

use babbel_core::{BabbelError, FormatEngine, FormatOptions, Value, io::IDestination};

/// YAML format engine implementing [`FormatEngine`].
#[derive(Debug, Default, Clone, Copy)]
pub struct YamlEngine;

impl FormatEngine for YamlEngine {
    fn format_id(&self) -> &'static str {
        "yaml"
    }

    fn mime_type(&self) -> &'static str {
        "application/yaml"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["yaml", "yml"]
    }

    fn parse_str(&self, input: &str) -> Result<Value, BabbelError> {
        let mut yaml_src = crate::io::sources::buffer::SliceBuffer::new(input.as_bytes());
        let node = crate::parser::document::parse(&mut yaml_src)?;
        Ok(Value::from(node))
    }

    #[cfg(feature = "alloc")]
    fn parse_documents(&self, input: &str) -> Result<alloc::vec::Vec<Value>, BabbelError> {
        let mut yaml_src = crate::io::sources::buffer::SliceBuffer::new(input.as_bytes());
        let node = crate::parser::document::parse(&mut yaml_src)?;
        match node {
            crate::nodes::node::Node::Documents(docs)
            | crate::nodes::node::Node::Document(docs) => {
                Ok(docs.into_iter().map(Value::from).collect())
            }
            single => Ok(alloc::vec![Value::from(single)]),
        }
    }

    fn serialize(
        &self,
        value: &Value,
        destination: &mut dyn IDestination,
        options: &FormatOptions,
    ) -> Result<(), BabbelError> {
        let indent = if options.pretty { options.indent } else { 0 };
        value.serialize_yaml(destination, indent);
        Ok(())
    }
}
