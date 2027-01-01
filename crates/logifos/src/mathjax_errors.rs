//! MathJax's recovery from malformed MathML under the `mathjax` profile
//! (rs#315).
//!
//! MathJax verifies the compiled MathML tree (`MmlTree.verifyTree` with
//! `verifyDefaults`: `checkArity`, `checkMathvariants`, `fixMtables`,
//! `fixMmultiscripts` and `fullErrors: false`) and replaces a malformed
//! element with an `<merror>` box whose `mtext` child is the element's
//! kind name — the message itself rides the merror's `title` (for an arity
//! violation, `Wrong number of children for "mroot" node`). The conversion
//! cannot see the violation: `<mroot></mroot>` becomes a `Root` with two
//! null parameters, which lays out as an empty radical instead of the
//! error box. This pass reads the source and rewrites every element
//! MathJax replaces to `<merror><mtext>KIND</mtext></merror>`, which the
//! conversion carries as `Math::Function::Merror` around a
//! `Math::Function::Text` token; the layout renders that merror under the
//! mathjax profile with MathJax's error box geometry and paint (rs#315).
//!
//! The rules are MathJax 4.1.3's:
//!
//! - an arity violation: `mfrac`, `mroot`, `msub`, `msup`, `munder`,
//!   `mover` demand exactly two children, `msubsup`, `munderover` exactly
//!   three, and `maction`, `mmultiscripts`, `mlabeledtr`, `semantics` at
//!   least one (`msqrt`, `merror`, `menclose`, `mtd` and the rows take any
//!   number: an empty `msqrt` is a radical with an empty radicand, as
//!   MathJax lays it out);
//! - an explicit `mathvariant` outside MathJax's vocabulary (the 4.1.3
//!   `_s` set, `inital` misspelling included; the value is not trimmed);
//! - an `mtr` or `mlabeledtr` whose parent is not `mtable`, and an `mtd`
//!   whose parent is not `mtr`, `mlabeledtr` or `mtable` (MathJax's
//!   `fixMtables` re-parents an `mtd` directly under an `mtable` into a
//!   synthetic row before the check);
//! - an `mprescripts` or `none` outside an `mmultiscripts`, and an
//!   `mprescripts` after the first inside one (`mprescripts can only
//!   appear once in mmultiscripts`);
//! - a `math` nested in another `math` (`Improper nesting of math tags`).
//!
//! An outer replacement hides everything inside it, as in MathJax, where
//! the outer `mError` detaches the subtree before its children verify. The
//! content of `annotation` / `annotation-xml` is XML, not MathML, and is
//! not verified (the annotation element's own attributes are). A
//! replacement inside an `mtable` or an `mtr`/`mlabeledtr` is wrapped in
//! the synthetic row and cell MathJax's `fixMtables` builds around a loose
//! child: the conversion keeps only rows in a table and only cells in a
//! row, so a bare `merror` there would be dropped.

use crate::mathjax_source::{scan, Token};

/// MathJax's `arity` for the elements whose exact child count `verifyTree`
/// checks (`MmlNode.arity`): a count other than the given one is an error.
const ARITY: [(&str, usize); 8] = [
    ("mfrac", 2),
    ("mroot", 2),
    ("msub", 2),
    ("msup", 2),
    ("msubsup", 3),
    ("munder", 2),
    ("mover", 2),
    ("munderover", 3),
];

/// MathJax's arity-1 elements: an empty one is the error, extra children
/// are allowed (`1 === arity && 0 === childNodes.length`).
const AT_LEAST_ONE: [&str; 4] = ["maction", "mmultiscripts", "mlabeledtr", "semantics"];

/// The `mathvariant` values MathJax's `verifyAttributes` accepts (the
/// 4.1.3 bundle's `_s` set, with its `inital` spelling).
const VARIANTS: [&str; 18] = [
    "normal",
    "bold",
    "italic",
    "bold-italic",
    "double-struck",
    "fraktur",
    "bold-fraktur",
    "script",
    "bold-script",
    "sans-serif",
    "bold-sans-serif",
    "sans-serif-italic",
    "sans-serif-bold-italic",
    "monospace",
    "inital",
    "tailed",
    "looped",
    "stretched",
];

struct Frame {
    name: String,
    /// Byte offset of the element's `<`.
    start: usize,
    mathvariant: Option<String>,
    children: usize,
    /// Inside an `annotation`/`annotation-xml` subtree: XML, not MathML.
    in_annotation: bool,
    math_ancestor: bool,
    seen_mprescripts: bool,
    parent_name: Option<String>,
    duplicate_mprescripts: bool,
}

struct Finding {
    start: usize,
    end: usize,
    /// The MathML the element is replaced by.
    replacement: String,
}

/// The error box for an element of `kind`: MathJax's `<merror>` carrying
/// the kind name as its `mtext` label. A replacement inside an `mtable` or
/// an `mtr`/`mlabeledtr` is wrapped in the synthetic row and cell
/// MathJax's `fixMtables` builds around a loose child — the conversion
/// keeps only rows in a table and only cells in a row, so a bare `merror`
/// there would be dropped.
fn replacement(kind: &str, parent_name: Option<&str>) -> String {
    let error_box = format!("<merror><mtext>{kind}</mtext></merror>");
    match parent_name {
        Some("mtable") => format!("<mtr><mtd>{error_box}</mtd></mtr>"),
        Some("mtr" | "mlabeledtr") => format!("<mtd>{error_box}</mtd>"),
        _ => error_box,
    }
}

/// Rewrites every element MathJax replaces by an error box into a MathML
/// `<merror>` carrying its kind name, or returns `None` when the source
/// holds no malformed element the recovery applies to.
pub(crate) fn recover(source: &str) -> Option<String> {
    let mut stack: Vec<Frame> = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    for token in scan(source) {
        match token {
            Token::Start(tag) => {
                let parent = stack.last();
                let in_annotation = parent.is_some_and(|parent| {
                    parent.in_annotation
                        || matches!(parent.name.as_str(), "annotation" | "annotation-xml")
                });
                let math_ancestor =
                    parent.is_some_and(|parent| parent.math_ancestor || parent.name == "math");
                let parent_name = parent.map(|parent| parent.name.clone());
                let mut duplicate_mprescripts = false;
                if tag.name == "mprescripts" {
                    if let Some(parent) = stack.last_mut() {
                        if parent.name == "mmultiscripts" && !in_annotation {
                            if parent.seen_mprescripts {
                                duplicate_mprescripts = true;
                            } else {
                                parent.seen_mprescripts = true;
                            }
                        }
                    }
                }
                let frame = Frame {
                    name: tag.name,
                    start: tag.start,
                    mathvariant: tag.attrs.get("mathvariant").cloned(),
                    children: 0,
                    in_annotation,
                    math_ancestor,
                    seen_mprescripts: false,
                    parent_name,
                    duplicate_mprescripts,
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children += 1;
                }
                if tag.self_closing {
                    if let Some(kind) = violation(&frame) {
                        findings.push(Finding {
                            start: tag.start,
                            end: tag.end,
                            replacement: replacement(&kind, frame.parent_name.as_deref()),
                        });
                    }
                } else {
                    stack.push(frame);
                }
            }
            Token::End { name, end } => {
                while let Some(frame) = stack.pop() {
                    let matched = frame.name == name;
                    if let Some(kind) = violation(&frame) {
                        findings.push(Finding {
                            start: frame.start,
                            end: if matched { end } else { frame.start },
                            replacement: replacement(&kind, frame.parent_name.as_deref()),
                        });
                    }
                    if matched {
                        break;
                    }
                }
            }
            Token::Text(_) => {}
        }
    }
    if findings.is_empty() {
        return None;
    }
    // An outer replacement hides everything inside it. Spans nest, so
    // sorting by start (longest first on a tie) puts every outer element
    // before its descendants.
    findings.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut kept: Vec<Finding> = Vec::new();
    let mut covered = 0usize;
    for finding in findings {
        if finding.start < covered || finding.end <= finding.start {
            continue;
        }
        covered = finding.end;
        kept.push(finding);
    }
    if kept.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;
    for finding in kept {
        out.push_str(&source[cursor..finding.start]);
        out.push_str(&finding.replacement);
        cursor = finding.end;
    }
    out.push_str(&source[cursor..]);
    Some(out)
}

/// The element's kind name when MathJax's verification replaces it.
fn violation(frame: &Frame) -> Option<String> {
    if frame.in_annotation {
        return None;
    }
    let kind = || Some(frame.name.clone());
    if let Some(variant) = frame.mathvariant.as_deref() {
        // The root `math` has no parent to replace: MathJax's `mError`
        // throws there, so a MathML document with an invalid mathvariant on
        // its root is a MathJax refusal, not an error box.
        let root_math = frame.name == "math" && frame.parent_name.is_none();
        if !variant.is_empty() && !VARIANTS.contains(&variant) && !root_math {
            return kind();
        }
    }
    if let Some((_, arity)) = ARITY.iter().find(|(name, _)| *name == frame.name) {
        if frame.children != *arity {
            return kind();
        }
    }
    if AT_LEAST_ONE.contains(&frame.name.as_str()) && frame.children == 0 {
        return kind();
    }
    if frame.name == "math" && frame.math_ancestor {
        return kind();
    }
    if matches!(frame.name.as_str(), "mtr" | "mlabeledtr")
        && frame.parent_name.as_deref() != Some("mtable")
    {
        return kind();
    }
    if frame.name == "mtd"
        && !matches!(
            frame.parent_name.as_deref(),
            Some("mtr" | "mlabeledtr" | "mtable")
        )
    {
        return kind();
    }
    if matches!(frame.name.as_str(), "mprescripts" | "none")
        && frame.parent_name.as_deref() != Some("mmultiscripts")
    {
        return kind();
    }
    if frame.name == "mprescripts" && frame.duplicate_mprescripts {
        return kind();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::recover;

    fn boxed(kind: &str) -> String {
        format!("<merror><mtext>{kind}</mtext></merror>")
    }

    #[test]
    fn a_well_formed_document_is_untouched() {
        assert_eq!(
            recover("<math><mroot><mn>2</mn><mi>x</mi></mroot></math>"),
            None
        );
        assert_eq!(
            recover("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"),
            None
        );
        assert_eq!(recover("<math><msqrt></msqrt></math>"), None);
        assert_eq!(recover("<math><merror></merror></math>"), None);
        assert_eq!(recover(""), None);
    }

    #[test]
    fn arity_violations_become_the_kind_name() {
        for (source, kind) in [
            ("<math><mfrac></mfrac></math>", "mfrac"),
            ("<math><mfrac><mn>1</mn></mfrac></math>", "mfrac"),
            (
                "<math><mfrac><mn>1</mn><mn>2</mn><mn>3</mn></mfrac></math>",
                "mfrac",
            ),
            ("<math><mroot></mroot></math>", "mroot"),
            ("<math><mroot><mn>1</mn></mroot></math>", "mroot"),
            (
                "<math><mroot><mn>1</mn><mn>2</mn><mn>3</mn></mroot></math>",
                "mroot",
            ),
            ("<math><msub></msub></math>", "msub"),
            ("<math><msub><mn>1</mn></msub></math>", "msub"),
            (
                "<math><msub><mn>1</mn><mn>2</mn><mn>3</mn></msub></math>",
                "msub",
            ),
            ("<math><msup></msup></math>", "msup"),
            (
                "<math><msubsup><mn>1</mn><mn>2</mn></msubsup></math>",
                "msubsup",
            ),
            (
                "<math><msubsup><mn>1</mn><mn>2</mn><mn>3</mn><mn>4</mn></msubsup></math>",
                "msubsup",
            ),
            ("<math><munder></munder></math>", "munder"),
            ("<math><mover><mn>1</mn></mover></math>", "mover"),
            (
                "<math><munderover><mn>1</mn><mn>2</mn></munderover></math>",
                "munderover",
            ),
            ("<math><maction></maction></math>", "maction"),
            (
                "<math><mmultiscripts></mmultiscripts></math>",
                "mmultiscripts",
            ),
            ("<math><semantics></semantics></math>", "semantics"),
            ("<math><mfrac/></math>", "mfrac"),
        ] {
            assert_eq!(
                recover(source),
                Some(format!("<math>{}</math>", boxed(kind))),
                "{source}"
            );
        }
    }

    #[test]
    fn the_whole_element_is_replaced_with_its_children() {
        assert_eq!(
            recover("<math><mroot><mn>1</mn><mn>2</mn><mn>3</mn></mroot></math>"),
            Some(format!("<math>{}</math>", boxed("mroot")))
        );
        assert_eq!(
            recover("<math><mtable><mlabeledtr></mlabeledtr></mtable></math>"),
            Some(format!(
                "<math><mtable><mtr><mtd>{}</mtd></mtr></mtable></math>",
                boxed("mlabeledtr")
            ))
        );
    }

    #[test]
    fn an_outer_replacement_hides_the_inner_ones() {
        // MathJax's outer `mError` detaches the subtree first: only the
        // outer error box is visible.
        assert_eq!(
            recover("<math><mroot><mrow><mroot><mrow></mrow></mroot></mrow></mroot></math>"),
            Some(format!("<math>{}</math>", boxed("mroot")))
        );
        // A valid outer element keeps the inner error box in its slot.
        assert_eq!(
            recover("<math><mfrac><mfrac></mfrac><mn>1</mn></mfrac></math>"),
            Some(format!(
                "<math><mfrac>{}<mn>1</mn></mfrac></math>",
                boxed("mfrac")
            ))
        );
        // An invalid outer element hides its invalid child.
        assert_eq!(
            recover("<math><mfrac><mfrac></mfrac></mfrac></math>"),
            Some(format!("<math>{}</math>", boxed("mfrac")))
        );
    }

    #[test]
    fn siblings_each_take_their_own_box() {
        assert_eq!(
            recover("<math><mroot></mroot><mroot><mn>1</mn><mn>2</mn><mn>3</mn></mroot></math>"),
            Some(format!("<math>{}{}</math>", boxed("mroot"), boxed("mroot")))
        );
    }

    #[test]
    fn invalid_mathvariants_become_the_kind_name() {
        assert_eq!(
            recover("<math><mi mathvariant=\"initial\">x</mi></math>"),
            Some(format!("<math>{}</math>", boxed("mi")))
        );
        assert_eq!(
            recover("<math><mtext mathvariant=\"InItIaL\">x</mtext></math>"),
            Some(format!("<math>{}</math>", boxed("mtext")))
        );
        assert_eq!(
            recover("<math><mstyle mathvariant=\"initial\"><mi>x</mi></mstyle></math>"),
            Some(format!("<math>{}</math>", boxed("mstyle")))
        );
        // MathJax's vocabulary, including its `inital` spelling and the
        // empty value (falsy, never an error).
        for variant in ["normal", "bold-italic", "inital", "stretched", ""] {
            let source = format!("<math><mi mathvariant=\"{variant}\">x</mi></math>");
            assert_eq!(recover(&source), None, "{source}");
        }
        // The value is not trimmed.
        assert_eq!(
            recover("<math><mi mathvariant=\" normal \">x</mi></math>"),
            Some(format!("<math>{}</math>", boxed("mi")))
        );
    }

    #[test]
    fn a_nested_math_becomes_the_kind_name() {
        assert_eq!(
            recover("<math><mrow><math><mi>x</mi></math></mrow></math>"),
            Some(format!("<math><mrow>{}</mrow></math>", boxed("math")))
        );
    }

    #[test]
    fn misplaced_table_parts_become_their_kind_name() {
        assert_eq!(
            recover("<math><mtr><mtd><mi>x</mi></mtd></mtr></math>"),
            Some(format!("<math>{}</math>", boxed("mtr")))
        );
        assert_eq!(
            recover("<math><mtd><mi>x</mi></mtd></math>"),
            Some(format!("<math>{}</math>", boxed("mtd")))
        );
        assert_eq!(
            recover("<math><mlabeledtr><mtd><mi>x</mi></mtd></mlabeledtr></math>"),
            Some(format!("<math>{}</math>", boxed("mlabeledtr")))
        );
        // An error box inside a table rides the synthetic row and cell
        // MathJax's fixMtables builds around a loose child, so the
        // conversion's table keeps it.
        assert_eq!(
            recover(
                "<math><mtable><mtr><mtd mathvariant=\"initial\">x</mtd></mtr></mtable></math>"
            ),
            Some(format!(
                "<math><mtable><mtr><mtd>{}</mtd></mtr></mtable></math>",
                boxed("mtd")
            ))
        );
        assert_eq!(
            recover("<math><mtable><mtr><mfrac/></mtr></mtable></math>"),
            Some(format!(
                "<math><mtable><mtr><mtd>{}</mtd></mtr></mtable></math>",
                boxed("mfrac")
            ))
        );
        // `fixMtables` re-parents an mtd directly under an mtable into a
        // synthetic row; the corpus table shapes are valid.
        assert_eq!(
            recover("<math><mtable><mtd><mi>x</mi></mtd></mtable></math>"),
            None
        );
        assert_eq!(
            recover(
                "<math><mtable><mlabeledtr><mtd><mi>x</mi></mtd></mlabeledtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable></math>"
            ),
            None
        );
    }

    #[test]
    fn misplaced_and_repeated_mprescripts_become_their_kind_name() {
        assert_eq!(
            recover("<math><mrow><mprescripts/></mrow></math>"),
            Some(format!(
                "<math><mrow>{}</mrow></math>",
                boxed("mprescripts")
            ))
        );
        assert_eq!(
            recover("<math><mrow><none/></mrow></math>"),
            Some(format!("<math><mrow>{}</mrow></math>", boxed("none")))
        );
        assert_eq!(
            recover(
                "<math><mmultiscripts><mi>x</mi><mprescripts/><mn>1</mn><mprescripts/><mn>2</mn></mmultiscripts></math>"
            ),
            Some(format!(
                "<math><mmultiscripts><mi>x</mi><mprescripts/><mn>1</mn>{}<mn>2</mn></mmultiscripts></math>",
                boxed("mprescripts")
            ))
        );
        assert_eq!(
            recover(
                "<math><mmultiscripts><mi>x</mi><none/><mprescripts/><none/></mmultiscripts></math>"
            ),
            None
        );
    }

    #[test]
    fn annotation_content_is_not_verified() {
        let source = "<math><semantics><mi>x</mi><annotation><mfrac></mfrac></annotation></semantics></math>";
        assert_eq!(recover(source), None);
        let source = "<math><semantics><mi>x</mi><annotation-xml><mroot></mroot></annotation-xml></semantics></math>";
        assert_eq!(recover(source), None);
        // The annotation element's own attributes are.
        assert_eq!(
            recover("<math><semantics><annotation mathvariant=\"initial\">x</annotation></semantics></math>"),
            Some(format!(
                "<math><semantics>{}</semantics></math>",
                boxed("annotation")
            ))
        );
    }

    #[test]
    fn the_rest_of_the_source_is_preserved_byte_for_byte() {
        let source = "<?xml version=\"1.0\"?>\n<!-- c --><math display=\"block\">\n  <mrow><mn>1</mn><mfrac></mfrac><mo>+</mo><mn>2</mn></mrow>\n</math>";
        let recovered = recover(source).unwrap();
        assert_eq!(
            recovered,
            source.replace("<mfrac></mfrac>", &boxed("mfrac"))
        );
    }

    #[test]
    fn comments_and_cdata_do_not_open_elements() {
        let source =
            "<math><!-- <mfrac></mfrac> --><mrow><![CDATA[<mroot>]]></mrow><mi>x</mi></math>";
        assert_eq!(recover(source), None);
    }
}
