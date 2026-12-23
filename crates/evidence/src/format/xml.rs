//! XML that a test runner wrote. Test names and messages come from the code under test, so all of
//! it may be hostile.

use roxmltree::{Document, Node, ParsingOptions};

pub fn parse(s: &str) -> Result<Document<'_>, String> {
    // Coverage tools name a DTD, which is not fetched. Entities of its own are not expanded far.
    let options = ParsingOptions { allow_dtd: true, nodes_limit: 5_000_000, ..ParsingOptions::default() };
    Document::parse_with_options(s, options).map_err(|e| format!("This is not complete XML: {e}."))
}
/// All the text inside, wherever it is.
pub fn text(n: Node) -> String {
    n.descendants().filter(Node::is_text).filter_map(|t| t.text()).collect()
}
pub fn named<'a, 'i: 'a>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.descendants().filter(move |c| c.is_element() && c.tag_name().name() == name)
}
