//! MathJax's `<mfenced>` attribute defaults on the wire (rs#393): under the
//! `mathjax` design profile the parse pass writes the default delimiters,
//! the whitespace-stripped, repeat-last-padded separators and the upright
//! fence-marked delimiters the wire decode and layout read. The default
//! profile's model is untouched.

use logifos::request_json;
use serde_json::{json, Value};

fn parse(source: &str, profile: &str) -> Value {
    let options = if profile.is_empty() {
        json!({})
    } else {
        json!({"design": {"version": 1, "profile": profile}})
    };
    let request = json!({
        "abi_version": 1,
        "schema_version": 1,
        "op": "parse",
        "format": "mathml",
        "source": source,
        "options": options,
    });
    let reply = request_json(request.to_string().as_bytes());
    assert_eq!(reply["ok"], true, "parse failed: {reply}");
    reply["result"]["model"].clone()
}

#[test]
fn mathjax_profile_restores_the_default_delimiters_and_marks_the_fences() {
    let source = r#"<math><mfenced close="]"><mi>x</mi></mfenced></math>"#;
    let model = parse(source, "mathjax");
    let fenced = &model["fields"]["value"][0];
    assert_eq!(fenced["class"], json!("Math::Function::Fenced"));
    let fields = &fenced["fields"];
    assert_eq!(
        fields["parameter_one"]["fields"]["hints"]["fence"],
        json!(true)
    );
    assert_eq!(
        fields["parameter_one"]["fields"]["hints"]["mathvariant"],
        json!("normal")
    );
    assert_eq!(
        fields["parameter_one"]["fields"]["value"][0]["fields"]["value"],
        json!("(")
    );
    assert_eq!(
        fields["parameter_three"]["fields"]["value"][0]["fields"]["value"],
        json!("]")
    );
    assert_eq!(
        fields["options"],
        json!({"separators": ",", "mathjax": true})
    );
}

#[test]
fn the_default_profile_leaves_the_fenced_model_untouched() {
    let source = r#"<math><mfenced close="]"><mi>x</mi></mfenced></math>"#;
    let model = parse(source, "");
    let fields = &model["fields"]["value"][0]["fields"];
    assert!(fields["parameter_one"].is_null());
    assert_eq!(fields["options"], json!({"separators": ","}));
}
