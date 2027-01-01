use base64::{engine::general_purpose::STANDARD, Engine};
use logifos_layout::font::{FontFace, FontProvider};
use logifos_layout::layout::{layout as layout_formula, LayoutOptions};
use logifos_model::{Formula, FORMULA_CONTRACT};
use logifos_svg::{emit as emit_svg, SvgOptions};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

/// How many parsed faces the boundary retains at most: one. A real math face
/// parses into several megabytes of decoded outlines and tables, and the
/// cache lives inside the WASM artifact's 256 MiB linear memory beside the
/// request's own allocations - retaining more risks the allocation trap a
/// typed limit cannot recover from. The dominant batch shape (one grading
/// face for every request) is exactly what one entry serves; inserting a
/// different face clears the cache first, so the retained memory stays
/// bounded and a request stream that cycles fonts never accumulates them.
const FACE_CACHE_ENTRIES: usize = 1;

/// The parsed faces the boundary may retain, keyed by verified content.
type FaceCacheMap = HashMap<(String, u16), Arc<FontFace>>;

/// The boundary's content-addressed face cache (rs#153): a render request
/// re-parses the same face bytes over and over, and the parse dominated the
/// request cost by two orders of magnitude. The key is the `(sha256,
/// face_index)` the request already proved against its own bytes - the hash
/// check still runs on every request - so a hit serves exactly the bytes the
/// caller sent. The cache retains engine-owned derived data keyed by content
/// identity, not caller state: no request identity, no options, no bytes.
fn face_cache() -> &'static Mutex<FaceCacheMap> {
    static CACHE: OnceLock<Mutex<FaceCacheMap>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The formula contract identity, projected into the request identity shape.
fn formula_contract_value() -> Value {
    json!({
        "origin": FORMULA_CONTRACT.origin,
        "revision": FORMULA_CONTRACT.revision,
        "schema_path": FORMULA_CONTRACT.definition_path,
        "sha256": FORMULA_CONTRACT.sha256,
    })
}

/// The pinned identity must name exactly this workspace's formula contract.
fn contract_pinned(identity: &Value) -> bool {
    identity == &formula_contract_value()
}

/// The alternative text: plurimath's writer spells the model in the chosen
/// notation (rs#211 — the syntax writers are plurimath's too).
fn write_alt_text(formula: &Formula, format: &str) -> std::result::Result<String, ()> {
    let model = formula.to_wire().map_err(|_| ())?;
    plurimath::writer::write(&model, format, &json!({})).map_err(|_| ())
}

pub(super) struct Failure {
    code: &'static str,
    path: String,
    stage: &'static str,
    message: String,
}
impl Failure {
    pub(super) fn new(code: &'static str, path: &str, stage: &'static str) -> Self {
        Self {
            code,
            path: path.into(),
            stage,
            message: "request refused".into(),
        }
    }
    pub(super) fn response(&self) -> Value {
        json!({"abi_version":1,"schema_version":1,"ok":false,"error":{
            "code":self.code,"message":self.message,"path":self.path,"stage":self.stage}})
    }
    /// A batch item's refusal: the same typed error the single-op request
    /// would return, carried in the item's result slot so the batch continues.
    pub(super) fn item_response(&self) -> Value {
        json!({"ok":false,"error":{
            "code":self.code,"message":self.message,"path":self.path,"stage":self.stage}})
    }
}
type Result<T> = std::result::Result<T, Failure>;
fn fail(code: &'static str, path: &str) -> Failure {
    Failure::new(code, path, "contract")
}
/// Error messages are bounded to 1024 UTF-16 units on the wire: plurimath's
/// LaTeX refusals list every expected token and can be far longer.
fn bounded_message(message: String) -> String {
    if message.encode_utf16().count() <= 1024 {
        return message;
    }
    let mut bounded = String::new();
    let mut units = 0;
    for character in message.chars() {
        let width = character.len_utf16();
        if units + width > 1024 {
            break;
        }
        bounded.push(character);
        units += width;
    }
    bounded
}
fn invalid(path: &str) -> Failure {
    fail("INVALID_REQUEST", path)
}
fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value.as_object().ok_or_else(|| invalid(path))
}
fn closed(
    value: &Map<String, Value>,
    fields: &[&str],
    path: &str,
    code: &'static str,
) -> Result<()> {
    if value.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err(fail(code, path));
    }
    Ok(())
}
fn text<'a>(value: &'a Value, path: &str) -> Result<&'a str> {
    value.as_str().ok_or_else(|| invalid(path))
}
fn hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// This call's design: the face's MATH constants replaced by name and the
/// operator dictionary's spacing scaled, plus the emission's canvas and
/// alternative text. An absent `design` object leaves the face's own values.
#[derive(Debug)]
struct DesignOptions {
    design: logifos_layout::Design,
    padding_px: f64,
    background: Option<String>,
    alt_text: AltText,
}

/// The syntax written to the SVG `<desc>` for alternative text: plurimath's
/// MathML or LaTeX spelling, or the speech narration derived from the typed
/// model (rs#236), plain or as SSML (rs#265). A formula the chosen writer
/// refuses fails the whole render: alternative text is never silently dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AltText {
    None,
    Mathml,
    Latex,
    Speech,
    SpeechSsml,
}

fn design(options: &Value) -> Result<DesignOptions> {
    let mut result = DesignOptions {
        design: logifos_layout::Design::new(),
        padding_px: 0.0,
        background: None,
        alt_text: AltText::None,
    };
    let Some(value) = options.get("design") else {
        return Ok(result);
    };
    let map = object(value, "/options/design")?;
    closed(
        map,
        &[
            "version",
            "math_constants",
            "typography",
            "script_scale_percent",
            "script_script_scale_percent",
            "spacing",
            "canvas",
            "alt_text",
            "structures",
            "explorer",
            "profile",
            "line_breaking",
            "display_overflow",
        ],
        "/options/design",
        "UNKNOWN_OPTION",
    )?;
    if map
        .get("version")
        .and_then(Value::as_f64)
        .is_none_or(|version| version != 1.0)
    {
        return Err(invalid("/options/design/version"));
    }
    if let Some(explorer) = map.get("explorer") {
        let path = "/options/design/explorer";
        let explorer = explorer.as_bool().ok_or_else(|| invalid(path))?;
        // The explorer's node groups (rs#266): glyphs emit inside
        // `<g data-logifos-node="...">` per Formula node path.
        result.design.set_explorer(explorer);
    }
    if let Some(profile) = map.get("profile") {
        let path = "/options/design/profile";
        let profile = profile.as_str().ok_or_else(|| invalid(path))?;
        result.design.set_profile(match profile {
            "mathjax" => logifos_layout::design::Profile::Mathjax,
            _ => return Err(invalid(path)),
        });
    }
    // The width-aware line-breaking design (rs#286, rs#362): the available
    // line width and MathJax's `linebreaks.inline` flag. The break rules are
    // MathJax's, so the block requires the `mathjax` profile.
    if let Some(line_breaking) = map.get("line_breaking") {
        let path = "/options/design/line_breaking";
        let inner = object(line_breaking, path)?;
        closed(inner, &["width_px", "inline"], path, "UNKNOWN_OPTION")?;
        if !result.design.mathjax() {
            return Err(invalid(path));
        }
        let width_path = "/options/design/line_breaking/width_px";
        let width = inner
            .get("width_px")
            .and_then(Value::as_f64)
            .ok_or_else(|| invalid(width_path))?;
        let inline = match inner.get("inline") {
            Some(value) => Some(
                value
                    .as_bool()
                    .ok_or_else(|| invalid("/options/design/line_breaking/inline"))?,
            ),
            None => None,
        };
        result
            .design
            .set_line_breaking(width, inline)
            .map_err(|_| invalid(width_path))?;
    }
    // MathJax's `output.displayOverflow`: what a formula wider than the
    // available width does. `overflow` is the default natural width; the
    // other policies need the `mathjax` profile and a width to resolve
    // against.
    if let Some(overflow) = map.get("display_overflow") {
        let path = "/options/design/display_overflow";
        let policy = match overflow.as_str().ok_or_else(|| invalid(path))? {
            "overflow" => logifos_layout::design::DisplayOverflow::Overflow,
            "scale" => logifos_layout::design::DisplayOverflow::Scale,
            "truncate" => logifos_layout::design::DisplayOverflow::Truncate,
            "linebreak" => logifos_layout::design::DisplayOverflow::LineBreak,
            _ => return Err(invalid(path)),
        };
        if policy != logifos_layout::design::DisplayOverflow::Overflow
            && (!result.design.mathjax() || result.design.line_breaking_width_px().is_none())
        {
            return Err(invalid(path));
        }
        result.design.set_display_overflow(policy);
    }
    let mut axis_named = false;
    if let Some(constants) = map.get("math_constants") {
        let map = object(constants, "/options/design/math_constants")?;
        for (name, value) in map {
            let path = format!("/options/design/math_constants/{name}");
            let constant =
                logifos_layout::Design::constant_by_name(name).ok_or_else(|| invalid(&path))?;
            let em = value.as_f64().ok_or_else(|| invalid(&path))?;
            if constant == logifos_layout::font::math::MathConstant::AxisHeight {
                axis_named = true;
            }
            result
                .design
                .set_constant(constant, em)
                .map_err(|_| invalid(&path))?;
        }
    }
    if let Some(typography) = map.get("typography") {
        let map = object(typography, "/options/design/typography")?;
        closed(
            map,
            &["axis_height_em", "capital_height_em", "italic_slant_deg"],
            "/options/design/typography",
            "UNKNOWN_OPTION",
        )?;
        if let Some(axis) = map.get("axis_height_em") {
            // The friendly alias of math_constants.axis_height; naming both
            // is a conflict, never an override.
            let path = "/options/design/typography/axis_height_em";
            if axis_named {
                return Err(invalid(path));
            }
            let em = axis.as_f64().ok_or_else(|| invalid(path))?;
            result
                .design
                .set_constant(logifos_layout::font::math::MathConstant::AxisHeight, em)
                .map_err(|_| invalid(path))?;
        }
        for reserved in ["capital_height_em", "italic_slant_deg"] {
            if map.contains_key(reserved) {
                // No layout semantics yet; the field is reserved and refuses
                // typed rather than being silently ignored.
                return Err(fail(
                    "NOT_IMPLEMENTED",
                    &format!("/options/design/typography/{reserved}"),
                ));
            }
        }
    }
    let percent = |field: &str| -> Result<Option<i16>> {
        match map.get(field) {
            Some(value) => {
                let path = format!("/options/design/{field}");
                Ok(Some(
                    value
                        .as_i64()
                        .filter(|p| (1..=100).contains(p))
                        .ok_or_else(|| invalid(&path))? as i16,
                ))
            }
            None => Ok(None),
        }
    };
    if let Some(percent) = percent("script_scale_percent")? {
        result
            .design
            .set_script_percent_scale_down(percent)
            .map_err(|_| invalid("/options/design/script_scale_percent"))?;
    }
    if let Some(percent) = percent("script_script_scale_percent")? {
        result
            .design
            .set_script_script_percent_scale_down(percent)
            .map_err(|_| invalid("/options/design/script_script_scale_percent"))?;
    }
    if let Some(spacing) = map.get("spacing") {
        let map = object(spacing, "/options/design/spacing")?;
        closed(
            map,
            &["profile", "scale", "thin_mu", "medium_mu", "thick_mu"],
            "/options/design/spacing",
            "UNKNOWN_OPTION",
        )?;
        if let Some(profile) = map.get("profile") {
            let path = "/options/design/spacing/profile";
            let profile = profile.as_str().ok_or_else(|| invalid(path))?;
            result.design.set_spacing_profile(match profile {
                "iso-80000" => logifos_layout::design::SpacingProfile::Iso80000,
                _ => return Err(invalid(path)),
            });
        }
        if let Some(scale) = map.get("scale") {
            let path = "/options/design/spacing/scale";
            let scale = scale.as_f64().ok_or_else(|| invalid(path))?;
            result
                .design
                .set_spacing_scale(scale)
                .map_err(|_| invalid(path))?;
        }
        for (name, class) in [
            ("thin_mu", logifos_layout::design::SpacingClass::Thin),
            ("medium_mu", logifos_layout::design::SpacingClass::Medium),
            ("thick_mu", logifos_layout::design::SpacingClass::Thick),
        ] {
            if let Some(mu) = map.get(name) {
                let path = format!("/options/design/spacing/{name}");
                let mu = mu.as_f64().ok_or_else(|| invalid(&path))?;
                result
                    .design
                    .set_spacing_class(class, mu)
                    .map_err(|_| invalid(&path))?;
            }
        }
    }
    if let Some(canvas) = map.get("canvas") {
        let map = object(canvas, "/options/design/canvas")?;
        closed(
            map,
            &["padding_px", "background"],
            "/options/design/canvas",
            "UNKNOWN_OPTION",
        )?;
        if let Some(padding) = map.get("padding_px") {
            let path = "/options/design/canvas/padding_px";
            let padding = padding.as_f64().ok_or_else(|| invalid(path))?;
            if !padding.is_finite() || !(0.0..=4096.0).contains(&padding) {
                return Err(invalid(path));
            }
            result.padding_px = padding;
        }
        if let Some(background) = map.get("background") {
            let path = "/options/design/canvas/background";
            let spell = background.as_str().filter(|spell| {
                spell.len() == 7
                    && spell.starts_with('#')
                    && spell.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            });
            match (background.is_null(), spell) {
                (true, _) => {}
                (_, Some(spell)) => result.background = Some(spell.to_owned()),
                (_, None) => return Err(invalid(path)),
            }
        }
    }
    if let Some(alt_text) = map.get("alt_text") {
        result.alt_text = match alt_text.as_str() {
            Some("none") => AltText::None,
            Some("mathml") => AltText::Mathml,
            Some("latex") => AltText::Latex,
            Some("speech") => AltText::Speech,
            Some("speech-ssml") => AltText::SpeechSsml,
            _ => return Err(invalid("/options/design/alt_text")),
        };
    }
    if let Some(structures) = map.get("structures") {
        let map = object(structures, "/options/design/structures")?;
        closed(
            map,
            &[
                "big_operator",
                "fraction",
                "scripts",
                "bracket",
                "matrix",
                "stack",
                "group",
            ],
            "/options/design/structures",
            "UNKNOWN_OPTION",
        )?;
        if let Some(big_operator) = map.get("big_operator") {
            let map = object(big_operator, "/options/design/structures/big_operator")?;
            closed(
                map,
                &["inline_limits", "grow"],
                "/options/design/structures/big_operator",
                "UNKNOWN_OPTION",
            )?;
            if let Some(inline) = map.get("inline_limits") {
                let path = "/options/design/structures/big_operator/inline_limits";
                let inline = inline.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_big_operator_inline_limits(inline);
            }
            if let Some(grow) = map.get("grow") {
                let path = "/options/design/structures/big_operator/grow";
                let grow = grow.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_big_operator_grow(grow);
            }
        }
        if let Some(fraction) = map.get("fraction") {
            let map = object(fraction, "/options/design/structures/fraction")?;
            closed(
                map,
                &["bar", "numerator_alignment", "denominator_alignment"],
                "/options/design/structures/fraction",
                "UNKNOWN_OPTION",
            )?;
            if let Some(bar) = map.get("bar") {
                let path = "/options/design/structures/fraction/bar";
                let bar = bar.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_fraction_bar(bar);
            }
            let alignment = |value: Option<&Value>, path: &'static str| -> Result<_> {
                match value.and_then(Value::as_str) {
                    Some(spell) => logifos_model::ColumnAlign::parse(spell)
                        .map(Some)
                        .ok_or_else(|| invalid(path)),
                    None => Ok(None),
                }
            };
            let numerator = alignment(
                map.get("numerator_alignment"),
                "/options/design/structures/fraction/numerator_alignment",
            )?;
            let denominator = alignment(
                map.get("denominator_alignment"),
                "/options/design/structures/fraction/denominator_alignment",
            )?;
            result
                .design
                .set_fraction_alignments(numerator, denominator);
        }
        if let Some(bracket) = map.get("bracket") {
            let map = object(bracket, "/options/design/structures/bracket")?;
            closed(
                map,
                &["extent", "center_on_axis"],
                "/options/design/structures/bracket",
                "UNKNOWN_OPTION",
            )?;
            if let Some(extent) = map.get("extent") {
                let path = "/options/design/structures/bracket/extent";
                if extent.as_str() != Some("symmetric") {
                    return Err(invalid(path));
                }
                result.design.set_bracket_extent_symmetric(true);
            }
            if let Some(center) = map.get("center_on_axis") {
                let path = "/options/design/structures/bracket/center_on_axis";
                let center = center.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_bracket_center_on_axis(center);
            }
        }
        if let Some(matrix) = map.get("matrix") {
            let map = object(matrix, "/options/design/structures/matrix")?;
            closed(
                map,
                &[
                    "equal_row_heights",
                    "equal_column_widths",
                    "gap_outside_rows",
                    "gap_outside_columns",
                    "cell_alignment",
                    "row_gap_em",
                    "column_gap_em",
                ],
                "/options/design/structures/matrix",
                "UNKNOWN_OPTION",
            )?;
            let flag = |name: &str| -> Result<Option<bool>> {
                match map.get(name) {
                    Some(value) => {
                        let path = format!("/options/design/structures/matrix/{name}");
                        Ok(Some(value.as_bool().ok_or_else(|| invalid(&path))?))
                    }
                    None => Ok(None),
                }
            };
            let equal_rows = flag("equal_row_heights")?;
            let equal_cols = flag("equal_column_widths")?;
            let outside_rows = flag("gap_outside_rows")?;
            let outside_cols = flag("gap_outside_columns")?;
            result
                .design
                .set_matrix_flags(equal_rows, equal_cols, outside_rows, outside_cols);
            if let Some(align) = map.get("cell_alignment") {
                let path = "/options/design/structures/matrix/cell_alignment";
                let align = align
                    .as_str()
                    .and_then(logifos_model::ColumnAlign::parse)
                    .ok_or_else(|| invalid(path))?;
                result.design.set_matrix_cell_alignment(align);
            }
            let gap = |name: &str| -> Result<Option<f64>> {
                match map.get(name) {
                    Some(value) => {
                        let path = format!("/options/design/structures/matrix/{name}");
                        Ok(Some(value.as_f64().ok_or_else(|| invalid(&path))?))
                    }
                    None => Ok(None),
                }
            };
            let row_gap = gap("row_gap_em")?;
            let column_gap = gap("column_gap_em")?;
            result
                .design
                .set_matrix_gap(row_gap, column_gap)
                .map_err(|_| invalid("/options/design/structures/matrix"))?;
        }
        if let Some(stack) = map.get("stack") {
            let map = object(stack, "/options/design/structures/stack")?;
            closed(
                map,
                &["tight_layout"],
                "/options/design/structures/stack",
                "UNKNOWN_OPTION",
            )?;
            if let Some(tight) = map.get("tight_layout") {
                let path = "/options/design/structures/stack/tight_layout";
                let tight = tight.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_stack_tight_layout(tight);
            }
        }
        if let Some(group) = map.get("group") {
            let map = object(group, "/options/design/structures/group")?;
            closed(
                map,
                &["adjustment_scale", "nudge_x_em", "nudge_y_em"],
                "/options/design/structures/group",
                "UNKNOWN_OPTION",
            )?;
            if map.contains_key("adjustment_scale") {
                // An advance-only scale needs a model-level carrier decision;
                // the field is reserved and refuses typed.
                return Err(fail(
                    "NOT_IMPLEMENTED",
                    "/options/design/structures/group/adjustment_scale",
                ));
            }
            let offset = |name: &str| -> Result<Option<f64>> {
                match map.get(name) {
                    Some(value) => {
                        let path = format!("/options/design/structures/group/{name}");
                        Ok(Some(value.as_f64().ok_or_else(|| invalid(&path))?))
                    }
                    None => Ok(None),
                }
            };
            let x = offset("nudge_x_em")?;
            let y = offset("nudge_y_em")?;
            result
                .design
                .set_nudge(x, y)
                .map_err(|_| invalid("/options/design/structures/group"))?;
        }
        if let Some(scripts) = map.get("scripts") {
            let map = object(scripts, "/options/design/structures/scripts")?;
            closed(
                map,
                &["italic_kerning", "align_outward"],
                "/options/design/structures/scripts",
                "UNKNOWN_OPTION",
            )?;
            if let Some(kerning) = map.get("italic_kerning") {
                let path = "/options/design/structures/scripts/italic_kerning";
                let kerning = kerning.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_scripts_italic_kerning(kerning);
            }
            if let Some(outward) = map.get("align_outward") {
                let path = "/options/design/structures/scripts/align_outward";
                let outward = outward.as_bool().ok_or_else(|| invalid(path))?;
                result.design.set_scripts_align_outward(outward);
            }
        }
    }
    Ok(result)
}

const CEILINGS: &[(&str, u64)] = &[
    ("request_bytes", super::MAX_REQUEST_BYTES as u64),
    ("json_depth", 32),
    ("source_bytes", 65_536),
    ("tree_nodes", 100_000),
    ("tree_depth", 128),
    ("font_count", 16),
    // The engine's own MAX_FONT_BYTES: a real math face (STIX Two Math,
    // 838 KB) must pass the wire, and the engine keeps its own ceiling.
    ("font_bytes", 4_194_304),
    ("total_font_bytes", 4_194_304),
    ("response_bytes", super::MAX_RESPONSE_BYTES as u64),
    ("glyphs", 100_000),
    // One batch request's item count: a page-sized set of documents fits with
    // room to spare, and the request ceiling bounds the rest.
    ("batch_items", 1024),
];
pub(super) struct Limits(Value);
impl Default for Limits {
    fn default() -> Self {
        Self(
            CEILINGS
                .iter()
                .map(|(key, value)| ((*key).into(), json!(value)))
                .collect::<Map<_, _>>()
                .into(),
        )
    }
}
impl Limits {
    pub(super) fn as_value(&self) -> Value {
        self.0.clone()
    }
    fn get(&self, name: &str) -> usize {
        self.0[name].as_u64().unwrap_or(0) as usize
    }
    fn lowered(value: Option<&Value>) -> Result<Self> {
        let mut limits = Self::default();
        if let Some(value) = value {
            for (name, value) in object(value, "/options/limits")? {
                let maximum = CEILINGS
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| *value)
                    .ok_or_else(|| invalid("/options/limits"))?;
                let number = value
                    .as_u64()
                    .filter(|&n| n > 0 && n <= maximum)
                    .ok_or_else(|| invalid("/options/limits"))?;
                limits.0[name] = json!(number);
            }
        }
        Ok(limits)
    }
}
fn identity(value: &Value, path: &str) -> Result<()> {
    let map = object(value, path)?;
    closed(
        map,
        &["origin", "revision", "schema_path", "sha256"],
        path,
        "INVALID_REQUEST",
    )?;
    for name in ["origin", "schema_path"] {
        if text(&value[name], path)?.is_empty() {
            return Err(invalid(path));
        }
    }
    if !hex(text(&value["revision"], path)?, 40) || !hex(text(&value["sha256"], path)?, 64) {
        return Err(invalid(path));
    }
    Ok(())
}

pub(super) fn handle(request: &Value, bytes: &[u8]) -> Result<Value> {
    let envelope = object(request, "")?;
    for (name, code) in [
        ("abi_version", "UNSUPPORTED_ABI"),
        ("schema_version", "UNSUPPORTED_SCHEMA"),
    ] {
        match envelope.get(name) {
            None => return Err(invalid(&format!("/{name}"))),
            Some(value) if value.as_u64() == Some(1) => {}
            _ => return Err(fail(code, &format!("/{name}"))),
        }
    }
    let operation = text(&request["op"], "/op")?;
    let extra: &[&str] = match operation {
        "negotiate" => &[],
        "parse" => &["format", "source"],
        "transform" => &[
            "format",
            "direction",
            "input",
            "input_contract",
            "output_contract",
        ],
        "render" => &["formula", "formula_contract", "output"],
        "batch" => &["items"],
        _ => return Err(invalid("/op")),
    };
    let mut fields = vec!["abi_version", "schema_version", "op", "options"];
    fields.extend(extra);
    closed(envelope, &fields, "", "INVALID_REQUEST")?;
    for field in extra {
        if !envelope.contains_key(*field) {
            return Err(invalid(&format!("/{field}")));
        }
    }
    match operation {
        "parse" => {
            if !matches!(
                request["format"].as_str(),
                Some("mathml") | Some("latex") | Some("typst")
            ) {
                return Err(invalid("/format"));
            }
            text(&request["source"], "/source")?;
        }
        "transform" => {
            if request["format"] != "mathml" {
                return Err(invalid("/format"));
            }
            if !["syntax_to_formula", "formula_to_syntax"]
                .contains(&text(&request["direction"], "/direction")?)
            {
                return Err(invalid("/direction"));
            }
            object(&request["input"], "/input")?;
            identity(&request["input_contract"], "/input_contract")?;
            identity(&request["output_contract"], "/output_contract")?;
        }
        "render" => {
            object(&request["formula"], "/formula")?;
            identity(&request["formula_contract"], "/formula_contract")?;
            if !["svg", "png"].contains(&text(&request["output"], "/output")?) {
                return Err(invalid("/output"));
            }
        }
        "batch" if !request["items"].is_array() => {
            return Err(invalid("/items"));
        }
        _ => {}
    }
    let empty = json!({});
    let options = envelope.get("options").unwrap_or(&empty);
    let options_map = object(options, "/options")?;
    closed(
        options_map,
        &[
            "limits",
            "font_size_px",
            "display",
            "color",
            "fonts",
            "fallback_order",
            "design",
        ],
        "/options",
        "UNKNOWN_OPTION",
    )?;
    if let Some(size) = options_map.get("font_size_px") {
        if !size
            .as_f64()
            .is_some_and(|n| n.is_finite() && n > 0.0 && n <= 4096.0)
        {
            return Err(invalid("/options/font_size_px"));
        }
    }
    if let Some(display) = options_map.get("display") {
        if ![json!("inline"), json!("block")].contains(display) {
            return Err(invalid("/options/display"));
        }
    }
    if let Some(color) = options_map.get("color") {
        if !color.as_str().is_some_and(|s| {
            s.len() == 7
                && s.starts_with('#')
                && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }) {
            return Err(invalid("/options/color"));
        }
    }
    font_envelopes(options)?;
    let limits = Limits::lowered(options_map.get("limits"))?;
    let design_options = design(options)?;
    let outcome = execute(request, bytes, operation, options, &limits, &design_options);
    let encoded_size = match &outcome {
        Ok(result) => json!({"abi_version":1,"schema_version":1,"ok":true,"result":result}),
        Err(error) => error.response(),
    }
    .to_string()
    .len();
    if encoded_size > limits.get("response_bytes") {
        return Err(fail("RESOURCE_LIMIT", ""));
    }
    outcome
}

fn execute(
    request: &Value,
    bytes: &[u8],
    operation: &str,
    options: &Value,
    limits: &Limits,
    design: &DesignOptions,
) -> Result<Value> {
    if bytes.len() > limits.get("request_bytes") {
        return Err(fail("RESOURCE_LIMIT", ""));
    }
    logifos_json::check_depth(bytes, limits.get("json_depth"))
        .map_err(|_| fail("RESOURCE_LIMIT", "/options/limits/json_depth"))?;
    if operation == "render" && request["output"] == "png" {
        return Err(fail("UNSUPPORTED_OUTPUT", "/output"));
    }
    if request
        .get("source")
        .and_then(Value::as_str)
        .is_some_and(|source| source.len() > limits.get("source_bytes"))
    {
        return Err(fail("RESOURCE_LIMIT", "/source"));
    }
    let validated_fonts = fonts(options, limits)?;
    let font_count = validated_fonts.len();
    let result = match operation {
        "negotiate" => json!({"kind":"capabilities", "abi_versions":[1],"schema_versions":[1],
            "implemented_operations":["negotiate","parse","render","batch"],"outputs":["svg"],
            "formula_contract":formula_contract_value(),"syntax_contract":null,
            "limits":limits.as_value()}),
        "parse" => {
            let source = text(&request["source"], "/source")?;
            let format = text(&request["format"], "/format")?;
            return parse_source(source, format, design.design.mathjax());
        }
        "render" if font_count == 0 => return Err(fail("MISSING_FONT", "/options/fonts")),
        "render" => {
            let mut faces = None;
            return render_formula(
                &request["formula"],
                &request["formula_contract"],
                options,
                design,
                &validated_fonts,
                &mut faces,
            );
        }
        "batch" => {
            let items = request["items"]
                .as_array()
                .ok_or_else(|| invalid("/items"))?;
            if items.len() > limits.get("batch_items") {
                return Err(fail("RESOURCE_LIMIT", "/items"));
            }
            let mut faces = None;
            let mut results = Vec::with_capacity(items.len());
            for item in items {
                match batch_item(item, options, limits, design, &validated_fonts, &mut faces) {
                    Ok(result) => results.push(json!({"ok": true, "result": result})),
                    Err(failure) => results.push(failure.item_response()),
                }
            }
            json!({"items": results})
        }
        _ => {
            return Err(fail(
                "UNPINNED_CONTRACT",
                if request["direction"] == "syntax_to_formula" {
                    "/mathml_syntax"
                } else {
                    "/formula"
                },
            ))
        }
    };
    Ok(result)
}

/// The conversion of one source through plurimath's facade: `parse`'s result
/// shape, shared by the single request and a batch item. Under the mathjax
/// design profile the model root takes the source's MathML display
/// convention (rs#304), as MathJax reads it.
fn parse_source(source: &str, format: &str, mathjax: bool) -> Result<Value> {
    // MathJax's recovery from malformed MathML (rs#315) rewrites the source
    // before the conversion, so the model, alt text and layout all read the
    // recovered document.
    let recovered = if mathjax && format == "mathml" {
        crate::api::mathjax_recover(source)
    } else {
        None
    };
    let source = recovered.as_deref().unwrap_or(source);
    // The conversion is plurimath's: its facade parses the notation
    // into the Formula model this boundary re-exports (rs#211).
    let mut model = plurimath::parse(source, format).map_err(|error| {
        let mut failure = fail("INVALID_SOURCE", "/source");
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("invalid source");
        failure.message = bounded_message(format!("parse failed: {message}"));
        failure
    })?;
    if mathjax && format == "mathml" {
        crate::api::apply_mathjax_display(source, &mut model);
        crate::api::apply_mathjax_tables(source, &mut model);
        crate::api::apply_mathjax_limits(source, &mut model);
        crate::api::apply_mathjax_tokens(source, &mut model);
        crate::api::apply_mathjax_fences(source, &mut model);
        crate::api::apply_mathjax_fractions(source, &mut model);
    }
    Ok(json!({"model": model, "formula_contract": formula_contract_value()}))
}

/// One batch item: the envelope validation and execution of its own op, so
/// its refusal is the typed error the single-op request would return for the
/// same fields. The batch carries on whatever the outcome.
fn batch_item(
    item: &Value,
    options: &Value,
    limits: &Limits,
    design: &DesignOptions,
    validated_fonts: &[OwnedFont],
    faces: &mut Option<Vec<(String, Arc<FontFace>)>>,
) -> Result<Value> {
    let envelope = object(item, "")?;
    let operation = text(&item["op"], "/op")?;
    let extra: &[&str] = match operation {
        "parse" => &["format", "source"],
        "render" => &["formula", "formula_contract", "output"],
        _ => return Err(invalid("/op")),
    };
    let mut fields = vec!["op"];
    fields.extend(extra);
    closed(envelope, &fields, "", "INVALID_REQUEST")?;
    for field in extra {
        if !envelope.contains_key(*field) {
            return Err(invalid(&format!("/{field}")));
        }
    }
    match operation {
        "parse" => {
            if !matches!(
                item["format"].as_str(),
                Some("mathml") | Some("latex") | Some("typst")
            ) {
                return Err(invalid("/format"));
            }
            let source = text(&item["source"], "/source")?;
            if source.len() > limits.get("source_bytes") {
                return Err(fail("RESOURCE_LIMIT", "/source"));
            }
            parse_source(
                source,
                text(&item["format"], "/format")?,
                design.design.mathjax(),
            )
        }
        _ => {
            object(&item["formula"], "/formula")?;
            identity(&item["formula_contract"], "/formula_contract")?;
            if !["svg", "png"].contains(&text(&item["output"], "/output")?) {
                return Err(invalid("/output"));
            }
            if item["output"] == "png" {
                return Err(fail("UNSUPPORTED_OUTPUT", "/output"));
            }
            if validated_fonts.is_empty() {
                return Err(fail("MISSING_FONT", "/options/fonts"));
            }
            render_formula(
                &item["formula"],
                &item["formula_contract"],
                options,
                design,
                validated_fonts,
                faces,
            )
        }
    }
}

/// The faces a render draws on, keyed by the verified content the request
/// already proved: the content-addressed cache answers a repeated face, and a
/// batch keeps the resolved set for every render item.
fn resolve_faces(owned: &[OwnedFont], options: &Value) -> Result<Vec<(String, Arc<FontFace>)>> {
    let order: Vec<&str> = options
        .get("fallback_order")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut faces = Vec::with_capacity(order.len());
    for id in &order {
        let resource = owned
            .iter()
            .find(|(resource_id, ..)| resource_id == id)
            .ok_or_else(|| fail("INVALID_FONT", "/options/fallback_order"))?;
        let key = (resource.1.clone(), resource.3);
        let mut cache = face_cache()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let face = match cache.get(&key) {
            Some(face) => face.clone(),
            None => {
                let face = Arc::new(
                    FontFace::load(&resource.2, resource.3)
                        .map_err(|_| fail("INVALID_FONT", "/options/fonts"))?,
                );
                if cache.len() >= FACE_CACHE_ENTRIES {
                    cache.clear();
                }
                cache.insert(key, face.clone());
                face
            }
        };
        faces.push(((*id).to_owned(), face));
    }
    Ok(faces)
}

/// One render: the pinned contract, the model, the resolved faces, the layout
/// and the emission. Shared by the single request and a batch item; the
/// caller has already refused a missing font.
fn render_formula(
    formula_value: &Value,
    formula_contract: &Value,
    options: &Value,
    design: &DesignOptions,
    validated_fonts: &[OwnedFont],
    faces: &mut Option<Vec<(String, Arc<FontFace>)>>,
) -> Result<Value> {
    if !contract_pinned(formula_contract) {
        return Err(fail("UNSUPPORTED_CONTRACT", "/formula_contract"));
    }
    let formula = Formula::from_wire(
        formula_value
            .as_object()
            .ok_or_else(|| fail("INVALID_REQUEST", "/formula"))?,
    )
    .map_err(|_| fail("INVALID_FORMULA", "/formula"))?;
    // Faces come from the verified content-addressed cache when the same
    // (sha256, face_index) was parsed before; the parse is the per-request
    // cost that mattered (rs#153). The bytes' hash was already checked in
    // `fonts`, so a hit serves exactly the bytes the caller sent.
    if faces.is_none() {
        *faces = Some(resolve_faces(validated_fonts, options)?);
    }
    let faces = faces.as_deref().unwrap_or(&[]);
    let mut provider = FontProvider::from_faces(faces.to_vec());
    provider.set_design(design.design.clone());
    let font_size_px = options
        .get("font_size_px")
        .and_then(Value::as_f64)
        .unwrap_or(24.0);
    let options_layout = LayoutOptions {
        font_size_px,
        script_level: 0,
        display: options.get("display") == Some(&json!("block")),
    };
    let laid = layout_formula(&formula, &mut provider, options_layout).map_err(|error| {
        let mut failure = fail(error.code(), "");
        failure.message = bounded_message(format!("layout failed: {error}"));
        failure
    })?;
    let color = options
        .get("color")
        .and_then(Value::as_str)
        .unwrap_or("#000000");
    // The alternative-text channel and the root's accessible name (rs#280):
    // under `speech-ssml` the `<desc>` carries the SSML document — the
    // explorer's `<mark>` names — and `aria-label` the plain narration of the
    // same reading, so assistive technology announces words, not markup.
    let alt_text_failure = || fail("UNSUPPORTED_ALT_TEXT", "/options/design/alt_text");
    let (desc, aria_label): (Option<String>, Option<String>) = match design.alt_text {
        AltText::None => (None, None),
        AltText::Mathml => (
            Some(write_alt_text(&formula, "mathml").map_err(|_| alt_text_failure())?),
            None,
        ),
        AltText::Latex => (
            Some(write_alt_text(&formula, "latex").map_err(|_| alt_text_failure())?),
            None,
        ),
        AltText::Speech => (
            Some(logifos_model::speech::narrate(&formula).ok_or_else(alt_text_failure)?),
            None,
        ),
        AltText::SpeechSsml => (
            Some(logifos_model::speech::ssml(&formula).ok_or_else(alt_text_failure)?),
            logifos_model::speech::narrate(&formula),
        ),
    };
    let document = emit_svg(
        &laid.tree,
        &laid.glyphs,
        &SvgOptions {
            color: color.to_owned(),
            title: None,
            padding_px: design.padding_px,
            background: design.background.clone(),
            desc,
            aria_label,
            reuse_glyphs: design.design.mathjax(),
            metrics_viewport: design.design.mathjax(),
            min_extent_px: if design.design.mathjax() {
                font_size_px * logifos_svg::MATHJAX_MIN_VIEWBOX_EM
            } else {
                0.0
            },
            // The display-overflow policy acts at emission (rs#362): scale
            // shrinks the document to the width, truncate clips it there;
            // linebreak broke the layout already and overflow is the
            // natural width.
            fit_width_px: match design.design.display_overflow() {
                logifos_layout::design::DisplayOverflow::Scale => {
                    design.design.line_breaking_width_px()
                }
                _ => None,
            },
            clip_width_px: match design.design.display_overflow() {
                logifos_layout::design::DisplayOverflow::Truncate => {
                    design.design.line_breaking_width_px()
                }
                _ => None,
            },
        },
    )
    .map_err(|_| fail("RENDER_FAILED", ""))?;
    Ok(json!({
        "svg": document.as_str(),
        "receipt": receipt(document.as_str(), formula_contract, faces, validated_fonts),
    }))
}

/// What produced a render (rs#267): the SHA-256 of the SVG document, the
/// engine version, the faces the layout drew on in fallback order with the
/// hashes the request proved, and the contract identity — so a consumer
/// can verify which engine, fonts and contract made a document.
fn receipt(
    svg: &str,
    formula_contract: &Value,
    faces: &[(String, Arc<FontFace>)],
    owned: &[OwnedFont],
) -> Value {
    let fonts: Vec<Value> = faces
        .iter()
        .filter_map(|(id, _)| {
            owned
                .iter()
                .find(|(resource_id, ..)| resource_id == id)
                .map(|(_, sha256, _, face_index)| {
                    json!({"id": id, "sha256": sha256, "face_index": face_index})
                })
        })
        .collect();
    json!({
        "svg_sha256": format!("{:x}", Sha256::digest(svg.as_bytes())),
        "engine_version": crate::ENGINE_VERSION,
        "fonts": fonts,
        "formula_contract": formula_contract,
    })
}

// Envelope types precede limits and PNG refusal; byte identity follows them.
fn font_envelopes(options: &Value) -> Result<()> {
    for name in ["fonts", "fallback_order"] {
        if let Some(value) = options.get(name) {
            let array = value.as_array().ok_or_else(|| invalid("/options"))?;
            if array.len() > 16 {
                return Err(invalid("/options"));
            }
            if name == "fallback_order" && array.iter().any(|item| !item.is_string()) {
                return Err(invalid("/options/fallback_order"));
            }
        }
    }
    if let Some(resources) = options.get("fonts").and_then(Value::as_array) {
        for (index, font) in resources.iter().enumerate() {
            let path = format!("/options/fonts/{index}");
            closed(
                object(font, &path)?,
                &["id", "sha256", "bytes_base64", "face_index"],
                &path,
                "INVALID_REQUEST",
            )?;
            let id = text(&font["id"], &path)?;
            if id.is_empty()
                || id.len() > 64
                || !id.as_bytes()[0].is_ascii_alphabetic()
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                || !hex(text(&font["sha256"], &path)?, 64)
                || font["face_index"].as_u64().is_none_or(|n| n > 65_535)
                || text(&font["bytes_base64"], &path)?.len() > 5_592_408
            {
                return Err(invalid(&path));
            }
        }
    }
    Ok(())
}

/// One validated request font: the id, its proven sha256 spelling, the
/// decoded bytes, and the face index within the collection.
type OwnedFont = (String, String, Vec<u8>, u16);

/// Validates the request's font options and returns the decoded, hash-verified
/// faces in request order: the decode and the hash are paid here, once, and
/// the render arm reuses the bytes instead of decoding the base64 again.
fn fonts(options: &Value, limits: &Limits) -> Result<Vec<OwnedFont>> {
    let no_fonts = Vec::new();
    let resources = match options.get("fonts") {
        Some(value) => value.as_array().ok_or_else(|| invalid("/options/fonts"))?,
        None => &no_fonts,
    };
    if resources.len() > limits.get("font_count") {
        return Err(fail("RESOURCE_LIMIT", "/options/fonts"));
    }
    let mut ids = BTreeSet::new();
    let mut total = 0;
    let mut owned = Vec::with_capacity(resources.len());
    for (index, font) in resources.iter().enumerate() {
        let path = format!("/options/fonts/{index}");
        let id = text(&font["id"], &path)?;
        if !ids.insert(id) {
            return Err(fail("INVALID_FONT", &path));
        }
        let hash = text(&font["sha256"], &path)?;
        let encoded = text(&font["bytes_base64"], &path)?;
        let data = STANDARD
            .decode(encoded)
            .map_err(|_| fail("INVALID_FONT", &path))?;
        if STANDARD.encode(&data) != encoded {
            return Err(fail("INVALID_FONT", &path));
        }
        total += data.len();
        if data.len() > limits.get("font_bytes") || total > limits.get("total_font_bytes") {
            return Err(fail("RESOURCE_LIMIT", &path));
        }
        if format!("{:x}", Sha256::digest(&data)) != hash {
            return Err(fail("FONT_HASH_MISMATCH", &format!("{path}/sha256")));
        }
        if data.is_empty() {
            return Err(fail("INVALID_FONT", &path));
        }
        owned.push((
            id.to_owned(),
            hash.to_owned(),
            data,
            font["face_index"].as_u64().unwrap_or(0) as u16,
        ));
    }
    let order = match options.get("fallback_order") {
        Some(value) => value
            .as_array()
            .ok_or_else(|| invalid("/options/fallback_order"))?,
        None => &no_fonts,
    };
    let ordered: BTreeSet<_> = order
        .iter()
        .map(|value| text(value, "/options/fallback_order"))
        .collect::<Result<_>>()?;
    if ordered != ids || ordered.len() != order.len() {
        return Err(fail("INVALID_FONT", "/options/fallback_order"));
    }
    Ok(owned)
}
