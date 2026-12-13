//! Conservative conversion from syntax into the current Formula vocabulary.

mod presentation;
mod scripts;

use std::fmt;

use logifos_model::{
    CarryCell, CarryLocation, ColumnAlign, Crossout, Formula, LabelSide, Length, LengthUnit,
    LineBreakStyle, LongDivStyle, LongDivision, RowAlign, StackAlign, StackRow, TableLines,
    TableStyle, MAX_DEPTH, MAX_NODES,
};

use crate::{Element, MathmlDocument, Node, QualifiedName, MATHML_NAMESPACE};

/// Stable categories for a refused syntax-to-Formula conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformErrorKind {
    /// An element has no representation in the current Formula model.
    UnsupportedElement,
    /// A non-namespace attribute cannot be preserved by Formula.
    UnsupportedAttribute,
    /// An `mo` token is outside the five typed operators.
    UnsupportedOperator,
    /// Comments or character data cannot be represented at this position.
    UnsupportedContent,
    /// A root, token or binary construct has an invalid structure.
    InvalidStructure,
    /// The shared model's depth or node budget was exceeded.
    ResourceLimit,
}

/// A refusal naming the element and its exact location in the syntax tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformError {
    /// Stable failure category.
    pub kind: TransformErrorKind,
    /// Qualified name of the rejected element, or the containing element for text.
    pub element: QualifiedName,
    /// Syntax-tree path, rooted at `/root`. Child indices include all syntax nodes.
    /// Attribute and document-comment paths identify their respective array entries.
    /// This is a tree location, not an original source byte offset.
    pub location: String,
    /// The rejected attribute's qualified name, when applicable.
    pub attribute: Option<Box<QualifiedName>>,
}

impl TransformError {
    /// Maps refusals into the facade's version 1 error vocabulary.
    pub fn code(&self) -> &'static str {
        match self.kind {
            TransformErrorKind::ResourceLimit => "RESOURCE_LIMIT",
            _ => "UNSUPPORTED_SYNTAX",
        }
    }
}

impl fmt::Display for TransformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} for element {} at {}",
            self.kind, self.element.local, self.location
        )?;
        if let Some(attribute) = &self.attribute {
            write!(f, " (attribute {})", attribute.local)?;
        }
        Ok(())
    }
}

impl std::error::Error for TransformError {}

fn refusal(kind: TransformErrorKind, element: &Element, location: &str) -> TransformError {
    TransformError {
        kind,
        element: element.name.clone(),
        location: location.into(),
        attribute: None,
    }
}

fn attribute_value(element: &Element, name: &str) -> Option<String> {
    element
        .attributes
        .iter()
        .find(|attribute| attribute.name.local == name)
        .map(|attribute| attribute.value.clone())
}

/// Transforms a parsed MathML document into the shared Formula model.
///
/// `math` and `mrow` become ordered sequences (including empty or singleton rows).
/// `mi`, `mn` and `mtext` become symbols with their decoded text preserved exactly;
/// Formula has one shared text/identifier class. `mo` trims its boundary
/// whitespace per MathML Core, then accepts the operator dictionary's text —
/// the typed operators, the fences and every non-whitespace operator
/// character — with no substitution or symbol fallback. `mfrac`, `msub`
/// and `msup` require exactly two element operands in source order. `msqrt`
/// wraps every child in one radicand; `mroot` takes base then index and falls
/// back to a row outside its two-child arity. `munder` and `mover` preserve
/// base then script; `munderover` preserves base, underscript then overscript.
/// Under/over elements outside their two- or three-child arity become rows.
/// `mtable` holds `mtr` rows of `mtd` cells (each an anonymous row); loose
/// rows or cells refuse.
///
/// Only XML whitespace between operands is insignificant. Namespace declarations
/// identify names and carry no Formula presentation data. Row-like elements
/// preserve validated `displaystyle` and bounded `scriptlevel` hints; the root
/// also preserves `display`. Grouping elements retain supported font variants
/// and red/blue colors; operators retain named positive `rspace`; over-script
/// constructs retain boolean `accent`; table cells retain centered `columnalign`.
/// These are syntax capabilities; layout may explicitly refuse a retained hint.
/// Other attributes, comments, nested token markup
/// and non-whitespace text
/// outside tokens refuses the entire conversion. No partial tree is returned.
/// `msubsup` preserves base, subscript then superscript, with row semantics at
/// other arities. Multiscripts preserve paired slots and an optional prescript
/// boundary; malformed pairs and nonempty markers refuse typed. `none` is
/// accepted only in multiscript slots. Attribute-free `mspace` and `ms` retain
/// their distinct kinds; dimensions and custom quotes remain unsupported.
/// `mstyle`, `merror`, `mpadded` and `mphantom` preserve their
/// row-like container kinds. `semantics` transforms only its first element;
/// subsequent element subtrees, including annotations and their attributes,
/// are ignored. A missing first element or an annotation first element refuses.
/// Fences, enclosure and standalone annotations remain unsupported.
/// Names in either the MathML namespace or no namespace are accepted.
///
/// Traversal is bounded by the shared model's root-inclusive depth and node
/// limits, also counting syntax text nodes and insignificant whitespace in
/// presentation content. Ignored semantics subtrees are not traversed. These
/// checks apply to manually constructed syntax trees as well as parsed input.
pub fn transform(document: &MathmlDocument) -> Result<Formula, TransformError> {
    // Comments around the root are authoring annotations, not formula
    // content; they carry no Formula representation and drop silently.
    let _ = (&document.before_root, &document.after_root);
    if document.root.name.local != "math" {
        return Err(refusal(
            TransformErrorKind::InvalidStructure,
            &document.root,
            "/root",
        ));
    }
    Transformer { nodes: 0 }.element(&document.root, "/root", 1)
}

struct Transformer {
    nodes: usize,
}

impl Transformer {
    fn visit(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<(), TransformError> {
        if depth > MAX_DEPTH || self.nodes >= MAX_NODES {
            return Err(refusal(
                TransformErrorKind::ResourceLimit,
                element,
                location,
            ));
        }
        self.nodes += 1;
        Ok(())
    }

    /// Collects element operands with insignificant whitespace between them,
    /// the shared rule for row-like elements.
    fn row_like(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Vec<Formula>, TransformError> {
        let mut children = Vec::new();
        for (index, node) in element.children.iter().enumerate() {
            let path = format!("{location}/children/{index}");
            match node {
                Node::Element(child) => {
                    children.push(self.element(child, &path, depth + 1)?);
                }
                Node::Text(text) if text.chars().all(xml_whitespace) => {
                    self.visit(element, &path, depth + 1)?;
                }
                // Core 3.2: character data in a container element is an
                // implied token; it converts like an mi, whitespace and all.
                Node::Text(text) => {
                    self.visit(element, &path, depth + 1)?;
                    children.push(Formula::Symbol(collapse_token_text(text)));
                }
                // Authoring comments between operands annotate the source,
                // not the formula; they drop like the comments around the
                // root and inside tokens.
                Node::Comment(_) => {
                    self.visit(element, &path, depth + 1)?;
                }
            }
        }
        Ok(children)
    }

    fn element(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        // mfenced and menclose consume their own attributes; every other
        // element gets the budget visit and the presentation-attribute
        // validation.
        if !matches!(element.name.local.as_str(), "mfenced" | "menclose") {
            self.check_element(element, location, depth)?;
        } else {
            self.visit(element, location, depth)?;
        }
        let mut style = if matches!(element.name.local.as_str(), "mfenced" | "menclose") {
            logifos_model::PresentationStyle::default()
        } else {
            presentation::attributes(element, location)?
        };
        let formula = self.content(element, location, depth)?;
        // An empty operator paints nothing and carries no spacing, stretch
        // or ceiling; its operator-owned hints drop with the noop instead
        // of wrapping an attributed row the walk would refuse on reparse.
        if matches!(formula, Formula::Sequence(ref children) if children.is_empty()) {
            style.right_space = None;
            style.left_space = None;
            style.stretchy = None;
            style.max_size = None;
            style.movable_limits = None;
            style.symmetric = None;
            style.accent = None;
        }
        // Core 3.2.1: a single-character mi is italic unless mathvariant says
        // otherwise. The default lands here, where mi is still distinguishable
        // from mn and mtext (Formula::Symbol serves all three), and takes the
        // shape an explicit mathvariant="italic" already produces.
        if style.math_variant.is_none() && default_italic_identifier(element, &formula) {
            style.math_variant = Some(logifos_model::MathVariant::Italic);
        }
        if style == logifos_model::PresentationStyle::default() {
            Ok(formula)
        } else {
            Ok(Formula::Styled {
                style,
                content: Box::new(formula),
            })
        }
    }

    /// mpadded (Core 3.3.6.2): the content lays out unchanged and the box
    /// reports the authored metrics. An absent attribute resolves to the
    /// content's own extent, so an mpadded without metrics stays the plain
    /// padded group. A pseudo-unit (`width="2"`) is not a length and stays a
    /// refusal, as every other unparsed attribute does.
    fn mpadded(
        &mut self,
        element: &Element,
        content: Vec<Formula>,
        location: &str,
    ) -> Result<Formula, TransformError> {
        let mut extents = [None; 5];
        for (index, attribute) in element.attributes.iter().enumerate() {
            let slot = match attribute.name.local.as_str() {
                "width" => 0,
                "height" => 1,
                "depth" => 2,
                "lspace" => 3,
                "voffset" => 4,
                _ => continue,
            };
            let length = parse_length(&attribute.value)
                .ok_or_else(|| presentation::attribute_error(element, location, index))?;
            extents[slot] = Some(length);
        }
        let [width, height, depth, left_space, vertical_offset] = extents;
        Ok(if extents.iter().all(Option::is_none) {
            Formula::Padded(content)
        } else {
            Formula::PaddedBox {
                content,
                width,
                height,
                depth,
                left_space,
                vertical_offset,
            }
        })
    }

    /// MathML-3 `<menclose>`: the notation attribute carries verbatim
    /// (space-separated spellings; the MathML-3 default is a box) and the
    /// single visible child wraps. Layout interprets the notation.
    fn menclose(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        // The notation is a whitespace-separated list, read the way XML
        // normalises attribute values: the written list is flattened again
        // when it is read back, so the tree keeps the canonical spelling.
        let notation = element
            .attributes
            .iter()
            .find(|attribute| attribute.name.local == "notation")
            .map(|attribute| {
                attribute
                    .value
                    .split(xml_whitespace)
                    .filter(|token| !token.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .into_boxed_str()
            })
            .unwrap_or_else(|| Box::from("box"));
        let children = self.row_like(element, location, depth)?;
        Ok(Formula::Menclose {
            notation,
            content: Box::new(Formula::Sequence(children)),
        })
    }

    fn content(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        match element.name.local.as_str() {
            "semantics" => self.semantics(element, location, depth),
            "maction" => self.action(element, location, depth),
            // MathML-3's alignment markers name a point and a group for an
            // alignment no Core renderer lays out: MathJax and plurimath
            // read them as empty.
            "malignmark" | "maligngroup" => {
                self.empty_element(element, location, depth)?;
                Ok(Formula::Sequence(Vec::new()))
            }
            "mfenced" => self.mfenced(element, location, depth),
            "menclose" => self.menclose(element, location, depth),
            "mstyle" | "merror" | "mpadded" | "mphantom" => {
                let children = self.row_like(element, location, depth)?;
                if element.name.local == "mpadded" {
                    return self.mpadded(element, children, location);
                }
                Ok(match element.name.local.as_str() {
                    "mstyle" => Formula::Style(children),
                    "merror" => Formula::ErrorGroup(children),
                    _ => Formula::Phantom(children),
                })
            }
            "mmultiscripts" => self.multiscripts(element, location, depth),
            "mspace" => {
                self.empty_element(element, location, depth)?;
                let mut extents = [None; 3];
                for attribute in &element.attributes {
                    let slot = match attribute.name.local.as_str() {
                        "width" => 0,
                        "height" => 1,
                        "depth" => 2,
                        _ => continue,
                    };
                    extents[slot] = parse_length(&attribute.value);
                }
                Ok(Formula::Space(extents[0], extents[1], extents[2]))
            }
            "mi" | "mn" | "mtext" | "mo" | "ms" => self.token(element, location, depth),
            "math" if depth != 1 => Err(refusal(
                TransformErrorKind::UnsupportedElement,
                element,
                location,
            )),
            "math" | "mrow" | "mfrac" | "msub" | "msup" | "msqrt" | "mroot" | "munder"
            | "mover" | "munderover" | "msubsup" => self.construct(element, location, depth),
            "mtable" => {
                let mut rows = Vec::new();
                for (row_index, node) in element.children.iter().enumerate() {
                    let row_path = format!("{location}/children/{row_index}");
                    match node {
                        Node::Element(row)
                            if matches!(row.name.local.as_str(), "mtr" | "mlabeledtr") =>
                        {
                            self.check_element(row, &row_path, depth + 1)?;
                            let mut cells = Vec::new();
                            for (cell_index, cell_node) in row.children.iter().enumerate() {
                                let cell_path = format!("{row_path}/children/{cell_index}");
                                match cell_node {
                                    Node::Element(cell) if cell.name.local.as_str() == "mtd" => {
                                        self.check_element(cell, &cell_path, depth + 2)?;
                                        let children =
                                            self.row_like(cell, &cell_path, depth + 2)?;
                                        let content = Formula::Sequence(children);
                                        let style = presentation::attributes(cell, &cell_path)?;
                                        cells.push(
                                            if style == logifos_model::PresentationStyle::default()
                                            {
                                                content
                                            } else {
                                                Formula::Styled {
                                                    style,
                                                    content: Box::new(content),
                                                }
                                            },
                                        );
                                    }
                                    Node::Text(text) if text.chars().all(xml_whitespace) => {
                                        self.visit(row, &cell_path, depth + 2)?;
                                    }
                                    Node::Comment(_) => {
                                        self.visit(row, &cell_path, depth + 2)?;
                                    }
                                    Node::Text(_) => {
                                        return Err(refusal(
                                            TransformErrorKind::UnsupportedContent,
                                            row,
                                            &cell_path,
                                        ));
                                    }
                                    _ => {
                                        let offending = match cell_node {
                                            Node::Element(cell) => cell,
                                            _ => row,
                                        };
                                        return Err(refusal(
                                            TransformErrorKind::UnsupportedElement,
                                            offending,
                                            &cell_path,
                                        ));
                                    }
                                }
                            }
                            rows.push(cells);
                        }
                        Node::Text(text) if text.chars().all(xml_whitespace) => {
                            self.visit(element, &row_path, depth + 1)?;
                        }
                        Node::Comment(_) => {
                            self.visit(element, &row_path, depth + 1)?;
                        }
                        Node::Text(_) => {
                            return Err(refusal(
                                TransformErrorKind::UnsupportedContent,
                                element,
                                &row_path,
                            ));
                        }
                        _ => {
                            let offending = match node {
                                Node::Element(row) => row,
                                _ => element,
                            };
                            return Err(refusal(
                                TransformErrorKind::UnsupportedElement,
                                offending,
                                &row_path,
                            ));
                        }
                    }
                }
                let mut style = TableStyle::default();
                for attribute in &element.attributes {
                    match attribute.name.local.as_str() {
                        "columnlines" | "rowlines" | "frame" => {
                            // "none" is the default; "solid" and "dashed"
                            // are the other spellings the tree models. The
                            // attribute walk has already refused everything
                            // else.
                            let lines = match attribute.value.as_str() {
                                "solid" => TableLines::Solid,
                                "dashed" => TableLines::Dashed,
                                _ => TableLines::None,
                            };
                            match attribute.name.local.as_str() {
                                "columnlines" => style.column_lines = lines,
                                "rowlines" => style.row_lines = lines,
                                _ => style.frame = lines,
                            }
                        }
                        "columnalign" => {
                            style.column_align = attribute
                                .value
                                .split_whitespace()
                                .filter_map(ColumnAlign::parse)
                                .collect();
                        }
                        "rowalign" => {
                            style.row_align = attribute
                                .value
                                .split_whitespace()
                                .filter_map(RowAlign::parse)
                                .collect();
                        }
                        "rowspacing" => {
                            style.row_spacing = attribute
                                .value
                                .split_whitespace()
                                .filter_map(parse_length)
                                .collect();
                        }
                        "columnspacing" => {
                            style.column_spacing = attribute
                                .value
                                .split_whitespace()
                                .filter_map(parse_length)
                                .collect();
                        }
                        "width" => style.width = parse_length(&attribute.value),
                        "side" => style.side = LabelSide::parse(&attribute.value),
                        _ => {}
                    }
                }
                Ok(Formula::Table(rows, style))
            }
            "mstack" => {
                let align = match attribute_value(element, "stackalign").as_deref() {
                    None => StackAlign::DecimalPoint,
                    Some("left") => StackAlign::Left,
                    Some("center") => StackAlign::Center,
                    Some("right") => StackAlign::Right,
                    Some("decimalpoint") => StackAlign::DecimalPoint,
                    Some(_) => {
                        return Err(refusal(
                            TransformErrorKind::UnsupportedAttribute,
                            element,
                            location,
                        ))
                    }
                };
                let rows = self.stack_children(element, location, depth)?;
                Ok(Formula::Stack(align, rows))
            }
            // Plurimath serializes stacks lossily: its mstack rows flatten
            // into plain mrows, leaving msline/mscarries/none stranded
            // outside any stack. Each keeps its own meaning as a
            // one-row stack.
            "msline" => {
                let position = self.stack_position(element, location)?;
                let length = self.stack_length(element, location)?;
                Ok(Formula::Stack(
                    StackAlign::DecimalPoint,
                    vec![StackRow::Line { position, length }],
                ))
            }
            "mscarries" => {
                let position = self.stack_position(element, location)?;
                let group_crossout = self.stack_crossout(element, location)?;
                let group_location = self.stack_location(element, location)?;
                let mut cells = Vec::new();
                for (carry_index, carry_node) in element.children.iter().enumerate() {
                    let carry_path = format!("{location}/children/{carry_index}");
                    match carry_node {
                        Node::Element(carry) if carry.name.local.as_str() == "mscarry" => {
                            self.check_element(carry, &carry_path, depth + 1)?;
                            let crossout =
                                self.stack_crossout(carry, &carry_path)?.or(group_crossout);
                            let content = match carry.children.first() {
                                Some(Node::Element(inner))
                                    if inner.name.local.as_str() == "none" =>
                                {
                                    let none_path = format!("{carry_path}/children/0");
                                    self.check_element(inner, &none_path, depth + 1)?;
                                    None
                                }
                                Some(Node::Element(inner)) => {
                                    Some(self.element(inner, &carry_path, depth + 1)?)
                                }
                                _ => None,
                            };
                            cells.push(CarryCell {
                                content,
                                crossout,
                                location: self
                                    .stack_location(carry, &carry_path)?
                                    .or(group_location),
                            });
                        }
                        Node::Element(inner) if inner.name.local.as_str() == "none" => {
                            self.check_element(inner, &carry_path, depth + 1)?;
                            cells.push(CarryCell {
                                content: None,
                                crossout: group_crossout,
                                location: group_location,
                            });
                        }
                        Node::Element(inner) => {
                            let cell = self.element(inner, &carry_path, depth + 1)?;
                            cells.push(CarryCell {
                                content: Some(cell),
                                crossout: group_crossout,
                                location: group_location,
                            });
                        }
                        Node::Text(text) if text.chars().all(xml_whitespace) => {
                            self.visit(element, &carry_path, depth + 1)?;
                        }
                        _ => {
                            return Err(refusal(
                                TransformErrorKind::UnsupportedContent,
                                element,
                                &carry_path,
                            ));
                        }
                    }
                }
                Ok(Formula::Stack(
                    StackAlign::DecimalPoint,
                    vec![StackRow::Carries {
                        position,
                        location: group_location,
                        cells,
                    }],
                ))
            }
            // A stranded none paints nothing.
            "none" => {
                self.visit(element, location, depth)?;
                Ok(Formula::Sequence(Vec::new()))
            }
            // MathML-3 long division: the head children compose per style
            // above the working stack.
            "mlongdiv" => {
                let style = match attribute_value(element, "longdivstyle").as_deref() {
                    None | Some("lefttop") => LongDivStyle::Lefttop,
                    Some("stackedleftlinetop") => LongDivStyle::Stackedleftlinetop,
                    Some(_) => {
                        return Err(refusal(
                            TransformErrorKind::UnsupportedAttribute,
                            element,
                            location,
                        ))
                    }
                };
                let mut children = Vec::new();
                let mut stack_rows = Vec::new();
                for (index, node) in element.children.iter().enumerate() {
                    let child_path = format!("{location}/children/{index}");
                    match node {
                        Node::Element(child)
                            if matches!(
                                child.name.local.as_str(),
                                "msrow" | "msline" | "msgroup" | "mscarries"
                            ) =>
                        {
                            self.check_element(child, &child_path, depth + 1)?;
                            let child_rows = self.stack_children(child, &child_path, depth + 1)?;
                            stack_rows.push(Formula::Stack(StackAlign::DecimalPoint, child_rows));
                        }
                        Node::Element(child) => {
                            children.push(self.element(child, &child_path, depth + 1)?);
                        }
                        Node::Text(text) if text.chars().all(xml_whitespace) => {
                            self.visit(element, &child_path, depth + 1)?;
                        }
                        Node::Comment(_) => {
                            self.visit(element, &child_path, depth + 1)?;
                        }
                        Node::Text(_) => {
                            return Err(refusal(
                                TransformErrorKind::UnsupportedContent,
                                element,
                                &child_path,
                            ));
                        }
                    }
                }
                if !stack_rows.is_empty() {
                    children.push(Formula::Stack(
                        StackAlign::DecimalPoint,
                        stack_rows
                            .into_iter()
                            .map(|stack| match stack {
                                Formula::Stack(_, rows) => rows,
                                other => vec![logifos_model::StackRow::Cells {
                                    position: None,
                                    cells: vec![other],
                                }],
                            })
                            .collect::<Vec<Vec<_>>>()
                            .into_iter()
                            .flatten()
                            .collect(),
                    ));
                }
                Ok(Formula::LongDivision(Box::new(LongDivision {
                    style,
                    children,
                })))
            }
            // The corpus carries msgroup outside any mstack; a standalone
            // group keeps its rows as the default-aligned stack.
            "msgroup" => {
                let position = self.stack_position(element, location)?;
                let shift = self.stack_shift(element, location)?;
                let rows = self.stack_children(element, location, depth)?;
                Ok(Formula::Stack(
                    StackAlign::DecimalPoint,
                    vec![StackRow::Group {
                        position,
                        shift,
                        rows,
                    }],
                ))
            }
            _ => Err(refusal(
                TransformErrorKind::UnsupportedElement,
                element,
                location,
            )),
        }
    }

    /// The rows of an `mstack` or `msgroup`: `msrow` is an explicit row,
    /// `msline` a rule row, `msgroup` a shifted subgroup, and any other
    /// element a one-cell row.
    fn stack_children(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Vec<StackRow>, TransformError> {
        let mut rows = Vec::new();
        for (index, node) in element.children.iter().enumerate() {
            let child_path = format!("{location}/children/{index}");
            match node {
                Node::Element(child)
                    if matches!(
                        child.name.local.as_str(),
                        "msrow" | "msline" | "msgroup" | "mscarries"
                    ) =>
                {
                    self.check_element(child, &child_path, depth + 1)?;
                    match child.name.local.as_str() {
                        "msrow" => {
                            let position = self.stack_position(child, &child_path)?;
                            let cells = self.row_like(child, &child_path, depth + 1)?;
                            rows.push(StackRow::Cells { position, cells });
                        }
                        "msline" => {
                            let position = self.stack_position(child, &child_path)?;
                            let length = self.stack_length(child, &child_path)?;
                            rows.push(StackRow::Line { position, length });
                        }
                        "mscarries" => {
                            let position = self.stack_position(child, &child_path)?;
                            let group_crossout = self.stack_crossout(child, &child_path)?;
                            let group_location = self.stack_location(child, &child_path)?;
                            let mut cells = Vec::new();
                            for (carry_index, carry_node) in child.children.iter().enumerate() {
                                let carry_path = format!("{child_path}/children/{carry_index}");
                                match carry_node {
                                    Node::Element(carry)
                                        if carry.name.local.as_str() == "mscarry" =>
                                    {
                                        self.check_element(carry, &carry_path, depth + 2)?;
                                        let crossout = self
                                            .stack_crossout(carry, &carry_path)?
                                            .or(group_crossout);
                                        let content = match carry.children.first() {
                                            Some(Node::Element(inner))
                                                if inner.name.local.as_str() == "none" =>
                                            {
                                                let none_path = format!("{carry_path}/children/0");
                                                self.check_element(inner, &none_path, depth + 2)?;
                                                None
                                            }
                                            Some(Node::Element(inner)) => {
                                                Some(self.element(inner, &carry_path, depth + 2)?)
                                            }
                                            _ => None,
                                        };
                                        let location = self
                                            .stack_location(carry, &carry_path)?
                                            .or(group_location);
                                        cells.push(CarryCell {
                                            content,
                                            crossout,
                                            location,
                                        });
                                    }
                                    Node::Element(inner) if inner.name.local.as_str() == "none" => {
                                        self.check_element(inner, &carry_path, depth + 2)?;
                                        cells.push(CarryCell {
                                            content: None,
                                            crossout: group_crossout,
                                            location: group_location,
                                        });
                                    }
                                    Node::Element(inner) => {
                                        let cell = self.element(inner, &carry_path, depth + 2)?;
                                        cells.push(CarryCell {
                                            content: Some(cell),
                                            crossout: group_crossout,
                                            location: group_location,
                                        });
                                    }
                                    Node::Text(text) if text.chars().all(xml_whitespace) => {
                                        self.visit(child, &carry_path, depth + 2)?;
                                    }
                                    _ => {
                                        return Err(refusal(
                                            TransformErrorKind::UnsupportedContent,
                                            child,
                                            &carry_path,
                                        ));
                                    }
                                }
                            }
                            rows.push(StackRow::Carries {
                                position,
                                location: group_location,
                                cells,
                            });
                        }
                        _ => {
                            let position = self.stack_position(child, &child_path)?;
                            let shift = self.stack_shift(child, &child_path)?;
                            let group = self.stack_children(child, &child_path, depth + 1)?;
                            rows.push(StackRow::Group {
                                position,
                                shift,
                                rows: group,
                            });
                        }
                    }
                }
                Node::Element(child) => {
                    let cell = self.element(child, &child_path, depth + 1)?;
                    rows.push(StackRow::Cells {
                        position: None,
                        cells: vec![cell],
                    });
                }
                Node::Text(text) if text.chars().all(xml_whitespace) => {
                    self.visit(element, &child_path, depth + 1)?;
                }
                // Core 3.2: character data in a container element is an
                // implied token cell, with the token whitespace processing.
                Node::Text(text) => {
                    self.visit(element, &child_path, depth + 1)?;
                    rows.push(StackRow::Cells {
                        position: None,
                        cells: vec![Formula::Symbol(collapse_token_text(text))],
                    });
                }
                Node::Comment(_) => {
                    self.visit(element, &child_path, depth + 1)?;
                }
            }
        }
        Ok(rows)
    }

    fn stack_position(
        &self,
        element: &Element,
        location: &str,
    ) -> Result<Option<i32>, TransformError> {
        match attribute_value(element, "position").as_deref() {
            None => Ok(None),
            Some(value) => value
                .parse::<i32>()
                .map(Some)
                .map_err(|_| refusal(TransformErrorKind::UnsupportedAttribute, element, location)),
        }
    }

    fn stack_crossout(
        &self,
        element: &Element,
        location: &str,
    ) -> Result<Option<Crossout>, TransformError> {
        match attribute_value(element, "crossout").as_deref() {
            None => Ok(None),
            Some("none") => Ok(None),
            Some("updiagonalstrike") => Ok(Some(Crossout::Updiagonal)),
            Some("downdiagonalstrike") => Ok(Some(Crossout::Downdiagonal)),
            Some("verticalstrike") => Ok(Some(Crossout::Vertical)),
            Some("horizontalstrike") => Ok(Some(Crossout::Horizontal)),
            Some(_) => Err(refusal(
                TransformErrorKind::UnsupportedAttribute,
                element,
                location,
            )),
        }
    }

    fn stack_location(
        &self,
        element: &Element,
        location: &str,
    ) -> Result<Option<CarryLocation>, TransformError> {
        match attribute_value(element, "location").as_deref() {
            None => Ok(None),
            Some("n") => Ok(Some(CarryLocation::N)),
            Some("nw") => Ok(Some(CarryLocation::Nw)),
            Some("ne") => Ok(Some(CarryLocation::Ne)),
            Some("w") => Ok(Some(CarryLocation::W)),
            Some("e") => Ok(Some(CarryLocation::E)),
            Some("s") => Ok(Some(CarryLocation::S)),
            Some("sw") => Ok(Some(CarryLocation::Sw)),
            Some("se") => Ok(Some(CarryLocation::Se)),
            Some(_) => Err(refusal(
                TransformErrorKind::UnsupportedAttribute,
                element,
                location,
            )),
        }
    }

    fn stack_length(
        &self,
        element: &Element,
        location: &str,
    ) -> Result<Option<i32>, TransformError> {
        match attribute_value(element, "length").as_deref() {
            None => Ok(None),
            Some(value) => value
                .parse::<i32>()
                .map(Some)
                .map_err(|_| refusal(TransformErrorKind::UnsupportedAttribute, element, location)),
        }
    }

    fn stack_shift(
        &self,
        element: &Element,
        location: &str,
    ) -> Result<Option<i32>, TransformError> {
        match attribute_value(element, "shift").as_deref() {
            None => Ok(None),
            Some(value) => value
                .parse::<i32>()
                .map(Some)
                .map_err(|_| refusal(TransformErrorKind::UnsupportedAttribute, element, location)),
        }
    }

    fn semantics(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        let mut first = None;
        for (index, node) in element.children.iter().enumerate() {
            let path = format!("{location}/children/{index}");
            match node {
                Node::Element(child) if first.is_none() => {
                    if matches!(child.name.local.as_str(), "annotation" | "annotation-xml") {
                        return Err(refusal(TransformErrorKind::InvalidStructure, child, &path));
                    }
                    first = Some(self.element(child, &path, depth + 1)?);
                }
                Node::Element(_) => {}
                Node::Text(text) if text.chars().all(xml_whitespace) => {
                    self.visit(element, &path, depth + 1)?;
                }
                Node::Comment(_) => {
                    self.visit(element, &path, depth + 1)?;
                }
                Node::Text(_) => {
                    return Err(refusal(
                        TransformErrorKind::UnsupportedContent,
                        element,
                        &path,
                    ));
                }
            }
        }
        first.ok_or_else(|| refusal(TransformErrorKind::InvalidStructure, element, location))
    }

    /// MathML-3 3.7.1: an action shows the child its `selection` names - the
    /// first by default, and the first again for an index that names no
    /// child. The other children are the interaction's alternative states;
    /// they are not traversed, like the annotations of a semantics element.
    fn action(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        let selected = attribute_value(element, "selection")
            .map(|value| {
                value
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|&index| index > 0)
            })
            .unwrap_or(Some(1))
            .ok_or_else(|| refusal(TransformErrorKind::UnsupportedAttribute, element, location))?;
        let count = element
            .children
            .iter()
            .filter(|node| matches!(node, Node::Element(_)))
            .count();
        // An index that names no child selects the first.
        let selected = if selected > count { 1 } else { selected };
        let mut index = 0;
        for (position, node) in element.children.iter().enumerate() {
            let path = format!("{location}/children/{position}");
            match node {
                Node::Element(child) => {
                    index += 1;
                    if index == selected {
                        return self.element(child, &path, depth + 1);
                    }
                }
                Node::Text(text) if text.chars().all(xml_whitespace) => {
                    self.visit(element, &path, depth + 1)?;
                }
                Node::Comment(_) => {
                    self.visit(element, &path, depth + 1)?;
                }
                Node::Text(_) => {
                    return Err(refusal(
                        TransformErrorKind::UnsupportedContent,
                        element,
                        &path,
                    ));
                }
            }
        }
        Ok(Formula::Sequence(Vec::new()))
    }

    fn check_element(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<(), TransformError> {
        self.visit(element, location, depth)?;
        if !matches!(
            element.name.namespace.as_deref(),
            None | Some(MATHML_NAMESPACE)
        ) {
            return Err(refusal(
                TransformErrorKind::UnsupportedElement,
                element,
                location,
            ));
        }
        presentation::attributes(element, location)?;
        Ok(())
    }

    fn construct(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        let children = self.row_like(element, location, depth)?;
        match element.name.local.as_str() {
            "math" | "mrow" => Ok(Formula::Sequence(children)),
            "munder" | "mover" | "munderover" | "msubsup" => {
                let arity = if matches!(element.name.local.as_str(), "munderover" | "msubsup") {
                    3
                } else {
                    2
                };
                if children.len() != arity {
                    if presentation::attributes(element, location)?
                        .accent
                        .is_some()
                    {
                        return Err(refusal(
                            TransformErrorKind::InvalidStructure,
                            element,
                            location,
                        ));
                    }
                    // MathML Core 3.4.1 and 3.4.2 use rows at other arities.
                    return Ok(Formula::Sequence(children));
                }
                let mut children = children.into_iter();
                let base = Box::new(children.next().unwrap());
                let script = Box::new(children.next().unwrap());
                Ok(match element.name.local.as_str() {
                    "munder" => Formula::Under(base, script),
                    "mover" => Formula::Over(base, script),
                    "msubsup" => Formula::SubSup(base, script, Box::new(children.next().unwrap())),
                    _ => Formula::UnderOver(base, script, Box::new(children.next().unwrap())),
                })
            }
            "msqrt" => Ok(Formula::Sqrt(Box::new(Formula::Sequence(children)))),
            "mroot" if children.len() == 2 => {
                let mut children = children.into_iter();
                let base = children.next().unwrap();
                let index = children.next().unwrap();
                Ok(Formula::Root(Box::new(base), Box::new(index)))
            }
            _ => {
                // Core 3.3.3: mroot outside its two-child arity lays
                // out as a row.
                if element.name.local.as_str() == "mroot" {
                    return Ok(Formula::Sequence(children));
                }
                let [first, second]: [Formula; 2] = children.try_into().map_err(|_| {
                    refusal(TransformErrorKind::InvalidStructure, element, location)
                })?;
                let pair = (Box::new(first), Box::new(second));
                Ok(match element.name.local.as_str() {
                    // Core 3.3.2: an mfraction is a fraction whose
                    // linethickness hint the layout owns. Bevelled is the
                    // MathML 3 diagonal layout, kept as its own variant.
                    "mfrac" if attribute_value(element, "bevelled").as_deref() == Some("true") => {
                        Formula::Bevelled(pair.0, pair.1)
                    }
                    // The fraction's linethickness stays with the layout
                    // batch (the wire test records the decision): the
                    // ruleless variant enters only through LaTeX.
                    "mfrac" | "mfraction" => Formula::Fraction(pair.0, pair.1),
                    "msub" => Formula::Subscript(pair.0, pair.1),
                    _ => Formula::Superscript(pair.0, pair.1),
                })
            }
        }
    }

    /// MathML 3.3.8's equivalence: an mfenced element is a row carrying
    /// the open fence, the children separated by the separators, and the
    /// close fence. Empty attribute values omit their fence; the separator
    /// list cycles.
    fn mfenced(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        let attribute = |name: &str| {
            element
                .attributes
                .iter()
                .find(|attribute| {
                    attribute.name.namespace.is_none() && attribute.name.local == name
                })
                .map(|attribute| attribute.value.clone())
        };
        let (open, close, separators) = (
            attribute("open").unwrap_or_else(|| "(".into()),
            attribute("close").unwrap_or_else(|| ")".into()),
            attribute("separators").unwrap_or_else(|| ",".into()),
        );
        // The open/close/separators attributes are consumed below; the
        // presentation-attribute check does not apply to this element.
        self.visit(element, location, depth)?;
        let children = self.row_like(element, location, depth)?;
        let mut sequence = Vec::with_capacity(children.len() * 2 + 2);
        // Core 3.2.4 governs the expanded fences like any operator: the
        // dictionary tunes spacing and does not gate acceptance, and the
        // token whitespace processing applies, since the written `mo` is
        // collapsed again when it is read back.
        let open = collapse_token_text(&open);
        let close = collapse_token_text(&close);
        if !open.is_empty() {
            sequence.push(Formula::Operator(open.to_owned()));
        }
        for (index, child) in children.into_iter().enumerate() {
            if index > 0 {
                let separator = if separators.is_empty() {
                    None
                } else {
                    Some(
                        separators
                            .chars()
                            .nth((index - 1) % separators.chars().count())
                            .expect("a nonempty separator list has a character"),
                    )
                };
                if let Some(separator) = separator {
                    // An XML-whitespace separator character would trim away
                    // at the operator token (Core 3.2.4), so no spelling
                    // could write it back; it paints nothing and drops.
                    if !xml_whitespace(separator) {
                        sequence.push(Formula::Operator(separator.to_string()));
                    }
                }
            }
            sequence.push(child);
        }
        if !close.is_empty() {
            sequence.push(Formula::Operator(close.to_owned()));
        }
        Ok(Formula::Sequence(sequence))
    }

    fn token(
        &mut self,
        element: &Element,
        location: &str,
        depth: usize,
    ) -> Result<Formula, TransformError> {
        let mut text = String::new();
        for (index, node) in element.children.iter().enumerate() {
            let path = format!("{location}/children/{index}");
            match node {
                Node::Text(value) => {
                    self.visit(element, &path, depth + 1)?;
                    text.push_str(value);
                }
                Node::Element(child) => {
                    return Err(refusal(TransformErrorKind::InvalidStructure, child, &path));
                }
                // Comments inside a text token annotate its characters and
                // carry no Formula meaning; ms stays a literal (the comment
                // drops, the characters remain exact) and an element with
                // no text content model refuses.
                Node::Comment(_) => {
                    self.visit(element, &path, depth + 1)?;
                }
            }
        }
        if element.name.local == "ms" {
            // Core 3.2.3: lquote/rquote are the literal's quote
            // characters; the default is the quotation mark.
            return Ok(Formula::StringLiteral {
                text,
                left_quote: attribute_value(element, "lquote"),
                right_quote: attribute_value(element, "rquote"),
            });
        }
        // Token text collapses per MathML Core before anything consults a
        // glyph: `ms` above is the one literal exception.
        let collapsed = collapse_token_text(&text);
        if element.name.local != "mo" {
            return Ok(Formula::Symbol(collapsed));
        }
        let trimmed = collapsed.trim_matches(xml_whitespace);
        // MathML 3 linebreaking: an mo carrying linebreak="newline" splits
        // the row, whether or not it also carries operator content.
        if attribute_value(element, "linebreak").as_deref() == Some("newline") {
            let content = if trimmed.is_empty() {
                None
            } else {
                Some(Box::new(Formula::Operator(trimmed.to_owned())))
            };
            return Ok(Formula::LineBreak {
                content,
                style: linebreak_style(element, location)?,
            });
        }
        if trimmed.is_empty() {
            // An operator with no content paints nothing and carries no
            // spacing of its own — plurimath serializes its operator rspace
            // stamp as an empty mo — so it is a no-op token, not an
            // unsupported operator.
            return Ok(Formula::Sequence(Vec::new()));
        }
        // Core 3.2.4: any mo text the operator dictionary lacks still
        // renders with the default spacing class — the dictionary only
        // tunes spacing, it does not gate acceptance. A text the wire's
        // operator table carries under another spelling canonicalizes to
        // that spelling, so a native formula renders and re-encodes exactly
        // like its wire form: the ASCII hyphen is plurimath's Minus, whose
        // spelling is the minus sign (rs#155b).
        let operator = logifos_model::canonical_operator_spelling(trimmed).unwrap_or(trimmed);
        Ok(Formula::Operator(operator.to_owned()))
    }
}

fn xml_whitespace(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n')
}

/// Core 3.2.1: an `mi` whose collapsed text is exactly one character takes
/// the italic mathvariant by default; longer identifiers stay upright, and
/// so do mn, mtext, mo, ms and the character data a container implies.
fn default_italic_identifier(element: &Element, content: &Formula) -> bool {
    element.name.local == "mi"
        && matches!(content, Formula::Symbol(text) if text.chars().count() == 1)
}

/// MathML Core's token-element whitespace processing: every whitespace run
/// collapses to one space and boundary whitespace drops, so a newline in
/// token text never reaches the glyph gate (no face carries a U+000A
/// glyph). Variation selectors ride along as styling hints the engine
/// cannot act on and drop with the base character kept.
fn collapse_token_text(text: &str) -> String {
    let stripped: String = text
        .chars()
        .filter(|character| !matches!(character, '\u{fe00}'..='\u{fe0f}'))
        .collect();
    let mut collapsed = String::with_capacity(stripped.len());
    let mut pending_space = false;
    for character in stripped.chars() {
        if xml_whitespace(character) {
            pending_space = !collapsed.is_empty();
        } else {
            if pending_space {
                collapsed.push(' ');
                pending_space = false;
            }
            collapsed.push(character);
        }
    }
    collapsed
}

/// The `linebreakstyle` spelling an explicit break carries; the MathML 3
/// default is `before`, and the structural spellings are the only ones the
/// tree models (`infix`/`midpoint` refuse).
fn linebreak_style(element: &Element, location: &str) -> Result<LineBreakStyle, TransformError> {
    match attribute_value(element, "linebreakstyle").as_deref() {
        None | Some("before") => Ok(LineBreakStyle::Before),
        Some("after") => Ok(LineBreakStyle::After),
        Some(_) => Err(refusal(
            TransformErrorKind::UnsupportedAttribute,
            element,
            location,
        )),
    }
}

/// Parses a CSS <length-percentage>; invalid values are treated as absent
/// per Core's error handling, and percentages resolve to zero extents.
fn parse_length(value: &str) -> Option<Length> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let value: f64 = number.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let unit = match unit {
        "em" => LengthUnit::Em,
        "ex" => LengthUnit::Ex,
        "px" => LengthUnit::Px,
        "pt" => LengthUnit::Pt,
        "%" => LengthUnit::Percent,
        "0" => LengthUnit::Px,
        _ => return None,
    };
    Some(Length { value, unit })
}
